//! Isolated CPU-only compilation of scenes containing animated GIFs.
//! The first-frame scene is deliberately not exposed for rendering. Live
//! playback, multiwindow GPU publication, picking and device loss are not yet
//! coordinated; the normal project loader must continue rejecting animation.
use crate::{gif_bindings::{GifBindingBatch,GifBindings},project_inspect::Inspection,static_project::StaticProject};
use std::path::Path;

pub struct GifScene {scene:StaticProject,bindings:GifBindings}
/// Create a fresh timeline and scene for the guarded media publication path.
/// A scene marked `requires_media` must never go through legacy GPU upload.
pub fn compile_for_runtime(inspection:&Inspection,path:Option<&Path>)->Result<(std::rc::Rc<StaticProject>,Option<GifBindings>),String>{
 let (scene,animations)=crate::static_project::from_inspection_at_with_gifs(inspection,path)?;
 let scene=std::rc::Rc::new(scene);let bindings=if scene.requires_media {Some(GifBindings::compile_for_scene(&animations,scene.clone(),0.)?)}else{None};
 Ok((scene,bindings))
}
impl GifScene {
 pub fn compile(inspection:&Inspection,path:Option<&Path>,origin_ms:f64)->Result<Self,String>{
  let (scene,animations)=crate::static_project::from_inspection_at_with_gifs(inspection,path)?;
  let bindings=GifBindings::compile(&animations,&scene.images,&scene.mask_sources,origin_ms)?;
  Ok(Self{scene,bindings})
 }
 pub fn drawable_count(&self)->usize{self.scene.draws.len()}
 pub fn prepare(&self,now_ms:f64)->Result<GifBindingBatch,String>{self.bindings.prepare(now_ms)}
 pub fn validate(&self,batch:&GifBindingBatch)->Result<(),String>{self.bindings.validate(batch)}
 /// Only advances the isolated CPU timeline; does not publish a rendered frame.
 pub fn commit_cpu(&mut self,batch:GifBindingBatch)->Result<(),String>{self.bindings.commit(batch)}
}
#[cfg(test)] mod tests {
 use super::*;
 use base64::{engine::general_purpose::STANDARD,Engine as _};
 use crate::{gif_bindings::GifTarget,static_masks::MaskRegion,window_masks::{WindowMasks,commit_window_frames}};
 use std::{collections::HashMap,rc::Rc};
 #[test] fn decoded_scene_maps_sprite_media_and_file_masks_to_every_window(){
  let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
  let source=format!("data:image/gif;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/media-loop.gif")));
  let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="sprite".into();sprite["image"]=source.clone().into();sprite["mask"]=serde_json::json!({"kind":"file","file":source,"feather":0});
  let mut media=sprite.clone();media["id"]="media".into();media["kind"]="media".into();media["media"]=serde_json::json!({"type":"image","src":source});media["mask"]=serde_json::Value::Null;
  raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([sprite,media]);let bytes=serde_json::to_vec(&raw).unwrap();let inspection=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
  assert!(crate::static_project::from_inspection(&inspection).is_err());let mut project=GifScene::compile(&inspection,None,0.).unwrap();assert_eq!(project.drawable_count(),2);
  let scene=&project.scene;let sprite=scene.draw_ids.iter().position(|id|id=="sprite").unwrap();let media=scene.draw_ids.iter().position(|id|id=="media").unwrap();assert_eq!(scene.draws[sprite].image,scene.draws[media].image);let image_index=scene.draws[sprite].image;let mask_index=scene.draws[sprite].mask;assert_ne!(mask_index,0);
  let mut left=WindowMasks::independent_layout(scene,&inspection).unwrap();let mut right=WindowMasks::independent_layout(scene,&inspection).unwrap();let mut frame=rig_core::Frame::default();for id in &scene.draw_ids{frame.objects.insert(id.clone(),Default::default());}
  let r1=MaskRegion::new([0.,0.],[1.,1.],[100,100]).unwrap();let r2=MaskRegion::new([0.,0.],[2.,2.],[200,200]).unwrap();let regions1=[(sprite,r1)];let regions2=[(sprite,r2)];
  let initial=project.prepare(0.).unwrap();assert_eq!(initial.updates().len(),2);let map=|batch:&GifBindingBatch|batch.updates().iter().filter_map(|u|if let GifTarget::MaskSource(i)=u.target(){Some((i,u.image().clone()))}else{None}).collect::<HashMap<_,_>>();let first_sources=map(&initial);assert_eq!(first_sources.len(),1);assert!(initial.updates().iter().any(|u|u.target()==GifTarget::Texture(image_index)));assert!(first_sources.contains_key(&mask_index));
  let a=left.stage_with_sources(&frame,&scene.geometry.triangles,&regions1,&first_sources).unwrap();let b=right.stage_with_sources(&frame,&scene.geometry.triangles,&regions2,&first_sources).unwrap();commit_window_frames(vec![(&mut left,a),(&mut right,b)]).unwrap();project.commit_cpu(initial).unwrap();
  let next=project.prepare(150.).unwrap();assert_eq!(next.updates().len(),2);let next_sources=map(&next);assert!(!Rc::ptr_eq(first_sources.get(&mask_index).unwrap(),next_sources.get(&mask_index).unwrap()));
  let a=left.stage_with_sources(&frame,&project.scene.geometry.triangles,&regions1,&next_sources).unwrap();let b=right.stage_with_sources(&frame,&project.scene.geometry.triangles,&regions2,&next_sources).unwrap();assert_eq!(a.updates().len(),1);assert_eq!(b.updates().len(),1);assert!(project.validate(&next).is_ok());commit_window_frames(vec![(&mut left,a),(&mut right,b)]).unwrap();project.commit_cpu(next).unwrap();let restored=project.prepare(151.).unwrap();assert!(restored.updates().is_empty());let restored_sources=restored.snapshot().iter().filter_map(|u|if let GifTarget::MaskSource(i)=u.target(){Some((i,u.image().clone()))}else{None}).collect::<HashMap<_,_>>();assert!(Rc::ptr_eq(restored_sources.get(&mask_index).unwrap(),next_sources.get(&mask_index).unwrap()));let mut new_window=WindowMasks::independent_layout(&project.scene,&inspection).unwrap();let fresh=new_window.stage_with_sources(&frame,&project.scene.geometry.triangles,&regions1,&restored_sources).unwrap();assert_eq!(fresh.updates().len(),1);new_window.commit(fresh).unwrap();assert!(new_window.stage_with_sources(&frame,&project.scene.geometry.triangles,&regions1,&restored_sources).unwrap().updates().is_empty());assert_eq!(inspection.raw(),&raw);
 #[test] fn truncated_animated_source_fails_without_a_first_frame_scene(){
  // A header-only GIF must not become a static first frame in the
  // experimental path; the error names the broken object.
  let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
  let bytes=include_bytes!("../tests/fixtures/media-loop.gif");let source=format!("data:image/gif;base64,{}",STANDARD.encode(&bytes[..13]));
  let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="sprite".into();sprite["image"]=source.into();sprite["mask"]=serde_json::Value::Null;
  raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([sprite]);
  let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();
  let err=GifScene::compile(&inspection,None,0.).err().unwrap();assert!(err.contains("image object 0"),"{err}");assert!(err.contains("invalid GIF image"),"{err}");
  assert!(crate::static_project::from_inspection(&inspection).is_err());
 }
 }
}
