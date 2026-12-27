//! Experimental inspector edit session, not connected to the SDL UI.
//! ParamPicker commits on Enter/blur/choice and reverts on Escape/invalid input;
//! this slice implements text confirmation/cancel only, not the source popup.
//! No method publishes CPU/GPU/history or writes project files.
use crate::{draft_scene_stage::{self,DraftAction,StagedDraft},project_inspect::Inspection,project_properties::{BindingField,Draft,DraftCheckpoint},text::TextField};
use std::path::Path;

pub struct InspectorEdit {
    revision:u64,id:String,field:BindingField,checkpoint:DraftCheckpoint,text:TextField,finished:bool,
}
impl InspectorEdit {
    /// Construct the field display from the inspected project rather than the
    /// rounded read-only summary. An existing source is displayed verbatim;
    /// otherwise Rust's shortest round-tripping decimal preserves the exact
    /// finite base value. `begin` then applies the same binding/schema guards.
    pub fn begin_from_project(revision:u64,current:&Inspection,draft:&Draft,id:&str,field:BindingField)->Result<Self,String>{
        let object=current.raw().get("objects").and_then(|v|v.as_array()).and_then(|a|a.iter().find(|o|o.get("id").and_then(|v|v.as_str())==Some(id))).ok_or("missing selected object")?;
        let bindings=crate::project_properties::canonical_bindings(object.get("baseBindings"))?;
        let display=if let Some(source)=bindings.get(field.key()){
            source.as_str().ok_or("invalid base binding")?.to_owned()
        }else{
            let value=object.get("base").and_then(|v|v.get(field.key())).and_then(|v|v.as_f64()).filter(|v|v.is_finite()).ok_or("missing base value")?;
            value.to_string()
        };
        Self::begin(revision,current,draft,id,field,&display)
    }
    /// The caller's initial text must describe the current base value or the
    /// exact existing binding. This prevents an incorrect display from turning
    /// an Enter/blur without typing into an unintended edit. Exact history,
    /// project revision and selected ID must still match at confirmation.
    pub fn begin(revision:u64,current:&Inspection,draft:&Draft,id:&str,field:BindingField,display:&str)->Result<Self,String>{
        if revision==0 || current.raw()!=draft.raw(){return Err("stale inspector source".into());}
        let object=current.raw().get("objects").and_then(|v|v.as_array()).and_then(|a|a.iter().find(|o|o.get("id").and_then(|v|v.as_str())==Some(id))).ok_or("missing selected object")?;
        if display.len()>256 || display.chars().any(|c|matches!(c,'\n'|'\r'|'\0')) {return Err("unsupported inspector display".into());}
        let bindings=crate::project_properties::canonical_bindings(object.get("baseBindings"))?;
        if let Some(source)=bindings.get(field.key()) {
            if source.as_str()!=Some(display){return Err("inspector display differs from binding".into());}
        }else{
            let value=object.get("base").and_then(|v|v.get(field.key())).and_then(|v|v.as_f64()).filter(|v|v.is_finite()).ok_or("missing base value")?;
            if !matches!(crate::project_properties::parse_inspector_text(display),Ok(crate::project_properties::InspectorScalar::Number(n)) if n==value){return Err("inspector display differs from base".into());}
        }
        let mut text=TextField::new(display);text.focus();Ok(Self{revision,id:id.into(),field,checkpoint:draft.checkpoint(),text,finished:false})
    }
    /// Retry is valid only while the same selected object and exact draft
    /// history remain current; identical JSON after undo is not sufficient.
    pub fn source_current(&self,current:&Inspection,draft:&Draft,revision:u64,selected:Option<&str>)->bool {
        self.text.focused() && revision==self.revision && selected==Some(self.id.as_str()) && self.checkpoint.is_current(draft) && current.raw()==draft.raw()
    }
    pub fn can_retry(&self,current:&Inspection,draft:&Draft,revision:u64,selected:Option<&str>)->bool {
        !self.finished && self.source_current(current,draft,revision,selected)
    }
    pub fn field(&self)->BindingField{self.field}
    pub fn text(&self)->&TextField{&self.text}
    /// TextField is an editing buffer only; even a committed IME text event is
    /// not an inspector confirmation and cannot alter the draft.
    pub fn text_mut(&mut self)->&mut TextField{&mut self.text}
    pub fn cancel(self){} // Escape/selection replacement drops only this buffer.
    /// Explicit Enter or blur. An unresolved IME composition leaves the session
    /// alive for the host to finish; no partial preedit is committed. Invalid
    /// input can be corrected while the source is current; stale input ends the
    /// session. A staged draft still requires playback/host/GPU guards.
    pub fn confirm(&mut self,current:&Inspection,draft:&Draft,revision:u64,selected:Option<&str>,path:Option<&Path>)->Result<Option<StagedDraft>,String>{
        let text=self.text.text().to_owned();self.confirm_value(&text,current,draft,revision,selected,path)
    }
    /// A popup choice uses the same field/selection/history validation as a
    /// typed confirmation. This is crate-private so a host must route choices
    /// through the guarded catalog rather than trusting an arbitrary string.
    pub(crate) fn confirm_value(&mut self,text:&str,current:&Inspection,draft:&Draft,revision:u64,selected:Option<&str>,path:Option<&Path>)->Result<Option<StagedDraft>,String>{
        self.confirm_value_inner(text,current,draft,revision,selected,path,None)
    }
    pub(crate) fn confirm_value_at(&mut self,text:&str,current:&Inspection,draft:&Draft,revision:u64,selected:Option<&str>,path:Option<&Path>,now_ms:u64)->Result<Option<StagedDraft>,String>{
        self.confirm_value_inner(text,current,draft,revision,selected,path,Some(now_ms))
    }
    fn confirm_value_inner(&mut self,text:&str,current:&Inspection,draft:&Draft,revision:u64,selected:Option<&str>,path:Option<&Path>,now_ms:Option<u64>)->Result<Option<StagedDraft>,String>{
        if self.finished{return Err("inspector edit already finished".into());}
        if self.text.composition().is_some(){return Err("inspector composition pending".into());}
        if !self.can_retry(current,draft,revision,selected){self.finished=true;return Err("stale inspector edit".into());}
        let action=match now_ms {Some(now_ms)=>DraftAction::SetTextAt{id:&self.id,field:self.field,text,now_ms},None=>DraftAction::SetText{id:&self.id,field:self.field,text}};
        let result=draft_scene_stage::prepare_action(revision,current,draft,action,path);
        if result.is_ok(){self.finished=true;}result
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
    assert!(InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"2").is_err());assert!(InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"mouse.x").is_err());
    let mut unchanged=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"0").unwrap();assert!(unchanged.confirm(&original,&draft,1,Some(&id),None).unwrap().is_none());
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().commit(" 2,5 ");assert_eq!(draft.raw(),&raw);
    let stage=edit.confirm(&original,&draft,1,Some(&id),None).unwrap().unwrap();let candidate=live.begin_speculative_edit(1,stage.scene()).unwrap().render(&live,1,1.,Default::default()).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,1).unwrap();
    assert!((candidate.frame().points[0].x-baseline.points[0].x-2.5).abs()<1e-5);assert!((candidate.frame().points[0].y-baseline.points[0].y-1.).abs()<1e-5);drop(candidate);assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().commit("10");edit.cancel();assert_eq!(draft.raw(),&raw);
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().preedit("2",0,1);assert!(edit.confirm(&original,&draft,1,Some(&id),None).is_err());edit.text_mut().commit("2");assert!(edit.confirm(&original,&draft,1,Some(&id),None).unwrap().is_some());assert!(edit.confirm(&original,&draft,1,Some(&id),None).is_err());
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().commit("1 +");assert!(edit.confirm(&original,&draft,1,Some(&id),None).is_err());assert_eq!(edit.text().text(),"1 +");assert_eq!(draft.raw(),&raw);edit.text_mut().select_all();edit.text_mut().commit("7");assert!(edit.confirm(&original,&draft,1,Some(&id),None).unwrap().is_some());
    let mut changed=draft.clone();let mut edit=InspectorEdit::begin(1,&original,&changed,&id,BindingField::X,"0").unwrap();changed.set(&id,crate::project_properties::Field::X,1.).unwrap();changed.undo().unwrap();assert_eq!(changed.raw(),draft.raw());assert!(!edit.source_current(&original,&changed,1,Some(&id)));assert!(edit.confirm(&original,&changed,1,Some(&id),None).is_err());assert!(!edit.can_retry(&original,&draft,1,Some(&id)));
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"0").unwrap();assert!(edit.confirm(&original,&draft,2,Some(&id),None).is_err());
    let mut edit=InspectorEdit::begin(1,&original,&draft,&id,BindingField::X,"0").unwrap();assert!(edit.confirm(&original,&draft,1,None,None).is_err());
 }
 #[test] fn source_text_stages_mouse_without_publishing(){
    let (raw,original,draft,mut live,id)=fixture();let baseline=live.prepare(0.,Default::default()).unwrap();
    let mut edit=InspectorEdit::begin(7,&original,&draft,&id,BindingField::X,"0").unwrap();edit.text_mut().backspace();edit.text_mut().commit(" mouse.x ");let stage=edit.confirm(&original,&draft,7,Some(&id),None).unwrap().unwrap();
    let input=serde_json::from_value(serde_json::json!({"values":{"mouse.x":5.}})).unwrap();let ready=live.begin_speculative_edit(7,stage.scene()).unwrap().render(&live,7,1.,input).unwrap().into_gpu_payload().unwrap().prepare_cpu(&live,7).unwrap();
    assert!((ready.frame().points[0].x-baseline.points[0].x-5.).abs()<1e-5);assert_eq!(draft.raw(),&raw);assert_eq!(original.raw(),&raw);
 }
 #[test] fn project_display_preserves_precise_base_and_existing_binding(){
    let (mut raw,_,_,_,id)=fixture();raw["objects"][0]["base"]["x"]=serde_json::json!(1.23456789012345);
    let inspect=|raw:&serde_json::Value|{let bytes=serde_json::to_vec(raw).unwrap();crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap()};
    let original=inspect(&raw);let draft=Draft::new(&raw).unwrap();let mut field=InspectorEdit::begin_from_project(4,&original,&draft,&id,BindingField::X).unwrap();
    assert_eq!(field.text().text(),"1.23456789012345");assert!(field.confirm(&original,&draft,4,Some(&id),None).unwrap().is_none());assert_eq!(draft.raw(),&raw);
    raw["objects"][0]["baseBindings"]=serde_json::json!({"x":"mouse.x"});let original=inspect(&raw);let draft=Draft::new(&raw).unwrap();
    let mut field=InspectorEdit::begin_from_project(4,&original,&draft,&id,BindingField::X).unwrap();assert_eq!(field.text().text(),"mouse.x");assert!(field.confirm(&original,&draft,4,Some(&id),None).unwrap().is_none());
    assert!(InspectorEdit::begin_from_project(4,&original,&draft,"missing",BindingField::X).is_err());
 }

}
