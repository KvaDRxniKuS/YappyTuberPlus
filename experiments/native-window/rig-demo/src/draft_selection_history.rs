//! Experimental single-selection history paired with the isolated Draft.
//! WebView history stores a selection array, has coalescing and a byte budget;
//! this model deliberately does not claim that parity and is not wired to UI.
//! It stages selection restoration only: rendering, GPU, windows and host event
//! lifecycle must still be guarded and committed together before use.
use crate::{draft_gpu_transaction::{HostEpoch,HostSnapshot},draft_scene_stage::{HistoryOperation,StagedDraft},project_properties::{Draft,DraftCheckpoint}};
use std::rc::Rc;

pub struct SelectionHistory {draft:DraftCheckpoint,identity:Rc<()>,past:Vec<Option<String>>,future:Vec<Option<String>>}
pub struct SelectionPlan {source:Rc<()>,draft:DraftCheckpoint,host:HostSnapshot,source_selection:Option<String>,next:SelectionHistory,selection:Option<String>}
impl SelectionHistory {
    /// Start alongside a new empty Draft; attaching after edits would invent
    /// unknown historical selections and is therefore rejected.
    pub fn begin(draft:&Draft)->Result<Self,String>{
        if draft.history_depths()!=(0,0){return Err("selection history requires an empty draft history".into());}
        Ok(Self{draft:draft.checkpoint(),identity:Rc::new(()),past:Vec::new(),future:Vec::new()})
    }
    pub fn depths(&self)->(usize,usize){(self.past.len(),self.future.len())}
    /// Plan with the current selection at the instant of an operation. Undo
    /// stores that selection for redo; redo stores it for a subsequent undo,
    /// matching History.undo/redo's snapshot direction in the WebView.
    pub fn prepare(&self,draft:&Draft,stage:&StagedDraft,revision:u64,selected:Option<&str>,host:&HostEpoch)->Result<SelectionPlan,String>{
        if !self.draft.is_current(draft)||!stage.is_current(draft,revision)||self.depths()!=draft.history_depths(){return Err("stale selection history".into());}
        validate_selection(draft,selected)?;
        let mut past=self.past.clone();let mut future=self.future.clone();let current=selected.map(str::to_owned);
        let selection=match stage.operation(){
            HistoryOperation::Edit=>{past.push(current.clone());if past.len()>128{past.remove(0);}future.clear();current},
            HistoryOperation::Undo=>{let target=past.pop().ok_or("missing selection undo")?;future.push(current);target},
            HistoryOperation::Redo=>{let target=future.pop().ok_or("missing selection redo")?;past.push(current);target},
        };
        if (past.len(),future.len())!=stage.draft().history_depths(){return Err("selection history diverged from draft".into());}
        validate_selection(stage.draft(),selection.as_deref())?;
        Ok(SelectionPlan{source:self.identity.clone(),draft:draft.checkpoint(),host:host.snapshot(),source_selection:selected.map(str::to_owned),next:SelectionHistory{draft:stage.draft().checkpoint(),identity:Rc::new(()),past,future},selection})
    }
}
impl SelectionPlan {
    /// Check immediately before the host's synchronous publication. The
    /// returned preallocated state may only be installed after the *same*
    /// StagedDraft is successfully committed, without intervening events.
    /// Dropping it on error leaves both histories unchanged.
    pub fn checked(self,history:&SelectionHistory,draft:&Draft,stage:&StagedDraft,revision:u64,selected:Option<&str>,host:&HostEpoch)->Result<(SelectionHistory,Option<String>),String>{
        if self.source_selection.as_deref()!=selected || !self.host.is_current(host) || !Rc::ptr_eq(&self.source,&history.identity)||!self.draft.is_current(draft)||!history.draft.is_current(draft)||!stage.is_current(draft,revision)||!self.next.draft.is_current(stage.draft()) {return Err("stale selection plan".into());}
        Ok((self.next,self.selection))
    }
}
fn validate_selection(draft:&Draft,selected:Option<&str>)->Result<(),String>{
    if let Some(id)=selected {
        let objects=draft.raw().get("objects").and_then(|v|v.as_array()).ok_or("missing objects")?;
        if objects.iter().filter(|o|o.get("id").and_then(|v|v.as_str())==Some(id)).count()!=1 {return Err("selected object missing or ambiguous".into());}
    }
    Ok(())
}

#[cfg(test)] mod tests {
 use super::*;
 use crate::{draft_scene_stage::{self,DraftAction},project_properties::Field};
 fn fixture()->(serde_json::Value,crate::project_inspect::Inspection,Draft,String,String){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=raw["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["base"]["x"]=0.into();a["script"]="y = time".into();
    let mut b=a.clone();b["id"]="other_object".into();raw["objects"]=serde_json::json!([a,b]);let a=raw["objects"][0]["id"].as_str().unwrap().to_owned();let b="other_object".to_owned();
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let draft=Draft::new(&raw).unwrap();(raw,inspection,draft,a,b)
 }
 fn inspect(draft:&Draft)->crate::project_inspect::Inspection{let bytes=serde_json::to_vec(draft.raw()).unwrap();crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap()}
 #[test] fn edit_undo_redo_restore_snapshot_selection_and_branch(){
    let (raw,source,mut draft,a,b)=fixture();let mut history=SelectionHistory::begin(&draft).unwrap();let host=HostEpoch::new();
    let edit=draft_scene_stage::prepare_action(1,&source,&draft,DraftAction::Set{id:&a,field:Field::X,value:5.},None).unwrap().unwrap();
    let plan=history.prepare(&draft,&edit,1,Some(&a),&host).unwrap();let (next,selected)=plan.checked(&history,&draft,&edit,1,Some(&a),&host).unwrap();assert_eq!(selected.as_deref(),Some(a.as_str()));draft=edit.into_draft(&draft,1).unwrap();history=next;
    assert_eq!(history.depths(),(1,0));assert!(SelectionHistory::begin(&draft).is_err());
    // User changes selection after editing. Undo restores the edit's selection;
    // redo restores the selection that was current when undo was invoked.
    let undo=draft_scene_stage::prepare_action(2,&inspect(&draft),&draft,DraftAction::Undo,None).unwrap().unwrap();
    let plan=history.prepare(&draft,&undo,2,Some(&b),&host).unwrap();let (next,selected)=plan.checked(&history,&draft,&undo,2,Some(&b),&host).unwrap();assert_eq!(selected.as_deref(),Some(a.as_str()));draft=undo.into_draft(&draft,2).unwrap();history=next;assert_eq!(draft.raw(),&raw);
    let redo=draft_scene_stage::prepare_action(3,&inspect(&draft),&draft,DraftAction::Redo,None).unwrap().unwrap();
    let plan=history.prepare(&draft,&redo,3,Some(&a),&host).unwrap();let (next,selected)=plan.checked(&history,&draft,&redo,3,Some(&a),&host).unwrap();assert_eq!(selected.as_deref(),Some(b.as_str()));draft=redo.into_draft(&draft,3).unwrap();history=next;assert_eq!(history.depths(),(1,0));
    let undo=draft_scene_stage::prepare_action(4,&inspect(&draft),&draft,DraftAction::Undo,None).unwrap().unwrap();let plan=history.prepare(&draft,&undo,4,None,&host).unwrap();let(next,selected)=plan.checked(&history,&draft,&undo,4,None,&host).unwrap();assert_eq!(selected.as_deref(),Some(a.as_str()));draft=undo.into_draft(&draft,4).unwrap();history=next;
    let branch=draft_scene_stage::prepare_action(5,&inspect(&draft),&draft,DraftAction::Set{id:&b,field:Field::X,value:8.},None).unwrap().unwrap();let plan=history.prepare(&draft,&branch,5,Some(&b),&host).unwrap();let(next,_)=plan.checked(&history,&draft,&branch,5,Some(&b),&host).unwrap();draft=branch.into_draft(&draft,5).unwrap();history=next;assert_eq!(history.depths(),(1,0));assert_eq!(draft.history_depths(),history.depths());assert!(draft_scene_stage::prepare_action(6,&inspect(&draft),&draft,DraftAction::Redo,None).unwrap().is_none());
 }
 #[test] fn stale_draft_selection_host_or_stage_rejected_without_mutation(){
    let(raw,source,draft,a,b)=fixture();let history=SelectionHistory::begin(&draft).unwrap();let mut host=HostEpoch::new();
    let edit=draft_scene_stage::prepare_action(3,&source,&draft,DraftAction::Set{id:&a,field:Field::X,value:2.},None).unwrap().unwrap();
    assert!(history.prepare(&draft,&edit,3,Some("missing"),&host).is_err());assert!(history.prepare(&draft,&edit,4,Some(&a),&host).is_err());
    let plan=history.prepare(&draft,&edit,3,Some(&a),&host).unwrap();assert!(plan.checked(&history,&draft,&edit,3,Some(&b),&host).is_err());
    let plan=history.prepare(&draft,&edit,3,Some(&a),&host).unwrap();host.invalidate();assert!(plan.checked(&history,&draft,&edit,3,Some(&a),&host).is_err());
    let plan=history.prepare(&draft,&edit,3,None,&host).unwrap();let mut changed=draft.clone();changed.set(&a,Field::X,3.).unwrap();changed.undo().unwrap();assert_eq!(changed.raw(),draft.raw());assert!(plan.checked(&history,&changed,&edit,3,None,&host).is_err());
    let another=SelectionHistory::begin(&draft).unwrap();let plan=history.prepare(&draft,&edit,3,None,&host).unwrap();assert!(plan.checked(&another,&draft,&edit,3,None,&host).is_err());assert_eq!(history.depths(),(0,0));assert_eq!(draft.raw(),&raw);
 }
}
