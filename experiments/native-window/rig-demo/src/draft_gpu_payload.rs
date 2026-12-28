//! Owns the immutable CPU buffers for a speculative GPU transaction.
//! This module does not call the GPU or publish the candidate.
use crate::{draft_scene_stage::{StagedFrame,StagedScene},fixture_preview::Point,project_images::Image,static_project::{Draw,StaticProject}};
use std::{collections::HashSet,rc::Rc};

/// The GPU stage borrows draws and order even after commit. Keep this owner
/// alive and unchanged until every GPU surface has stopped using those arrays.
/// Image and vertex bytes also stay alive until the staging call returns.
pub struct GpuPayload {
    scene:Rc<StaticProject>,images:Vec<Rc<Image>>,points:Vec<Point>,order:Vec<u32>,
    selection:Option<(String,[[f32;2];4])>,pick_modes:Vec<crate::preview_hit::PickMode>,mask_updates:Vec<crate::animated_masks::MaskUpdate>,
}
impl GpuPayload {
    pub(crate) fn build(stage:&StagedScene,frame:StagedFrame)->Result<Self,String>{
        let scene=stage.scene.clone();
        let draws=&scene.draws;let count=draws.len();let vertices=frame.points.len();
        if count==0 || vertices==0 || vertices%3!=0 || frame.order.len()!=count || frame.pick_modes.len()!=count ||
           u32::try_from(count).is_err() || u32::try_from(vertices).is_err() || u32::try_from(scene.images.len()).is_err(){return Err("invalid GPU stage counts".into());}
        let mut seen=vec![false;count];
        for &index in &frame.order {let seen=seen.get_mut(index as usize).ok_or("invalid GPU draw order")?;if *seen{return Err("duplicate GPU draw order".into());}*seen=true;}
        if frame.points.iter().any(|p|[p.x,p.y,p.color[0],p.color[1],p.color[2],p.color[3],p.uv[0],p.uv[1]].iter().any(|v|!v.is_finite())) {return Err("nonfinite GPU vertex".into());}
        let mut masks=HashSet::new();
        for draw in draws {
            let first=draw.first as usize;let count=draw.count as usize;
            if first%3!=0 || count%3!=0 || first.checked_add(count).is_none_or(|end|end>vertices) ||
                draw.image as usize>=scene.images.len() || draw.mask as usize>=scene.images.len(){return Err("invalid GPU draw".into());}
            if draw.mask!=0 {masks.insert(draw.mask);}
        }
        let mut images=scene.images.clone();let mut updated=HashSet::new();
        for mask in &frame.masks {
            if !masks.contains(&mask.index) || !updated.insert(mask.index){return Err("invalid or duplicate GPU mask".into());}
            images[mask.index as usize]=mask.image.clone();
        }
        // StagedScene starts with an empty animated mask cache: every used mask
        // must be rasterized for this frame, never silently fall back to rest.
        if updated!=masks{return Err("missing animated GPU mask".into());}
        for image in &images {
            let bytes=(image.width as usize).checked_mul(image.height as usize).and_then(|n|n.checked_mul(4)).ok_or("invalid GPU image dimensions")?;
            if image.width==0 || image.height==0 || image.width>u32::MAX/4 || image.rgba.len()!=bytes {return Err("invalid GPU image bytes".into());}
        }
        Ok(Self{scene,images,points:frame.points,order:frame.order,selection:frame.selection,pick_modes:frame.pick_modes,mask_updates:frame.masks})
    }
    pub fn scene(&self)->&StaticProject{&self.scene}
    /// Shared owner for the exact scene whose draw array the GPU borrows.
    /// Retaining this alone does not retain the separate order array; callers
    /// must keep the complete payload alive while any surface uses it.
    pub fn scene_owner(&self)->Rc<StaticProject>{self.scene.clone()}
    pub fn images(&self)->&[Rc<Image>]{&self.images}
    pub fn points(&self)->&[Point]{&self.points}
    pub fn draws(&self)->&[Draw]{&self.scene.draws}
    pub fn order(&self)->&[u32]{&self.order}
    pub fn mask_updates(&self)->&[crate::animated_masks::MaskUpdate]{&self.mask_updates}
    pub fn pick_modes(&self)->&[crate::preview_hit::PickMode]{&self.pick_modes}
    pub fn selection(&self)->Option<&(String,[[f32;2];4])>{self.selection.as_ref()}
}
#[cfg(test)] mod tests {
 use super::*;
 use crate::{draft_scene_stage,project_properties::{Draft,Field},preview_visibility::PreviewVisibility,project_motion::ProjectMotion};
 fn fixture()->(StagedScene,StaticProject,PreviewVisibility,rig_core::Frame){
    let mut p:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=p["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":0});
    let shape=serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":null,"image":null,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":"x = time","shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}});
    p["canvas"]=serde_json::json!({"width":100,"height":100});p["objects"]=serde_json::json!([sprite,shape]);
    let bytes=serde_json::to_vec(&p).unwrap();let inspect=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    let scene=crate::static_project::from_inspection(&inspect).unwrap();let visibility=PreviewVisibility::new(&scene,&inspect).unwrap();
    let id=p["objects"][0]["id"].as_str().unwrap();let x=p["objects"][0]["base"]["x"].as_f64().unwrap();let mut draft=Draft::new(&p).unwrap();draft.set(id,Field::X,x+2.).unwrap();
    let stage=draft_scene_stage::prepare(8,&inspect,&draft,None).unwrap().unwrap();
    let mut motion=ProjectMotion::from_inspection(&inspect).unwrap();motion.tick(0.,Default::default()).unwrap();motion.compare_and_update_bases(&stage.changes).unwrap();
    let frame=motion.tick(10.,Default::default()).unwrap();(stage,scene,visibility,frame)
 }
 #[test] fn animated_masks_override_rest_images_and_buffers_keep_ownership(){
    let (stage,source,visibility,frame)=fixture();let staged=stage.render_frame(&source,&visibility,&frame).unwrap();
    let mask=stage.scene.draws[0].mask as usize;let offset=(10*100+5)*4+3;
    assert_eq!(stage.scene.images[mask].rgba[offset],255);assert_eq!(staged.masks.len(),1);assert_eq!(staged.masks[0].image.rgba[offset],0);
    let payload=GpuPayload::build(&stage,staged).unwrap();assert_eq!(payload.images()[mask].rgba[offset],0);
    let draw=payload.draws().as_ptr();let order=payload.order().as_ptr();let points=payload.points().as_ptr();let image=payload.images()[mask].rgba.as_ptr();
    drop(stage);let payload=Box::new(payload);
    assert_eq!(payload.draws().as_ptr(),draw);assert_eq!(payload.order().as_ptr(),order);assert_eq!(payload.points().as_ptr(),points);assert_eq!(payload.images()[mask].rgba.as_ptr(),image);
    assert_eq!(payload.pick_modes(),[crate::preview_hit::PickMode::Geometry]);
    assert_eq!(payload.order(),[0]);assert_eq!(payload.points().len(),6);
 }
 #[test] fn invalid_payloads_rejected_before_gpu(){
    let (stage,source,visibility,frame)=fixture();
    let make=||stage.render_frame(&source,&visibility,&frame).unwrap();
    let mut missing=make();missing.masks.clear();assert!(GpuPayload::build(&stage,missing).is_err());
    let mut duplicate=make();duplicate.masks.append(&mut make().masks);assert!(GpuPayload::build(&stage,duplicate).is_err());
    let mut order=make();order.order[0]=1;assert!(GpuPayload::build(&stage,order).is_err());
    let mut modes=make();modes.pick_modes.clear();assert!(GpuPayload::build(&stage,modes).is_err());
    let mut point=make();point.points[0].uv[0]=f32::NAN;assert!(GpuPayload::build(&stage,point).is_err());
    let mut empty=make();empty.points.clear();assert!(GpuPayload::build(&stage,empty).is_err());
 }
}
