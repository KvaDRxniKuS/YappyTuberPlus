//! Experimental inspector edit session, not connected to the SDL UI.
//! ParamPicker commits on Enter/blur/choice and reverts on Escape/invalid input;
//! this slice implements text confirmation/cancel only, not the source popup.
//! No method publishes CPU/GPU/history or writes project files.
use crate::{draft_scene_stage::{self,DraftAction,StagedDraft},project_inspect::Inspection,project_properties::{BindingField,Draft,DraftCheckpoint},text::TextField};
use std::path::Path;

pub struct InspectorEdit {
    revision:u64,id:String,field:BindingField,checkpoint:DraftCheckpoint,text:TextField,
}
impl InspectorEdit {
    /// The display string comes from the caller's selected field. It is only
    /// presentation, never a source of project state. Exact history, project
    /// revision and selected ID must still match at confirmation.
    pub fn begin(revision:u64,current:&Inspection,draft:&Draft,id:&str,field:BindingField,display:&str)->Result<Self,String>{
        if revision==0 || current.raw()!=draft.raw(){return Err("stale inspector source".into());}
        if !current.raw().get("objects").and_then(|v|v.as_array()).is_some_and(|a|a.iter().any(|o|o.get("id").and_then(|v|v.as_str())==Some(id))){return Err("missing selected object".into());}
        if display.len()>256 || display.chars().any(|c|matches!(c,'\n'|'\r'|'\0')) {return Err("unsupported inspector display".into());}
        let mut text=TextField::new(display);text.focus();Ok(Self{revision,id:id.into(),field,checkpoint:draft.checkpoint(),text})
    }
    pub fn text(&self)->&TextField{&self.text}
    /// TextField is an editing buffer only; even a committed IME text event is
    /// not an inspector confirmation and cannot alter the draft.
    pub fn text_mut(&mut self)->&mut TextField{&mut self.text}
    pub fn cancel(self){} // Escape/selection replacement drops only this buffer.
    /// Explicit Enter or blur. A pending IME composition must be resolved by
    /// the host before invoking this; no partial preedit is ever committed.
    /// A returned StagedDraft still requires all playback/host/GPU guards.
    pub fn confirm(self,current:&Inspection,draft:&Draft,revision:u64,selected:Option<&str>,path:Option<&Path>)->Result<Option<StagedDraft>,String>{
        if self.text.composition().is_some(){return Err("inspector composition pending".into());}
        if !self.text.focused() || revision!=self.revision || selected!=Some(self.id.as_str()) || !self.checkpoint.is_current(draft) || current.raw()!=draft.raw(){return Err("stale inspector edit".into());}
        draft_scene_stage::prepare_action(revision,current,draft,DraftAction::SetText{id:&self.id,field:self.field,text:self.text.text()},path)
    }
}

#[cfg(test)] mod tests {
 use super::*;
 use std::rc::Rc;
 use crate::project_playback::ProjectPlayback;
 fn fixture()->(serde_json::Value,Inspection,Draft,ProjectPlayback,String){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let live=ProjectPlayback::new(scene,inspect()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap().to_owned();let draft=Draft::new(&raw).unwrap();(raw,original,draft,live,id)
 }
 #[test] fn text_edit_confirm_cancel_ime_and_stale_history_are_isolated(){
    let (raw,original,draft,mut live,id)=fixture();let baseline=live.prepare(0.,Default::default()).unwrap();
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"").unwrap();edit.text_mut().commit(" 2,5 ");assert_eq!(draft.raw(),&raw);
    let stage=edit.confirm(&original,&draft,1,Some(&id),None).unwrap().unwrap();let candidate=live.begin_speculative_edit(1,stage.scene()).unwrap().render(&live,1,1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,1).unwrap();
    assert!((candidate.frame().points[0].x-baseline.points[0].x-2.5).abs()<1e-5);assert!((candidate.frame().points[0].y-baseline.points[0].y-1.).abs()<1e-5);drop(candidate);assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"").unwrap();edit.text_mut().commit("10");edit.cancel();assert_eq!(draft.raw(),&raw);
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"").unwrap();edit.text_mut().preedit("2",0,1);assert!(edit.confirm(&original,&draft,1,Some(&id),None).is_err());
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"").unwrap();edit.text_mut().commit("1 + 2");assert!(edit.confirm(&original,&draft,1,Some(&id),None).is_err());assert_eq!(draft.raw(),&raw);
    let mut changed=draft.clone();let edit=InspectorEdit::begin(1,&original,&changed,&id,BindingField::X,"2").unwrap();changed.set(&id,crate::project_properties::Field::X,1.).unwrap();changed.undo().unwrap();assert_eq!(changed.raw(),draft.raw());assert!(edit.confirm(&original,&changed,1,Some(&id),None).is_err());
    let edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"2").unwrap();assert!(edit.confirm(&original,&draft,2,Some(&id),None).is_err());
    let edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"2").unwrap();assert!(edit.confirm(&original,&draft,1,None,None).is_err());
 }
 #[test] fn source_text_stages_mouse_without_publishing(){
    let (raw,original,draft,mut live,id)=fixture();let baseline=live.prepare(0.,Default::default()).unwrap();
    let mut edit=InspectorEdit::begin(7,&original,&draft,&id,BindingField::X,"").unwrap();edit.text_mut().commit(" mouse.x ");let stage=edit.confirm(&original,&draft,7,Some(&id),None).unwrap().unwrap();
    let input=serde_json::from_value(serde_json::json!({"values":{"mouse.x":5.}})).unwrap();let ready=live.begin_speculative_edit(7,stage.scene()).unwrap().render(&live,7,1.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,7).unwrap();
    assert!((ready.frame().points[0].x-baseline.points[0].x-5.).abs()<1e-5);assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
 }
}
