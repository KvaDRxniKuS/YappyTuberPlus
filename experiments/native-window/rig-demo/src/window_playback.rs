//! Per-window CPU mask preparation from an actual playback evaluation.
//! No GPU, event loop, window lifecycle or visual parity is implied.
use crate::{fixture_preview::Point,project_playback::{PreparedFrame,ProjectPlayback},static_project::StaticProject,window_gpu_payload::{WindowFrameInput,WindowGpuPayload},window_masks::{WindowMaskFrame,WindowMaskLayout,WindowMasks,validate_window_frames,commit_window_frames}};
use std::{collections::HashSet,rc::Rc};

#[derive(Clone,Copy)]
pub struct WindowViewSpec {pub id:u32,pub width:i32,pub height:i32,pub scale:[f64;2],pub offset:[f64;2],pub clip:[f64;4]}
struct WindowCache {id:u32,layout:WindowMaskLayout}
pub struct WindowPlaybackMasks {scene:Rc<StaticProject>,windows:Vec<WindowCache>}
pub struct WindowPlaybackCandidate {frames:Vec<WindowMaskFrame>,payload:WindowGpuPayload,source_points:Vec<Point>,source_order:Vec<u32>}
impl WindowPlaybackCandidate {pub fn payload(&self)->&WindowGpuPayload{&self.payload}}
impl WindowPlaybackMasks {
    /// Window membership is fixed for this cache generation. Rebuild on any
    /// window creation, destruction or project replacement.
    pub fn new(playback:&ProjectPlayback,ids:&[u32])->Result<Self,String>{
        if ids.is_empty()||ids.len()>64{return Err("window playback: invalid window count".into());}
        let mut seen=HashSet::new();let mut windows=Vec::new();windows.try_reserve_exact(ids.len()).map_err(|_|"window playback: allocation failed")?;
        for &id in ids{if id==0||!seen.insert(id){return Err("window playback: invalid window id".into());}windows.push(WindowCache{id,layout:WindowMasks::independent_layout(playback.scene_owner(),playback.inspection())?});}
        Ok(Self{scene:playback.scene_owner().clone(),windows})
    }
    /// The rig is not advanced here. Every view uses the immutable evaluation
    /// that produced `frame` geometry and order. Host view/epoch guards still
    /// have to cover resizes, camera and input changes until GPU publication.
    pub fn stage(&self,playback:&ProjectPlayback,frame:&PreparedFrame,views:&[WindowViewSpec])->Result<WindowPlaybackCandidate,String>{
        if !Rc::ptr_eq(&self.scene,playback.scene_owner())||!frame.is_current(playback)||views.len()!=self.windows.len(){return Err("window playback: stale scene, frame or windows".into());}
        let mut frames=Vec::new();frames.try_reserve_exact(views.len()).map_err(|_|"window playback: allocation failed")?;
        for (cache,view) in self.windows.iter().zip(views){if cache.id!=view.id||view.width<=0||view.height<=0{return Err("window playback: invalid view order or size".into());}frames.push(cache.layout.stage_for_view(frame.evaluated(),&frame.points,view.scale,view.offset,view.clip)?);}
        let inputs:Vec<_>=self.windows.iter().zip(views).zip(&frames).map(|((cache,view),candidate)|WindowFrameInput{id:view.id,width:view.width,height:view.height,layout:&cache.layout,frame:candidate}).collect();
        let payload=WindowGpuPayload::build(&inputs,&frame.order)?;
        Ok(WindowPlaybackCandidate{frames,payload,source_points:frame.points.clone(),source_order:frame.order.clone()})
    }
    /// Call immediately before GPU staging/commit, on the event thread, in
    /// addition to host window/camera/project/input guards. No callbacks may
    /// intervene between final validation and a coordinated publication.
    pub fn validate(&self,playback:&ProjectPlayback,frame:&PreparedFrame,candidate:&WindowPlaybackCandidate)->Result<(),String>{
        if !Rc::ptr_eq(&self.scene,playback.scene_owner())||!frame.is_current(playback)||frame.points!=candidate.source_points||frame.order!=candidate.source_order||candidate.frames.len()!=self.windows.len(){return Err("window playback: stale frame".into());}
        let pairs:Vec<_>=self.windows.iter().zip(&candidate.frames).map(|(cache,frame)|(&cache.layout,frame)).collect();validate_window_frames(&pairs)
    }
    /// Commit CPU caches only, e.g. after a separately guarded synchronous GPU
    /// commit. This method does not publish GPU state or recover device loss.
    pub fn commit_cpu(&mut self,playback:&ProjectPlayback,frame:&PreparedFrame,candidate:WindowPlaybackCandidate)->Result<WindowGpuPayload,String>{
        self.validate(playback,frame,&candidate)?;let WindowPlaybackCandidate{frames,payload,..}=candidate;
        let pairs=self.windows.iter_mut().zip(frames).map(|(cache,frame)|(&mut cache.layout,frame)).collect();commit_window_frames(pairs)?;Ok(payload)
    }
}

#[cfg(test)] mod tests {
 use super::*;
 #[test] fn playback_frame_prepares_distinct_windows_without_advancing_rig(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="masked".into();sprite["base"]["x"]=10.into();sprite["base"]["y"]=10.into();sprite["width"]=20.into();sprite["height"]=20.into();sprite["pivot"]=serde_json::json!({"x":0,"y":0});sprite["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([sprite]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene.clone(),inspection.clone()).unwrap();
    let mut cache=WindowPlaybackMasks::new(&live,&[1,2]).unwrap();assert!(WindowPlaybackMasks::new(&live,&[1,1]).is_err());
    let view=|id,scale|WindowViewSpec{id,width:800,height:600,scale:[scale,scale],offset:[0.,0.],clip:[0.,0.,100.,100.]};let views=[view(1,1.),view(2,2.)];
    let mut frame=live.prepare(0.,Default::default()).unwrap();let seq=frame.evaluated().seq;assert!(frame.is_current(&live));
    let candidate=cache.stage(&live,&frame,&views).unwrap();assert_eq!(frame.evaluated().seq,seq);assert_ne!(candidate.payload().views()[0].masks[0].image.width,candidate.payload().views()[1].masks[0].image.width);
    assert!(cache.stage(&live,&frame,&[views[1],views[0]]).is_err());
    let stale=cache.stage(&live,&frame,&views).unwrap();frame.points[0].x+=1.;assert!(cache.validate(&live,&frame,&candidate).is_err());frame.points[0].x-=1.;
    assert!(cache.validate(&live,&frame,&candidate).is_ok());let owner=cache.commit_cpu(&live,&frame,candidate).unwrap();assert_eq!(owner.views().len(),2);assert!(cache.validate(&live,&frame,&stale).is_err());
    let pending=cache.stage(&live,&frame,&views).unwrap();let next=live.prepare(1.,Default::default()).unwrap();assert!(!frame.is_current(&live));assert!(next.is_current(&live));assert!(cache.validate(&live,&frame,&pending).is_err());
    let other=ProjectPlayback::new(scene,inspection).unwrap();assert!(!next.is_current(&other));assert!(cache.stage(&other,&next,&views).is_err());
 }
}
