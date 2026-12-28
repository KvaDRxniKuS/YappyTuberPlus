//! CPU-only preparation for a base-edit scene. No rig, GPU or file mutation.
//! The host must still stage and atomically publish all windows and masks.
use crate::{animated_masks::AnimatedMasks,animated_meshes::AnimatedMeshes,animated_order::AnimatedOrder,draft_rig_bridge,project_inspect::Inspection,project_properties::Draft,static_project::StaticProject};
use rig_core::instances::BaseChange;
use std::{path::Path,rc::Rc};

pub struct StagedScene {
    revision:u64,
    pub(crate) changes:Vec<BaseChange>,
    pub(crate) layer_change:Option<rig_core::instances::LiteralLayerChange>,
    pub(crate) input_binding:Option<draft_rig_bridge::InputBindingChange>,
    pub(crate) inspection:Inspection,
    pub(crate) scene:Rc<StaticProject>,
    pub(crate) meshes:AnimatedMeshes,
    pub(crate) masks:AnimatedMasks,
    pub(crate) order:AnimatedOrder,
}
/// Candidate frame assembled from a caller-provided speculative rig frame.
/// No mask cache, live playback or GPU state is modified by preparation.
pub struct StagedFrame {
    pub points:Vec<crate::fixture_preview::Point>,
    pub pick_modes:Vec<crate::preview_hit::PickMode>,
    pub order:Vec<u32>,
    pub masks:Vec<crate::animated_masks::MaskUpdate>,
    pub selection:Option<(String,[[f32;2];4])>,
}
impl StagedScene {
    /// Source for a newly added mouse-axis binding, if this transaction needs
    /// one. Removal/undo needs no live provider; host checks source availability
    /// and OS input separately before any future publication.
    pub fn added_mouse_axis(&self)->Option<&str>{
        let binding=self.input_binding.as_ref().filter(|b|!b.remove)?;
        if matches!(binding.source.as_str(),"mouse.x"|"mouse.y"){return Some(&binding.source);}
        let (name,axis)=binding.source.split_once('.')?;if !matches!(axis,"x"|"y"){return None;}
        self.inspection.raw().get("modules").and_then(|v|v.as_array()).into_iter().flatten()
            .any(|m|m.get("type").and_then(|v|v.as_str())==Some("mouse") && m.get("name").and_then(|v|v.as_str())==Some(name) && m.get("enabled").and_then(|v|v.as_bool())==Some(true))
            .then_some(binding.source.as_str())
    }
    /// Every mouse input referenced by an added expression must have a live
    /// host adapter, not just expressions that are a single source name.
    pub fn added_mouse_inputs(&self)->Result<Vec<String>,String>{
        let Some(binding)=self.input_binding.as_ref().filter(|b|!b.remove) else{return Ok(Vec::new())};
        Ok(rig_core::instances::binding_expression_references(&binding.source).map_err(str::to_owned)?.into_iter().filter(|source|{
            if source.starts_with("mouse."){return true;}
            let Some((name,_))=source.split_once('.') else{return false};
            self.inspection.raw().get("modules").and_then(|v|v.as_array()).into_iter().flatten().any(|m|m.get("type").and_then(|v|v.as_str())==Some("mouse")&&m.get("name").and_then(|v|v.as_str())==Some(name)&&m.get("enabled").and_then(|v|v.as_bool())==Some(true))
        }).collect())
    }
    /// Assemble geometry, ordering, masks and selection against one explicit
    /// speculative frame. The caller must supply a frame produced by a fork
    /// with these base changes, and separately guard all live input/state epochs.
    /// This operation does not commit the mask cache or publish a GPU frame.
    pub fn render_frame(&self,source_scene:&StaticProject,visibility:&crate::preview_visibility::PreviewVisibility,frame:&rig_core::Frame)->Result<StagedFrame,String> {
        self.render_frame_with_selection(source_scene,visibility,frame,None)
    }
    /// `None` preserves current selection; `Some(None)` clears it; `Some(Some`
    /// restores a history ID. This only changes the isolated candidate.
    pub(crate) fn render_frame_with_selection(&self,source_scene:&StaticProject,visibility:&crate::preview_visibility::PreviewVisibility,frame:&rig_core::Frame,selection:Option<Option<&str>>)->Result<StagedFrame,String> {
        let mut visibility=visibility.remap(source_scene,&self.scene,&self.inspection)?;
        if let Some(id)=selection {visibility.restore_selection(&self.scene,id)?;}
        if !frame.diagnostics.is_empty() {return Err(format!("animation diagnostics: {}",frame.diagnostics.join("; ")));}
        let mut points=crate::animated_scene::evaluate(&self.scene,&self.inspection,&self.meshes,frame)?;
        visibility.apply(&self.scene,&mut points)?;
        let pick_modes=crate::preview_hit::editor_modes(&self.scene,&self.inspection,frame,&visibility)?;
        let selection=crate::selection_frame::for_selection(&self.scene,&self.inspection,frame,&points,&visibility);
        let order=self.order.order(frame)?;
        let masks=self.masks.prepare(frame)?;
        Ok(StagedFrame{points,order,masks,selection,pick_modes})
    }
    /// Project revisions must be unique for every replacement, including a
    /// reopen of identical content; equal poses alone cannot distinguish ABA.
    pub fn matches_source(&self,current_revision:u64,current:&Inspection)->bool {self.check_source(current_revision,current).is_ok()}
    pub(crate) fn check_source(&self,current_revision:u64,current:&Inspection)->Result<(),String>{
        if current_revision==0||current_revision!=self.revision{return Err("project revision changed".into());}
        let (changes,layer,binding)=plan_transition(current.raw(),self.inspection.raw()).map_err(|e|format!("transition no longer validates: {e}"))?;
        if changes!=self.changes{return Err("base change plan differs".into());}
        if layer!=self.layer_change{return Err("layer change plan differs".into());}
        if binding!=self.input_binding{return Err("binding change plan differs".into());}Ok(())
    }
}
fn plan_transition(current:&serde_json::Value,next:&serde_json::Value)->Result<(Vec<BaseChange>,Option<rig_core::instances::LiteralLayerChange>,Option<draft_rig_bridge::InputBindingChange>),String>{
    let base_error=match draft_rig_bridge::plan(current,next){Ok(changes)=>return Ok((changes,None,None)),Err(e)=>e};
    let layer_error=match draft_rig_bridge::plan_literal_layer(current,next){Ok(layer)=>return Ok((Vec::new(),Some(layer),None)),Err(e)=>e};
    let add_error=match draft_rig_bridge::plan_input_binding(current,next){Ok(binding)=>return Ok((Vec::new(),None,Some(binding))),Err(e)=>e};
    let remove_error=match draft_rig_bridge::plan_remove_input_binding(current,next){Ok(binding)=>return Ok((Vec::new(),None,Some(binding))),Err(e)=>e};
    let numeric_error=match draft_rig_bridge::plan_numeric_binding_transition(current,next){Ok((changes,binding))=>return Ok((changes,None,Some(binding))),Err(e)=>e};
    let layer_numeric_error=match draft_rig_bridge::plan_numeric_layer_binding(current,next){Ok((layer,binding))=>return Ok((Vec::new(),Some(layer),Some(binding))),Err(e)=>e};
    let replace_error=match draft_rig_bridge::plan_replace_input_binding(current,next){Ok(binding)=>return Ok((Vec::new(),None,Some(binding))),Err(e)=>e};
    Err(format!("base: {base_error}; layer: {layer_error}; add binding: {add_error}; remove binding: {remove_error}; numeric binding: {numeric_error}; numeric layer binding: {layer_numeric_error}; replace binding: {replace_error}"))
}
fn check_timed_history_roundtrip(next:&Draft)->Result<(),String>{
    let mut reverse=next.clone();if !reverse.undo().map_err(str::to_owned)?{return Err("missing timed undo".into());}
    let (changes,layer,binding)=plan_transition(next.raw(),reverse.raw()).map_err(|e|format!("timed edit cannot be undone: {e}"))?;
    if changes.is_empty()&&layer.is_none()&&binding.is_none(){return Err("timed edit would produce an empty undo".into());}
    let (changes,layer,binding)=plan_transition(reverse.raw(),next.raw()).map_err(|e|format!("timed edit cannot be redone: {e}"))?;
    if changes.is_empty()&&layer.is_none()&&binding.is_none(){return Err("timed edit would produce an empty redo".into());}Ok(())
}
/// Builds independent CPU resources, without consuming or updating the live
/// playback. Candidate compilation does not demonstrate GPU readiness or
/// preserve clock/input state by itself; this function cannot publish anything.
pub fn prepare(revision:u64,current:&Inspection,draft:&Draft,path:Option<&Path>)->Result<Option<StagedScene>,String> {
    if revision==0{return Err("invalid project revision".into());}
    let (changes,layer_change,input_binding)=plan_transition(current.raw(),draft.raw())?;
    if changes.is_empty() && layer_change.is_none() && input_binding.is_none(){return Ok(None);}
    let inspection=crate::project_inspect::inspect_value(draft.raw().clone()).map_err(|e|format!("draft inspection: {e:?}"))?;
    let scene=Rc::new(crate::static_project::from_inspection_at(&inspection,path)?);
    let meshes=AnimatedMeshes::compile(&inspection)?;
    let masks=AnimatedMasks::compile(&scene,&inspection)?;
    let order=AnimatedOrder::compile(&scene,&inspection)?;
    Ok(Some(StagedScene{revision,changes,layer_change,input_binding,inspection,scene,meshes,masks,order}))
}
/// A proposed history transition and its CPU scene, both isolated from the
/// caller. They must be published together only after all future CPU/GPU and
/// host guards succeed; this type does not provide publication or persistence.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum HistoryOperation {Edit,CoalescedEdit,Undo,Redo}
pub struct StagedDraft {draft:Draft,scene:StagedScene,source_history:crate::project_properties::DraftCheckpoint,source_revision:u64,operation:HistoryOperation}
impl StagedDraft {
    /// Only the draft/revision guard. Playback, host and GPU each require their
    /// own final checks, and publication remains intentionally unimplemented.
    pub fn is_current(&self,draft:&Draft,revision:u64)->bool{revision==self.source_revision && self.source_history.is_current(draft)}
    pub fn draft(&self)->&Draft{&self.draft}
    pub fn operation(&self)->HistoryOperation{self.operation}
    pub fn scene(&self)->&StagedScene{&self.scene}
    /// Consumes the proposed history only if the source still matches. This is
    /// not a combined CPU/GPU commit and cannot validate their independent guards.
    pub fn into_draft(self,source:&Draft,revision:u64)->Result<Draft,String>{
        if !self.is_current(source,revision){return Err("stale draft candidate".into());}Ok(self.draft)
    }
}
pub enum DraftAction<'a> {SetText {id:&'a str,field:crate::project_properties::BindingField,text:&'a str},SetTextAt {id:&'a str,field:crate::project_properties::BindingField,text:&'a str,now_ms:u64},Set {id:&'a str,field:crate::project_properties::Field,value:f64},SetBinding {id:&'a str,field:crate::project_properties::BindingField,source:&'a str},Undo,Redo}
/// Stage a single draft operation without changing the input draft or its undo
/// and redo stacks. A history operation is meaningful only against the exact
/// project currently represented by the draft; refuse stale/divergent input.
pub fn prepare_action(revision:u64,current:&Inspection,draft:&Draft,action:DraftAction<'_>,path:Option<&Path>)->Result<Option<StagedDraft>,String>{
    if revision==0{return Err("invalid project revision".into());}
    if current.raw()!=draft.raw(){return Err("draft does not match current project".into());}
    let timed=match &action {DraftAction::SetTextAt{id,field,text,now_ms}=>Some((*id,*field,*text,*now_ms)),_=>None};
    let mut operation=match &action {DraftAction::Undo=>HistoryOperation::Undo,DraftAction::Redo=>HistoryOperation::Redo,_=>HistoryOperation::Edit};
    let source_history=draft.checkpoint();let mut next=draft.clone();
    let changed=match action {
        DraftAction::SetText{id,field,text}=>next.set_inspector_text(id,field,text),
        DraftAction::SetTextAt{id,field,text,now_ms}=>next.set_inspector_text_at(id,field,text,now_ms).map(|(changed,coalesced)|{if coalesced{operation=HistoryOperation::CoalescedEdit;}changed}),
        DraftAction::Set{id,field,value}=>next.set(id,field,value),
        DraftAction::SetBinding{id,field,source}=>next.set_binding(id,field,source),
        DraftAction::Undo=>next.undo(),DraftAction::Redo=>next.redo(),
    }.map_err(str::to_owned)?;
    if !changed{return Ok(None);}
    if let Some((id,field,text,now_ms))=timed {
        if let Err(error)=check_timed_history_roundtrip(&next){
            if operation!=HistoryOperation::CoalescedEdit{return Err(error);}
            // Preserve the edit as a separate step if combining it would make
            // undo/redo unavailable. This intentionally differs from WebView's
            // history grouping, but avoids blocking or losing a valid edit.
            next=draft.clone();let (changed,merged)=next.set_inspector_text_at_unmerged(id,field,text,now_ms).map_err(str::to_owned)?;
            if !changed||merged{return Err("invalid timed fallback".into());}
            check_timed_history_roundtrip(&next)?;operation=HistoryOperation::Edit;
        }
    }
    let scene=prepare(revision,current,&next,path)?.ok_or("history operation produced no scene change")?;
    Ok(Some(StagedDraft{draft:next,scene,source_history,source_revision:revision,operation}))
}
#[cfg(test)] mod tests {
 use super::*;
 use crate::project_properties::Field;
 #[test] fn timed_numeric_edits_preserve_empty_and_null_bindings_through_history(){
    use crate::project_properties::BindingField;
    for bindings in [serde_json::json!({}),serde_json::Value::Null] {
        let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();sprite["baseBindings"]=bindings;raw["objects"]=serde_json::json!([sprite]);
        let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();
        let id=raw["objects"][0]["id"].as_str().unwrap();let draft=Draft::new(&raw).unwrap();
        let edit=prepare_action(1,&inspect(&raw),&draft,DraftAction::SetTextAt{id,field:BindingField::X,text:"5",now_ms:1},None).unwrap().unwrap();
        assert_eq!(edit.draft().raw()["objects"][0]["baseBindings"],raw["objects"][0]["baseBindings"]);
        let undo=prepare_action(2,&inspect(edit.draft().raw()),edit.draft(),DraftAction::Undo,None).unwrap().unwrap();assert_eq!(undo.draft().raw(),&raw);
        let redo=prepare_action(3,&inspect(&raw),undo.draft(),DraftAction::Redo,None).unwrap().unwrap();assert_eq!(redo.draft().raw(),edit.draft().raw());
    }
 }
 #[test] fn timed_coalescing_cannot_publish_an_unreversible_step(){
    use crate::project_properties::BindingField;
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();let original=inspect(&raw);let id=raw["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&raw).unwrap();
    let first=prepare_action(1,&original,&draft,DraftAction::SetTextAt{id,field:BindingField::X,text:"5",now_ms:1},None).unwrap().unwrap();draft=first.into_draft(&draft,1).unwrap();let snapshot=draft.raw().clone();let checkpoint=draft.checkpoint();
    let fallback=prepare_action(2,&inspect(&snapshot),&draft,DraftAction::SetTextAt{id,field:BindingField::X,text:"0",now_ms:2},None).unwrap().unwrap();assert_eq!(fallback.operation(),HistoryOperation::Edit);assert!(checkpoint.is_current(&draft));assert_eq!(draft.raw(),&snapshot);
    let mut next=fallback.into_draft(&draft,2).unwrap();assert_eq!(next.raw()["objects"][0]["base"]["x"].as_f64(),Some(0.));assert_eq!(next.history_depths(),(2,0));assert!(next.undo().unwrap());assert_eq!(next.raw(),&snapshot);assert!(next.undo().unwrap());assert_eq!(next.raw(),&raw);
 }
 #[test] fn staged_actions_preserve_history_on_failure_or_cancellation(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=p["objects"][0].clone();a.as_object_mut().unwrap().remove("artMesh");a["script"]="layer = 0".into();a["base"]["layer"]=0.into();p["objects"]=serde_json::json!([a]);
    let inspect=|v:&serde_json::Value|crate::project_inspect::inspect_reader(serde_json::to_vec(v).unwrap().as_slice()).unwrap();let original=inspect(&p);
    let id=p["objects"][0]["id"].as_str().unwrap();let draft=Draft::new(&p).unwrap();
    assert!(prepare_action(1,&original,&draft,DraftAction::Undo,None).unwrap().is_none());assert!(prepare_action(0,&original,&draft,DraftAction::Undo,None).is_err());
    assert!(prepare_action(1,&original,&draft,DraftAction::Set{id,field:Field::Layer,value:f64::NAN},None).is_err());
    let candidate=prepare_action(1,&original,&draft,DraftAction::Set{id,field:Field::Layer,value:2.},None).unwrap().unwrap();
    assert_eq!(draft.raw(),&p);assert!(candidate.is_current(&draft,1));assert!(!candidate.is_current(&draft,2));
    let mut check=draft.clone();assert!(!check.undo().unwrap());assert!(!check.redo().unwrap());assert!(candidate.is_current(&check,1));
    assert!(check.set(id,Field::Layer,3.).unwrap());assert!(check.undo().unwrap());assert_eq!(check.raw(),draft.raw());assert!(!candidate.is_current(&check,1));assert!(candidate.is_current(&draft,1));
    let edited=inspect(candidate.draft().raw());assert!(prepare_action(1,&edited,&draft,DraftAction::Redo,None).is_err());
    let undone=prepare_action(2,&edited,candidate.draft(),DraftAction::Undo,None).unwrap().unwrap();assert_eq!(undone.draft().raw(),&p);
    let redone=prepare_action(3,&original,undone.draft(),DraftAction::Redo,None).unwrap().unwrap();assert_eq!(redone.draft().raw(),candidate.draft().raw());
    assert_eq!(candidate.draft().raw()["objects"][0]["base"]["layer"],2.);
    assert!(redone.into_draft(&check,3).is_err());assert!(candidate.into_draft(&draft,1).is_ok());
    let mut bound=p.clone();bound["objects"][0]["baseBindings"]=serde_json::json!({"x":"mouse.x"});let bound_inspection=inspect(&bound);let bound_draft=Draft::new(&bound).unwrap();
    let x=bound["objects"][0]["base"]["x"].as_f64().unwrap();let proposed=prepare_action(4,&bound_inspection,&bound_draft,DraftAction::Set{id,field:Field::X,value:x+1.},None).unwrap().unwrap();
    assert_eq!(proposed.draft().raw()["objects"][0]["base"]["x"].as_f64(),Some(x+1.));assert!(proposed.draft().raw()["objects"][0].get("baseBindings").is_none());drop(proposed);
    assert_eq!(bound_draft.raw(),&bound);let mut check=bound_draft.clone();assert!(!check.undo().unwrap());
 }
 #[test] fn expression_to_original_number_preserves_exact_candidate_floats(){
    use crate::project_properties::BindingField;
    // Use several edge-case computed floats in unrelated project data and a
    // child pose. Preparation must never round-trip any of them through JSON.
    for bits in [0x3fbf9add3746f65fu64,0x3fd5555555555555,0x400921fb54442d18,0x40810fffffffffff,0x3ff0000000000001] {
        let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut parent=p["objects"][0].clone();let mut child=p["objects"][1].clone();for obj in [&mut parent,&mut child]{obj.as_object_mut().unwrap().remove("artMesh");obj["script"]="".into();}
        parent["id"]="a".into();parent["base"]["x"]=546.into();parent["baseBindings"]=serde_json::json!({"x":"546+mouse.x*200"});
        child["id"]="b".into();child["parentId"]="a".into();child["base"]["x"]=serde_json::json!(f64::from_bits(bits));p["objects"]=serde_json::json!([parent,child]);p["future_float"]=serde_json::json!(f64::from_bits(bits));
        let original=crate::project_inspect::inspect_value(p.clone()).unwrap();let draft=Draft::new(&p).unwrap();
        let stage=prepare_action(42,&original,&draft,DraftAction::SetTextAt{id:"a",field:BindingField::X,text:"546",now_ms:10},None).unwrap().unwrap();
        assert_eq!(stage.scene.inspection.raw(),stage.draft.raw());assert!(stage.scene.matches_source(42,&original),"{bits:x}");
        let next=stage.into_draft(&draft,42).unwrap();let current=crate::project_inspect::inspect_value(next.raw().clone()).unwrap();let undo=prepare_action(43,&current,&next,DraftAction::Undo,None).unwrap().unwrap();assert!(undo.scene.matches_source(43,&current));assert_eq!(undo.draft.raw(),&p);
    }
 }
 #[test] fn contradictory_internal_plans_are_never_current(){
    use crate::project_properties::BindingField;
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut item=p["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["script"]="".into();p["objects"]=serde_json::json!([item]);
    let data=serde_json::to_vec(&p).unwrap();let original=crate::project_inspect::inspect_reader(data.as_slice()).unwrap();let id=p["objects"][0]["id"].as_str().unwrap();
    let mut d=Draft::new(&p).unwrap();d.set_binding(id,BindingField::X,"mouse.x").unwrap();let mut stage=prepare(1,&original,&d,None).unwrap().unwrap();assert!(stage.matches_source(1,&original));
    let change=stage.input_binding.as_ref().unwrap();let mut changed=change.before.clone();changed.y+=1.;stage.changes.push(BaseChange{id:change.id.clone(),before:change.before.clone(),after:changed});
    assert!(!stage.matches_source(1,&original));
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=crate::project_playback::ProjectPlayback::new(scene,original).unwrap();assert!(live.begin_speculative_edit(1,&stage).is_err());
 }
 #[test] fn builds_candidate_without_disturbing_active_motion_and_checks_revision(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut item=p["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["script"]="x = time".into();p["objects"]=serde_json::json!([item]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=crate::project_playback::ProjectPlayback::new(scene,inspection).unwrap();
    let original=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let id=p["objects"][0]["id"].as_str().unwrap();let x=p["objects"][0]["base"]["x"].as_f64().unwrap();
    let before=live.prepare(0.,Default::default()).unwrap();let mut draft=Draft::new(&p).unwrap();assert!(prepare(7,&original,&draft,None).unwrap().is_none());
    draft.set(id,Field::X,x+5.).unwrap();let candidate=prepare(7,&original,&draft,None).unwrap().unwrap();
    assert_eq!(candidate.changes.len(),1);assert!(candidate.matches_source(7,&original));assert!(!candidate.matches_source(8,&original));assert!(!candidate.matches_source(0,&original));
    assert!((candidate.scene.geometry.triangles[0].x-before.points[0].x-5.).abs()<0.001);
    let next=live.prepare(1.,Default::default()).unwrap();assert!((next.points[0].x-before.points[0].x-1.).abs()<0.001);assert_eq!(original.raw(),&p);
    let altered=serde_json::json!({"objects":[]});let altered=crate::project_inspect::inspect_reader(serde_json::to_vec(&altered).unwrap().as_slice()).unwrap();assert!(!candidate.matches_source(7,&altered));
    assert!(prepare(0,&original,&draft,None).is_err());
 }
 #[test] fn speculative_frame_uses_fork_and_preserves_visibility_and_live_clock(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut item=p["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["script"]="y = time".into();p["objects"]=serde_json::json!([item]);
    let bytes=serde_json::to_vec(&p).unwrap();let original=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    let source=crate::static_project::from_inspection(&original).unwrap();
    let mut visibility=crate::preview_visibility::PreviewVisibility::new(&source,&original).unwrap();assert!(visibility.select_index(0));
    let mut live=crate::project_motion::ProjectMotion::from_inspection(&original).unwrap();live.tick(0.,Default::default()).unwrap();live.tick(1.,Default::default()).unwrap();
    let id=p["objects"][0]["id"].as_str().unwrap();let x=p["objects"][0]["base"]["x"].as_f64().unwrap();
    let mut draft=Draft::new(&p).unwrap();draft.set(id,Field::X,x+5.).unwrap();let candidate=prepare(4,&original,&draft,None).unwrap().unwrap();
    let mut speculative=live.fork().unwrap();speculative.compare_and_update_bases(&candidate.changes).unwrap();
    let frame=speculative.tick(2.,Default::default()).unwrap();let staged=candidate.render_frame(&source,&visibility,&frame).unwrap();
    assert_eq!(staged.order.len(),1);assert_eq!(staged.selection.as_ref().unwrap().0,id);
    let unchanged=live.tick(2.,Default::default()).unwrap();let old=crate::animated_scene::evaluate(&source,&original,&AnimatedMeshes::compile(&original).unwrap(),&unchanged).unwrap();
    assert_eq!(frame.time,unchanged.time);assert_eq!(frame.seq,unchanged.seq);
    assert!((staged.points[0].x-old[0].x-5.).abs()<0.001);
    assert!(visibility.toggle_index(0));let hidden=candidate.render_frame(&source,&visibility,&frame).unwrap();assert_eq!(hidden.points[0].color[3],0.);
    let mut bad=frame.clone();bad.diagnostics.push("invalid".into());assert!(candidate.render_frame(&source,&visibility,&bad).is_err());
    assert_eq!(original.raw(),&p);assert!(candidate.matches_source(4,&original));
 }
 #[test] fn speculative_opacity_and_skew_change_frame_but_not_live(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="".into();sprite["base"]["opacity"]=1.into();sprite["base"]["skewX"]=0.into();p["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=crate::project_playback::ProjectPlayback::new(scene,inspect()).unwrap();
    let before=live.prepare(0.,Default::default()).unwrap();let id=p["objects"][0]["id"].as_str().unwrap();let mut draft=Draft::new(&p).unwrap();
    draft.set(id,Field::Opacity,0.25).unwrap();draft.set(id,Field::SkewX,20.).unwrap();let stage=prepare(6,&original,&draft,None).unwrap().unwrap();
    assert_eq!(stage.changes.len(),1);let frame=live.begin_speculative_edit(6,&stage).unwrap().render(&live,6,1.,Default::default()).unwrap();
    assert!((frame.frame().points[0].color[3]-0.25).abs()<1e-5);assert!(frame.frame().points.iter().zip(&before.points).any(|(a,b)|(a.x-b.x).abs()>0.01));
    let payload=frame.into_gpu_payload().unwrap();assert!(payload.is_current(&live,6));let _ready=payload.prepare_cpu(&live,6).unwrap();
    let next=live.prepare(1.,Default::default()).unwrap();assert!((next.points[0].color[3]-before.points[0].color[3]).abs()<1e-5);
    assert!(next.points.iter().zip(&before.points).all(|(a,b)|(a.x-b.x).abs()<1e-5));assert_eq!(original.raw(),&p);
    let mut invalid=draft.raw().clone();invalid["objects"][0]["base"]["opacity"]=2.into();assert!(crate::draft_rig_bridge::plan(&p,&invalid).is_err());
 }
 #[test] fn literal_layer_speculates_order_while_preserving_live_frame_and_time(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=p["objects"][0].clone();let mut b=p["objects"][1].clone();a.as_object_mut().unwrap().remove("artMesh");b.as_object_mut().unwrap().remove("artMesh");
    a["script"]="y = time\nlayer = 0".into();a["base"]["layer"]=0.into();b["script"]="layer = 1".into();b["base"]["layer"]=1.into();p["objects"]=serde_json::json!([a,b]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=crate::project_playback::ProjectPlayback::new(scene.clone(),inspect()).unwrap();
    let ids=|order:&[u32],scene:&crate::static_project::StaticProject|order.iter().map(|i|scene.draw_ids[*i as usize].clone()).collect::<Vec<_>>();
    let a_id=p["objects"][0]["id"].as_str().unwrap().to_owned();let b_id=p["objects"][1]["id"].as_str().unwrap().to_owned();
    let a_index=scene.draw_ids.iter().position(|v|v==&a_id).unwrap();let b_index=scene.draw_ids.iter().position(|v|v==&b_id).unwrap();
    assert!(live.preview_visibility().select_index(a_index));assert!(live.preview_visibility().toggle_index(b_index));
    let before=live.prepare(0.,Default::default()).unwrap();assert_eq!(ids(&before.order,&scene),[a_id.clone(),b_id.clone()]);let mut draft=Draft::new(&p).unwrap();draft.set(&a_id,Field::Layer,2.).unwrap();
    let stage=prepare(33,&original,&draft,None).unwrap().unwrap();assert!(stage.layer_change.is_some());assert!(stage.changes.is_empty());assert!(stage.matches_source(33,&original));assert!(!stage.matches_source(34,&original));
    let frame=live.begin_speculative_edit(33,&stage).unwrap().render(&live,33,1.,Default::default()).unwrap();assert_eq!(ids(&frame.frame().order,&stage.scene),[b_id.clone(),a_id.clone()]);
    let ai=stage.scene.draw_ids.iter().position(|v|v==&a_id).unwrap();let staged_first=stage.scene.draws[ai].first as usize;
    let oi=scene.draw_ids.iter().position(|v|v==&a_id).unwrap();let original_first=scene.draws[oi].first as usize;
    assert!((frame.frame().points[staged_first].y-before.points[original_first].y-1.).abs()<1e-5);
    let bi=stage.scene.draw_ids.iter().position(|v|v==&b_id).unwrap();assert_eq!(frame.frame().points[stage.scene.draws[bi].first as usize].color[3],0.);
    assert_eq!(frame.frame().selection.as_ref().map(|s|s.0.as_str()),Some(a_id.as_str()));
    let ready=frame.into_gpu_payload().unwrap().prepare_cpu(&live,33).unwrap();assert!(ready.is_current(&live,33));
    let after=live.prepare(1.,Default::default()).unwrap();assert!(!ready.is_current(&live,33));assert_eq!(ids(&after.order,&scene),[a_id,b_id]);assert!((after.points[0].y-before.points[0].y-1.).abs()<1e-5);
    assert_eq!(original.raw(),&p);
 }
 #[test] fn layer_and_source_edits_do_not_rebuild_or_reset_live_rig(){
    use crate::project_properties::BindingField;
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time\nlayer = time".into();sprite["base"]["layer"]=0.into();p["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspect=||crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut live=crate::project_playback::ProjectPlayback::new(scene,inspect()).unwrap();
    let before=live.prepare(0.,Default::default()).unwrap();let id=p["objects"][0]["id"].as_str().unwrap();let mut layer=Draft::new(&p).unwrap();
    layer.set(id,Field::Layer,2.).unwrap();assert!(prepare(12,&original,&layer,None).is_err());assert_eq!(layer.raw()["objects"][0]["script"],"y = time\nlayer = 2");
    let mut binding=Draft::new(&p).unwrap();binding.set_binding(id,BindingField::X,"mouse.left").unwrap();assert!(prepare(12,&original,&binding,None).is_err());
    assert_eq!(binding.raw()["objects"][0]["baseBindings"]["x"],"mouse.left");let next=live.prepare(1.,Default::default()).unwrap();
    assert!((next.points[0].y-before.points[0].y-1.).abs()<1e-5);assert_eq!(original.raw(),&p);assert!(layer.undo().unwrap());assert_eq!(layer.raw(),&p);assert!(binding.undo().unwrap());assert_eq!(binding.raw(),&p);
 }
 #[test] fn unsupported_binding_mutation_rejects_without_consuming_draft(){
    let p:serde_json::Value=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":0},"baseBindings":{"x":"mouse.x"}}]});
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let mut draft=Draft::new(&p).unwrap();draft.set("a",Field::X,2.).unwrap();
    assert!(prepare(1,&inspection,&draft,None).is_err());assert_eq!(draft.raw()["objects"][0]["base"]["x"],2.);assert_eq!(inspection.raw(),&p);
 }
}
