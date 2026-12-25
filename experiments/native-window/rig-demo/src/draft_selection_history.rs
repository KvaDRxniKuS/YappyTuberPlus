//! Experimental single-selection history paired with the isolated Draft.
//! WebView stores a selection array and estimates retained JS snapshots; this
//! single-selection model follows the draft's own conservative history budget.
//! It deliberately does not claim full parity and is not wired to UI.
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
            HistoryOperation::Edit=>{past.push(current.clone());future.clear();current},
            HistoryOperation::CoalescedEdit=>{if past.is_empty(){return Err("missing coalesced selection history".into());}future.clear();current},
            HistoryOperation::Undo=>{let target=past.pop().ok_or("missing selection undo")?;future.push(current);target},
            HistoryOperation::Redo=>{let target=future.pop().ok_or("missing selection redo")?;past.push(current);target},
        };
        // The draft can evict oldest entries due to its count/byte budget;
        // mirror exactly those evictions before pairing the new checkpoints.
        trim_selections(&mut past,&mut future,stage.draft().history_depths())?;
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
fn trim_selections(past:&mut Vec<Option<String>>,future:&mut Vec<Option<String>>,target:(usize,usize))->Result<(),String>{
    if past.len()<target.0 || future.len()<target.1{return Err("selection history diverged from draft".into());}
    while past.len()>target.0 {past.remove(0);}
    while future.len()>target.1 {future.remove(0);}
    Ok(())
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
 #[test] fn eviction_removes_oldest_matching_selection_snapshots(){
    let mut past=vec![Some("old".into()),None,Some("new".into())];let mut future=vec![Some("later".into()),Some("next".into())];
    trim_selections(&mut past,&mut future,(2,1)).unwrap();assert_eq!(past,vec![None,Some("new".into())]);assert_eq!(future,vec![Some("next".into())]);
    let before=(past.clone(),future.clone());assert!(trim_selections(&mut past,&mut future,(3,1)).is_err());assert_eq!((past,future),before);
 }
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
 #[test] fn count_limit_evicts_the_same_oldest_draft_and_selection_steps(){
    let(_raw,_source,mut draft,a,b)=fixture();let mut history=SelectionHistory::begin(&draft).unwrap();let host=HostEpoch::new();let mut revision=1u64;
    for step in 1..=101 {
        let selected=if step%2==1 {a.as_str()}else{b.as_str()};let source=inspect(&draft);
        let stage=draft_scene_stage::prepare_action(revision,&source,&draft,DraftAction::Set{id:&a,field:Field::X,value:step as f64},None).unwrap().unwrap();
        let plan=history.prepare(&draft,&stage,revision,Some(selected),&host).unwrap();let(next,target)=plan.checked(&history,&draft,&stage,revision,Some(selected),&host).unwrap();assert_eq!(target.as_deref(),Some(selected));draft=stage.into_draft(&draft,revision).unwrap();history=next;revision+=1;
    }
    assert_eq!(draft.history_depths(),(100,0));assert_eq!(history.depths(),(100,0));
    for step in (2..=101).rev() {
        let source=inspect(&draft);let stage=draft_scene_stage::prepare_action(revision,&source,&draft,DraftAction::Undo,None).unwrap().unwrap();
        let plan=history.prepare(&draft,&stage,revision,None,&host).unwrap();let(next,target)=plan.checked(&history,&draft,&stage,revision,None,&host).unwrap();
        let expected=if step%2==1 {a.as_str()}else{b.as_str()};assert_eq!(target.as_deref(),Some(expected));draft=stage.into_draft(&draft,revision).unwrap();history=next;revision+=1;
    }
    assert_eq!(history.depths(),(0,100));assert_eq!(draft.raw()["objects"][0]["base"]["x"].as_f64(),Some(1.));assert!(draft_scene_stage::prepare_action(revision,&inspect(&draft),&draft,DraftAction::Undo,None).unwrap().is_none());
 }
 #[test] fn narrow_numeric_and_selection_history_matches_webview_reference(){
    use crate::project_properties::BindingField;
    let scenarios:serde_json::Value=serde_json::from_str(include_str!("../tests/fixtures/inspector_history_reference.json")).unwrap();
    for case in scenarios.as_array().unwrap(){
        let(mut raw,_,_,_,_)=fixture();raw["objects"][0]["id"]="a".into();raw["objects"][0]["base"]["y"]=0.into();raw["objects"][1]["id"]="b".into();raw["objects"][1]["base"]["y"]=0.into();
        let mut draft=Draft::new(&raw).unwrap();let mut history=SelectionHistory::begin(&draft).unwrap();let host=HostEpoch::new();let mut selected=Some("a".to_owned());let mut revision=1u64;
        for (op,expected) in case["ops"].as_array().unwrap().iter().zip(case["result"].as_array().unwrap()){
            if let Some(id)=op.get("select").and_then(|v|v.as_str()){selected=Some(id.to_owned());}else{
                let source=inspect(&draft);
                let action=if let Some(id)=op.get("edit").and_then(|v|v.as_str()){
                    let field=match op["field"].as_str().unwrap(){"x"=>BindingField::X,"y"=>BindingField::Y,_=>panic!("unsupported test field")};
                    let text=match &op["value"]{serde_json::Value::String(s)=>s.clone(),v=>v.to_string()};
                    // Keep the text alive until prepare_action has returned.
                    let stage=draft_scene_stage::prepare_action(revision,&source,&draft,DraftAction::SetTextAt{id,field,text:&text,now_ms:op["at"].as_u64().unwrap()},None).unwrap().unwrap();
                    let plan=history.prepare(&draft,&stage,revision,selected.as_deref(),&host).unwrap();let(next,target)=plan.checked(&history,&draft,&stage,revision,selected.as_deref(),&host).unwrap();draft=stage.into_draft(&draft,revision).unwrap();history=next;selected=target;revision+=1;
                    None
                }else if op.get("undo").is_some(){Some(DraftAction::Undo)}else{Some(DraftAction::Redo)};
                if let Some(action)=action {if let Some(stage)=draft_scene_stage::prepare_action(revision,&source,&draft,action,None).unwrap(){let plan=history.prepare(&draft,&stage,revision,selected.as_deref(),&host).unwrap();let(next,target)=plan.checked(&history,&draft,&stage,revision,selected.as_deref(),&host).unwrap();draft=stage.into_draft(&draft,revision).unwrap();history=next;selected=target;revision+=1;}}
            }
            for id in ["a","b"] {let object=draft.raw()["objects"].as_array().unwrap().iter().find(|o|o["id"]==id).unwrap();for field in ["x","y"] {let actual=object.get("baseBindings").and_then(|v|v.get(field)).unwrap_or(&object["base"][field]);let want=&expected["objects"][id][field];if want.is_number(){assert_eq!(actual.as_f64(),want.as_f64(),"{} {op}",case["name"]);}else{assert_eq!(actual,want,"{} {op}",case["name"]);}}}
            let expected_selection=expected["selection"].as_array().unwrap().first().and_then(|v|v.as_str());assert_eq!(selected.as_deref(),expected_selection,"{} {op}",case["name"]);assert_eq!(history.depths().0,expected["depth"].as_u64().unwrap() as usize);assert_eq!(history.depths().0>0,expected["undo"].as_bool().unwrap());assert_eq!(history.depths().1>0,expected["redo"].as_bool().unwrap());
        }
    }
 }
 #[test] fn coalesced_numeric_edits_keep_first_selection_and_one_undo(){
    use crate::project_properties::BindingField;
    let(raw,source,mut draft,a,b)=fixture();let mut history=SelectionHistory::begin(&draft).unwrap();let host=HostEpoch::new();
    let first=draft_scene_stage::prepare_action(1,&source,&draft,DraftAction::SetTextAt{id:&a,field:BindingField::X,text:"3",now_ms:100},None).unwrap().unwrap();assert_eq!(first.operation(),HistoryOperation::Edit);
    let plan=history.prepare(&draft,&first,1,Some(&a),&host).unwrap();let(next,_)=plan.checked(&history,&draft,&first,1,Some(&a),&host).unwrap();draft=first.into_draft(&draft,1).unwrap();history=next;
    let second=draft_scene_stage::prepare_action(2,&inspect(&draft),&draft,DraftAction::SetTextAt{id:&b,field:BindingField::Y,text:"4",now_ms:799},None).unwrap().unwrap();assert_eq!(second.operation(),HistoryOperation::CoalescedEdit);
    let plan=history.prepare(&draft,&second,2,Some(&b),&host).unwrap();let(next,selected)=plan.checked(&history,&draft,&second,2,Some(&b),&host).unwrap();assert_eq!(selected.as_deref(),Some(b.as_str()));draft=second.into_draft(&draft,2).unwrap();history=next;assert_eq!(history.depths(),(1,0));
    let undo=draft_scene_stage::prepare_action(3,&inspect(&draft),&draft,DraftAction::Undo,None).unwrap().unwrap();let plan=history.prepare(&draft,&undo,3,Some(&b),&host).unwrap();let(next,selected)=plan.checked(&history,&draft,&undo,3,Some(&b),&host).unwrap();assert_eq!(selected.as_deref(),Some(a.as_str()));draft=undo.into_draft(&draft,3).unwrap();history=next;assert_eq!(draft.raw(),&raw);assert_eq!(history.depths(),(0,1));
 }
 #[test] fn selection_history_and_fake_gpu_handoff_stay_atomic(){
    use crate::{draft_gpu_payload::GpuPayload,draft_gpu_transaction::{GpuCommitter,GpuStager,HistoryBoundEdit,PublishedGpu},project_playback::ProjectPlayback};
    struct Fake{pending:bool,fail:bool,committed:usize}
    impl GpuStager for Fake {type Token=();fn stage(&mut self,_:&GpuPayload,_:u64,_:u64)->Result<(),String>{self.pending=true;Ok(())}fn is_pending(&self,_:&())->bool{self.pending}fn abort(&mut self,_:()){self.pending=false;}}
    unsafe impl GpuCommitter for Fake {fn commit(&mut self,_:&())->Result<(),String>{if self.fail{return Err("injected failure".into());}self.pending=false;self.committed+=1;Ok(())}}
    fn publish(stage:&StagedDraft,history:&mut SelectionHistory,draft:&mut Draft,live:&mut ProjectPlayback,host:&HostEpoch,gpu:&mut Fake,rev:u64)->Result<PublishedGpu,String>{
        let plan=history.prepare(draft,stage,rev,live.selected_id(),host)?;let(next,selection)=plan.checked(history,draft,stage,rev,live.selected_id(),host)?;
        let edit=HistoryBoundEdit::begin(stage,draft,rev,host,live)?.with_selection(selection.as_deref());let candidate=edit.prepare(draft,host,live,rev as f64,Default::default())?;
        let pending=candidate.stage_gpu(draft,live,host,rev+10,rev+10,gpu)?;let published=unsafe{pending.publish(draft,live,rev,host)}?;*history=next;Ok(published)
    }
    let(raw,source,mut draft,a,b)=fixture();let scene=Rc::new(crate::static_project::from_inspection(&source).unwrap());let ai=scene.draw_ids.iter().position(|v|v==&a).unwrap();let bi=scene.draw_ids.iter().position(|v|v==&b).unwrap();
    let mut live=ProjectPlayback::new(scene,source.clone()).unwrap();assert!(live.preview_visibility().select_index(ai));live.prepare(0.,Default::default()).unwrap();let mut history=SelectionHistory::begin(&draft).unwrap();let mut host=HostEpoch::new();let mut gpu=Fake{pending:false,fail:false,committed:0};
    let stage=draft_scene_stage::prepare_action(1,&source,&draft,DraftAction::Set{id:&a,field:Field::X,value:5.},None).unwrap().unwrap();let first=publish(&stage,&mut history,&mut draft,&mut live,&host,&mut gpu,1).unwrap();assert_eq!(history.depths(),(1,0));assert_eq!(first.frame.selection.as_ref().map(|v|v.0.as_str()),Some(a.as_str()));
    host.invalidate();assert!(live.preview_visibility().select_index(bi));let undo=draft_scene_stage::prepare_action(2,live.inspection(),&draft,DraftAction::Undo,None).unwrap().unwrap();
    gpu.fail=true;assert!(publish(&undo,&mut history,&mut draft,&mut live,&host,&mut gpu,2).is_err());assert_eq!(history.depths(),(1,0));assert_eq!(live.selected_id(),Some(b.as_str()));assert_eq!(draft.history_depths(),(1,0));
    gpu.fail=false;let second=publish(&undo,&mut history,&mut draft,&mut live,&host,&mut gpu,2).unwrap();assert_eq!(history.depths(),(0,1));assert_eq!(draft.raw(),&raw);assert_eq!(live.selected_id(),Some(a.as_str()));assert_eq!(second.frame.selection.as_ref().map(|v|v.0.as_str()),Some(a.as_str()));
    let redo=draft_scene_stage::prepare_action(3,live.inspection(),&draft,DraftAction::Redo,None).unwrap().unwrap();let third=publish(&redo,&mut history,&mut draft,&mut live,&host,&mut gpu,3).unwrap();assert_eq!(history.depths(),(1,0));assert_eq!(live.selected_id(),Some(b.as_str()));assert_eq!(third.frame.selection.as_ref().map(|v|v.0.as_str()),Some(b.as_str()));assert_eq!(gpu.committed,3);drop((first,second,third));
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
