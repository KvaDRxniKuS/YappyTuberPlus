//! CPU-only preparation for a base-edit scene. No rig, GPU or file mutation.
//! The host must still stage and atomically publish all windows and masks.
use crate::{animated_masks::AnimatedMasks,animated_meshes::AnimatedMeshes,animated_order::AnimatedOrder,draft_rig_bridge,project_inspect::Inspection,project_properties::Draft,static_project::StaticProject};
use rig_core::instances::BaseChange;
use std::{path::Path,rc::Rc};

pub struct StagedScene {
    revision:u64,
    pub changes:Vec<BaseChange>,
    pub inspection:Inspection,
    pub scene:Rc<StaticProject>,
    pub meshes:AnimatedMeshes,
    pub masks:AnimatedMasks,
    pub order:AnimatedOrder,
}
impl StagedScene {
    /// Project revisions must be unique for every replacement, including a
    /// reopen of identical content; equal poses alone cannot distinguish ABA.
    pub fn matches_source(&self,current_revision:u64,current:&Inspection)->bool {
        current_revision!=0 && current_revision==self.revision &&
          draft_rig_bridge::plan(current.raw(),self.inspection.raw()).is_ok_and(|p|p==self.changes)
    }
}
/// Builds independent CPU resources, without consuming or updating the live
/// playback. Candidate compilation does not demonstrate GPU readiness or
/// preserve clock/input state by itself; this function cannot publish anything.
pub fn prepare(revision:u64,current:&Inspection,draft:&Draft,path:Option<&Path>)->Result<Option<StagedScene>,String> {
    if revision==0{return Err("invalid project revision".into());}
    let changes=draft_rig_bridge::plan(current.raw(),draft.raw())?;
    if changes.is_empty(){return Ok(None);}
    let json=serde_json::to_vec(draft.raw()).map_err(|e|format!("draft JSON: {e}"))?;
    let inspection=crate::project_inspect::inspect_reader(json.as_slice()).map_err(|e|format!("draft inspection: {e:?}"))?;
    let scene=Rc::new(crate::static_project::from_inspection_at(&inspection,path)?);
    let meshes=AnimatedMeshes::compile(&inspection)?;
    let masks=AnimatedMasks::compile(&scene,&inspection)?;
    let order=AnimatedOrder::compile(&scene,&inspection)?;
    Ok(Some(StagedScene{revision,changes,inspection,scene,meshes,masks,order}))
}
#[cfg(test)] mod tests {
 use super::*;
 use crate::project_properties::Field;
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
 #[test] fn unsupported_binding_mutation_rejects_without_consuming_draft(){
    let p:serde_json::Value=serde_json::json!({"objects":[{"id":"a","base":{"x":1,"y":2,"rotation":0},"baseBindings":{"x":"mouse.x"}}]});
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&p).unwrap().as_slice()).unwrap();let mut draft=Draft::new(&p).unwrap();draft.set("a",Field::X,2.).unwrap();
    assert!(prepare(1,&inspection,&draft,None).is_err());assert_eq!(draft.raw()["objects"][0]["base"]["x"],2.);assert_eq!(inspection.raw(),&p);
 }
}
