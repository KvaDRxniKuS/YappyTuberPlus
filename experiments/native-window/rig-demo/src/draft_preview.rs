//! Isolated CPU-only staging of a numeric draft edit. Does not publish state,
//! touch the active rig/GPU/inputs, or write the project or its assets.
use crate::{project_properties::{Draft,Field},project_playback::{PreparedFrame,ProjectPlayback},static_project::StaticProject};
use std::{path::Path,rc::Rc};

pub struct Candidate {pub draft:Draft,pub scene:Rc<StaticProject>,pub playback:ProjectPlayback,pub first_frame:PreparedFrame}
/// On any error the caller's draft and active scene remain untouched. This
/// cannot yet replace live playback: input state, Twitch, GPU upload, clock,
/// selection and commit lifecycle still require a transactional host adapter.
pub fn stage_numeric(draft:&Draft,id:&str,field:Field,value:f64,project_path:Option<&Path>)->Result<Option<Candidate>,String>{
    let mut next=draft.clone();if !next.set(id,field,value).map_err(str::to_owned)? {return Ok(None);}
    let json=serde_json::to_vec(next.raw()).map_err(|e|format!("draft JSON: {e}"))?;
    let inspection=crate::project_inspect::inspect_reader(json.as_slice()).map_err(|e|format!("draft inspection: {e:?}"))?;
    let scene=Rc::new(crate::static_project::from_inspection_at(&inspection,project_path)?);
    let mut playback=ProjectPlayback::new(scene.clone(),inspection)?;
    let first_frame=playback.prepare(0.,Default::default())?;
    Ok(Some(Candidate{draft:next,scene,playback,first_frame}))
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn prepared_candidate_moves_geometry_without_mutating_source_or_live_state(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut item=p["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["script"]="".into();p["objects"]=serde_json::json!([item]);
    let id=p["objects"][0]["id"].as_str().unwrap().to_owned();let old_x=p["objects"][0]["base"]["x"].as_f64().unwrap();let original=p.clone();let draft=Draft::new(&p).unwrap();
    let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());
    let mut live=ProjectPlayback::new(scene,inspection).unwrap();let before=live.prepare(0.,Default::default()).unwrap();
    let staged=stage_numeric(&draft,&id,Field::X,old_x+12.,None).unwrap().unwrap();
    assert!((staged.first_frame.points[0].x-before.points[0].x-12.).abs()<0.001);assert_eq!(draft.raw(),&original);assert_eq!(p,original);
    let after=live.prepare(1.,Default::default()).unwrap();assert_eq!(after.points[0].x,before.points[0].x);
    assert!(stage_numeric(&draft,&id,Field::X,old_x,None).unwrap().is_none());assert!(stage_numeric(&draft,&id,Field::X,f64::NAN,None).is_err());assert_eq!(draft.raw(),&original);
 }
 #[test] fn cpu_only_layer_preview_reorders_without_touching_live_or_source(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut a=p["objects"][0].clone();let mut b=p["objects"][1].clone();a.as_object_mut().unwrap().remove("artMesh");b.as_object_mut().unwrap().remove("artMesh");
    a["base"]["layer"]=0.into();a["script"]="layer = 0".into();b["base"]["layer"]=1.into();b["script"]="layer = 1".into();p["objects"]=serde_json::json!([a,b]);
    let id=p["objects"][0]["id"].as_str().unwrap().to_owned();let other=p["objects"][1]["id"].as_str().unwrap().to_owned();let draft=Draft::new(&p).unwrap();
    let bytes=serde_json::to_vec(&p).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());
    let mut live=ProjectPlayback::new(scene.clone(),inspection).unwrap();let before=live.prepare(0.,Default::default()).unwrap();
    let ids=|indices:&[u32],s:&StaticProject|indices.iter().map(|i|s.draw_ids[*i as usize].clone()).collect::<Vec<_>>();assert_eq!(ids(&before.order,&scene),[id.clone(),other.clone()]);
    let candidate=stage_numeric(&draft,&id,Field::Layer,2.,None).unwrap().unwrap();assert_eq!(ids(&candidate.first_frame.order,&candidate.scene),[other.clone(),id.clone()]);
    assert_eq!(candidate.draft.raw()["objects"][0]["script"],"layer = 2");assert_eq!(draft.raw(),&p);
    let after=live.prepare(1.,Default::default()).unwrap();assert_eq!(ids(&after.order,&scene),[id,other]);assert_eq!(draft.raw(),&p);
 }
 #[test] fn unsupported_compilation_does_not_modify_draft(){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let item=p["objects"][0].clone();p["objects"]=serde_json::json!([item]);p["objects"][0]["baseBindings"]=serde_json::json!({"rotation":"mic.level"});
    let id=p["objects"][0]["id"].as_str().unwrap().to_owned();let x=p["objects"][0]["base"]["x"].as_f64().unwrap();let draft=Draft::new(&p).unwrap();
    assert!(stage_numeric(&draft,&id,Field::X,x+1.,None).is_err());assert_eq!(draft.raw(),&p);
 }
}
