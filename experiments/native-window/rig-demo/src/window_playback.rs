//! Per-window CPU mask preparation from an actual playback evaluation.
//! No GPU, event loop, window lifecycle or visual parity is implied.
use crate::{fixture_preview::Point,project_playback::{PreparedFrame,ProjectPlayback},static_project::StaticProject,window_gpu_payload::{WindowFrameInput,WindowGpuPayload},window_masks::{WindowMaskFrame,WindowMaskLayout,WindowMasks,validate_window_frames,commit_window_frames}};
use std::{collections::{HashMap,HashSet},rc::Rc};

#[derive(Clone,Copy)]
pub struct WindowViewSpec {pub id:u32,pub width:i32,pub height:i32,pub scale:[f64;2],pub offset:[f64;2],pub clip:[f64;4]}
impl WindowViewSpec {
    /// Return the shader's f32 projection and the corresponding exact
    /// physical-pixel mapping for CPU mask crops. Clip validation remains
    /// the layout's responsibility.
    pub(crate) fn physical_projection(&self)->Result<([f32;4],[f64;2],[f64;2]),String>{
        if self.id==0||self.width<=0||self.height<=0||self.scale.iter().any(|x|!x.is_finite()||*x<=0.)||self.offset.iter().any(|x|!x.is_finite()){return Err("window playback: invalid view order or size".into());}
        let w=self.width as f64;let h=self.height as f64;let t=[(2.*self.scale[0]/w) as f32,(-2.*self.scale[1]/h) as f32,(2.*self.offset[0]/w-1.) as f32,(1.-2.*self.offset[1]/h) as f32];
        if t.iter().any(|x|!x.is_finite())||t[0]<=0.||t[1]>=0.{return Err("window playback: invalid projection".into());}
        let scale=[t[0] as f64*w/2.,-t[1] as f64*h/2.];let offset=[(t[2] as f64+1.)*w/2.,(1.-t[3] as f64)*h/2.];Ok((t,scale,offset))
    }
    /// Derive CPU crops from the exact f32 transform and integer scissor used
    /// by the current preview. This does not account for platform DPI changes
    /// that the SDL surface itself has not reported to the caller.
    pub fn from_preview(id:u32,width:i32,height:i32,geometry:&crate::fixture_preview::FixtureGeometry,panel:crate::fixture_preview::Panel,zoom:f64)->Result<Self,String>{
        if id==0||width<=0||height<=0{return Err("window playback: invalid viewport".into());}
        let t=crate::fixture_preview::clip_transform(geometry,[width as f32,height as f32],panel,zoom)?;
        let left=(panel.x.floor() as i32).clamp(0,width);let top=(panel.y.floor() as i32).clamp(0,height);
        let right=((panel.x+panel.width).ceil() as i32).clamp(0,width);let bottom=((panel.y+panel.height).ceil() as i32).clamp(0,height);
        if right<=left||bottom<=top{return Err("window playback: empty clip".into());}
        let w=width as f64;let h=height as f64;
        Ok(Self{id,width,height,scale:[t[0] as f64*w/2.,-t[1] as f64*h/2.],offset:[(t[2] as f64+1.)*w/2.,(1.-t[3] as f64)*h/2.],clip:[left as f64,top as f64,(right-left) as f64,(bottom-top) as f64]})
    }
}
// Keep CPU preparation within the renderer's existing aggregate limits,
// before constructing per-window layouts or rasterizing any mask.
const MAX_WINDOW_MASK_BYTES:usize=128*1024*1024;
const MAX_WINDOW_VERTEX_BYTES:usize=512*1024*1024;
const MAX_WINDOW_SLOTS:usize=1_000_000;
pub(crate) fn preflight_window_counts(windows:usize,draws:usize,images:usize,points:usize)->Result<(),String>{
    if windows==0||windows>64||draws.checked_mul(windows).is_none_or(|n|n>MAX_WINDOW_SLOTS)||images.checked_mul(windows).is_none_or(|n|n>MAX_WINDOW_SLOTS)||points.checked_mul(std::mem::size_of::<Point>()).and_then(|n|n.checked_mul(windows)).is_none_or(|n|n>MAX_WINDOW_VERTEX_BYTES){return Err("window playback: aggregate geometry budget exceeded".into());}Ok(())
}
pub(crate) fn add_mask_regions(total:&mut usize,regions:&[(usize,crate::static_masks::MaskRegion)])->Result<(),String>{
    let mut next=*total;for (_,region) in regions {next=next.checked_add(region.pixel_bytes()).filter(|n|*n<=MAX_WINDOW_MASK_BYTES).ok_or("window playback: aggregate mask budget exceeded")?;}*total=next;Ok(())
}
pub(crate) fn add_mask_work(total:&mut usize,work:usize)->Result<(),String>{*total=total.checked_add(work).filter(|n|*n<=crate::window_masks::MAX_BATCH_WORK).ok_or("window playback: aggregate mask work budget exceeded")?;Ok(())}
struct WindowCache {id:u32,layout:WindowMaskLayout}
pub struct WindowPlaybackMasks {scene:Rc<StaticProject>,windows:Vec<WindowCache>}
pub struct WindowPlaybackCandidate {frames:Vec<WindowMaskFrame>,payload:WindowGpuPayload,source_points:Vec<Point>,source_order:Vec<u32>,media_unpublished:bool}
impl WindowPlaybackCandidate {pub fn payload(&self)->&WindowGpuPayload{&self.payload}}
impl WindowPlaybackMasks {
    /// Window membership is fixed for this cache generation. Rebuild on any
    /// window creation, destruction or project replacement.
    pub fn new(playback:&ProjectPlayback,ids:&[u32])->Result<Self,String>{
        if ids.is_empty()||ids.len()>64{return Err("window playback: invalid window count".into());}
        let scene=playback.scene_owner();let mask_count=scene.draws.iter().filter(|draw|draw.mask!=0).count();let image_slots=scene.images.len().checked_add(mask_count).ok_or("window playback: aggregate geometry budget exceeded")?;
        preflight_window_counts(ids.len(),scene.draws.len(),image_slots,scene.geometry.triangles.len())?;
        let mut seen=HashSet::new();let mut windows=Vec::new();windows.try_reserve_exact(ids.len()).map_err(|_|"window playback: allocation failed")?;
        for &id in ids{if id==0||!seen.insert(id){return Err("window playback: invalid window id".into());}windows.push(WindowCache{id,layout:WindowMasks::independent_layout(playback.scene_owner(),playback.inspection())?});}
        Ok(Self{scene:playback.scene_owner().clone(),windows})
    }
    pub fn compatible(&self,playback:&ProjectPlayback,ids:&[u32])->bool{Rc::ptr_eq(&self.scene,playback.scene_owner())&&self.windows.len()==ids.len()&&self.windows.iter().zip(ids).all(|(window,id)|window.id==*id)}
    /// The rig is not advanced here. Every view uses the immutable evaluation
    /// that produced `frame` geometry and order. Host view/epoch guards still
    /// have to cover resizes, camera and input changes until GPU publication.
    pub fn stage(&self,playback:&ProjectPlayback,frame:&PreparedFrame,views:&[WindowViewSpec])->Result<WindowPlaybackCandidate,String>{
        if self.scene.requires_media{return Err("window playback: animated media requires a guarded transaction".into());}
        self.stage_inner(playback,frame,views,&HashMap::new(),&HashMap::new(),false)
    }
    /// CPU-only experimental media preparation. This candidate cannot be
    /// committed or sent to a GPU until timeline, textures and mask caches
    /// share a single guarded publication transaction.
    pub(crate) fn stage_with_media(&self,playback:&ProjectPlayback,frame:&PreparedFrame,views:&[WindowViewSpec],textures:&HashMap<u32,Rc<crate::project_images::Image>>,masks:&HashMap<u32,Rc<crate::project_images::Image>>)->Result<WindowPlaybackCandidate,String>{self.stage_inner(playback,frame,views,textures,masks,true)}
    fn stage_inner(&self,playback:&ProjectPlayback,frame:&PreparedFrame,views:&[WindowViewSpec],textures:&HashMap<u32,Rc<crate::project_images::Image>>,masks:&HashMap<u32,Rc<crate::project_images::Image>>,media_unpublished:bool)->Result<WindowPlaybackCandidate,String>{
        if !Rc::ptr_eq(&self.scene,playback.scene_owner())||!frame.is_current(playback)||views.len()!=self.windows.len(){return Err("window playback: stale scene, frame or windows".into());}
        let image_slots=self.windows.first().ok_or("window playback: no windows")?.layout.draws().iter().filter(|d|d.mask!=0).count().checked_add(self.scene.images.len()).ok_or("window playback: aggregate geometry budget exceeded")?;
        preflight_window_counts(views.len(),self.scene.draws.len(),image_slots,frame.points.len())?;
        let mut plans=Vec::new();plans.try_reserve_exact(views.len()).map_err(|_|"window playback: allocation failed")?;let mut mask_bytes=0usize;let mut mask_work=0usize;
        for (cache,view) in self.windows.iter().zip(views){
            if cache.id!=view.id{return Err("window playback: invalid view order or size".into());}
            // Match the f32 uniform actually uploaded to the shader.
            let (t,scale,offset)=view.physical_projection()?;
            let regions=cache.layout.regions_for_view(frame.evaluated(),&frame.points,scale,offset,view.clip)?;add_mask_regions(&mut mask_bytes,&regions)?;
            let work=cache.layout.preflight_work(frame.evaluated(),&regions,masks)?;add_mask_work(&mut mask_work,work)?;plans.push((t,regions));
        }
        // No rasterization or retained vertex copy is attempted before the
        // complete cross-window mask/vertex budget has passed preflight.
        let mut frames=Vec::new();frames.try_reserve_exact(views.len()).map_err(|_|"window playback: allocation failed")?;
        for (cache,(_,regions)) in self.windows.iter().zip(&plans){frames.push(cache.layout.stage_with_sources(frame.evaluated(),&frame.points,regions,masks)?);}
        let inputs:Vec<_>=self.windows.iter().zip(views).zip(&frames).zip(plans.iter().map(|p|p.0)).map(|(((cache,view),candidate),transform)|WindowFrameInput{id:view.id,width:view.width,height:view.height,transform,layout:&cache.layout,frame:candidate}).collect();
        let mut payload=WindowGpuPayload::build(&inputs,&frame.order)?;payload.set_pick_modes(&frame.pick_modes)?;payload.replace_shared_images(textures)?;
        Ok(WindowPlaybackCandidate{frames,payload,source_points:frame.points.clone(),source_order:frame.order.clone(),media_unpublished})
    }
    /// Call immediately before GPU staging/commit, on the event thread, in
    /// addition to host window/camera/project/input guards. No callbacks may
    /// intervene between final validation and a coordinated publication.
    pub fn validate(&self,playback:&ProjectPlayback,frame:&PreparedFrame,candidate:&WindowPlaybackCandidate)->Result<(),String>{
        if !Rc::ptr_eq(&self.scene,playback.scene_owner())||!frame.is_current(playback)||frame.points!=candidate.source_points||frame.order!=candidate.source_order||candidate.payload.pick_modes()!=Some(frame.pick_modes.as_slice())||candidate.frames.len()!=self.windows.len(){return Err("window playback: stale frame".into());}
        let pairs:Vec<_>=self.windows.iter().zip(&candidate.frames).map(|(cache,frame)|(&cache.layout,frame)).collect();validate_window_frames(&pairs)
    }
    // Caller validated every candidate and prevents re-entry. No allocations,
    // callbacks or fallible work may occur after a successful GPU commit.
    fn commit_prevalidated(&mut self,candidate:WindowPlaybackCandidate)->WindowGpuPayload{
        let WindowPlaybackCandidate{frames,payload,..}=candidate;for (cache,frame) in self.windows.iter_mut().zip(frames){cache.layout.commit_prevalidated(frame);}payload
    }
    /// Commit CPU caches only, e.g. after a separately guarded synchronous GPU
    /// commit. This method does not publish GPU state or recover device loss.
    pub fn commit_cpu(&mut self,playback:&ProjectPlayback,frame:&PreparedFrame,candidate:WindowPlaybackCandidate)->Result<WindowGpuPayload,String>{
        if candidate.media_unpublished{return Err("window playback: media transaction is not connected".into());}self.validate(playback,frame,&candidate)?;let WindowPlaybackCandidate{frames,payload,..}=candidate;
        let pairs=self.windows.iter_mut().zip(frames).map(|(cache,frame)|(&mut cache.layout,frame)).collect();commit_window_frames(pairs)?;Ok(payload)
    }
}

/// Event-thread backend; staging copies mask bytes, geometry and transforms.
/// Draw/order arrays are borrowed through abort and after successful commit.
pub trait WindowGpuStager {
    type Token;
    fn stage(&mut self,payload:&WindowGpuPayload,revision:u64,frame_revision:u64)->Result<Self::Token,String>;
    fn is_pending(&self,token:&Self::Token)->bool;
    fn abort(&mut self,token:Self::Token);
}
/// The backend commits all windows synchronously or leaves every old resource
/// active. It must not re-enter host code or mutate a playback/mask candidate.
/// # Safety
/// Implementors must uphold these transactional and no-reentry guarantees.
pub unsafe trait WindowGpuCommitter:WindowGpuStager {fn commit(&mut self,token:&Self::Token)->Result<(),String>;}
/// Owns all borrowed arrays until abort, or transfers them to the caller on
/// successful publish. HostEpoch requires explicit invalidation by the host.
pub struct PendingWindowGpu<'a,B:WindowGpuStager>{candidate:Option<WindowPlaybackCandidate>,backend:&'a mut B,token:Option<B::Token>,host:crate::draft_gpu_transaction::HostSnapshot}
impl<'a,B:WindowGpuStager> PendingWindowGpu<'a,B>{
    pub fn prepare(cache:&WindowPlaybackMasks,playback:&ProjectPlayback,frame:&PreparedFrame,candidate:WindowPlaybackCandidate,host:&crate::draft_gpu_transaction::HostEpoch,revision:u64,frame_revision:u64,backend:&'a mut B)->Result<Self,String>{
        if revision==0||frame_revision==0{return Err("window GPU: invalid revision".into());}
        if candidate.media_unpublished{return Err("window GPU: media transaction is not connected".into());}
        let snapshot=host.snapshot();cache.validate(playback,frame,&candidate)?;let token=backend.stage(candidate.payload(),revision,frame_revision)?;
        if !snapshot.is_current(host)||!backend.is_pending(&token)||cache.validate(playback,frame,&candidate).is_err(){backend.abort(token);return Err("window GPU: stale staging".into());}
        Ok(Self{candidate:Some(candidate),backend,token:Some(token),host:snapshot})
    }
    pub fn is_current(&self,cache:&WindowPlaybackMasks,playback:&ProjectPlayback,frame:&PreparedFrame,host:&crate::draft_gpu_transaction::HostEpoch)->bool{
        self.host.is_current(host)&&self.token.as_ref().is_some_and(|t|self.backend.is_pending(t))&&self.candidate.as_ref().is_some_and(|c|cache.validate(playback,frame,c).is_ok())
    }
    pub fn cancel(self){}
}
impl<B:WindowGpuStager> Drop for PendingWindowGpu<'_,B>{fn drop(&mut self){if let Some(token)=self.token.take(){self.backend.abort(token);}}}
impl<B:WindowGpuCommitter> PendingWindowGpu<'_,B>{
    /// # Safety
    /// The caller must run on the event thread, invalidate `host` for every
    /// camera/window/project/input change, prevent re-entry or concurrent GPU
    /// changes, and keep the returned payload alive while any surface borrows
    /// it. Async errors/device loss and visual parity are not covered.
    pub unsafe fn publish(mut self,cache:&mut WindowPlaybackMasks,playback:&ProjectPlayback,frame:&PreparedFrame,host:&crate::draft_gpu_transaction::HostEpoch)->Result<WindowGpuPayload,String>{
        if !self.is_current(cache,playback,frame,host){return Err("window GPU: stale publication".into());}
        let token=self.token.as_ref().ok_or("window GPU: missing token")?;self.backend.commit(token)?;
        self.token.take();let candidate=self.candidate.take().expect("pending window candidate");Ok(cache.commit_prevalidated(candidate))
    }
}

/// Pending all-window GIF texture and mask transaction. The batch owns its
/// full media snapshot, including unchanged frames needed by new windows.
/// Device loss and async GPU errors remain outside this synchronous contract.
pub struct PendingWindowMediaGpu<'a,B:WindowGpuStager>{candidate:Option<WindowPlaybackCandidate>,media:Option<crate::gif_bindings::GifBindingBatch>,backend:&'a mut B,token:Option<B::Token>,host:crate::draft_gpu_transaction::HostSnapshot}
impl<'a,B:WindowGpuStager> PendingWindowMediaGpu<'a,B>{
 pub fn prepare(cache:&WindowPlaybackMasks,playback:&ProjectPlayback,frame:&PreparedFrame,views:&[WindowViewSpec],bindings:&crate::gif_bindings::GifBindings,batch:crate::gif_bindings::GifBindingBatch,host:&crate::draft_gpu_transaction::HostEpoch,revision:u64,frame_revision:u64,backend:&'a mut B)->Result<Self,String>{
  use crate::gif_bindings::GifTarget;
  if revision==0||frame_revision==0{return Err("window media GPU: invalid revision".into());}if !playback.scene_owner().requires_media||!bindings.matches_scene(playback.scene_owner()){return Err("window media GPU: mismatched media scene".into());}let snapshot=host.snapshot();bindings.validate(&batch)?;
  let mut textures=HashMap::new();let mut masks=HashMap::new();for update in batch.snapshot(){let (target,index)=match update.target(){GifTarget::Texture(i)=>(&mut textures,i),GifTarget::MaskSource(i)=>(&mut masks,i)};if target.insert(index,update.image().clone()).is_some(){return Err("window media GPU: duplicate target".into());}}
  let candidate=cache.stage_with_media(playback,frame,views,&textures,&masks)?;cache.validate(playback,frame,&candidate)?;
  if !snapshot.is_current(host)||bindings.validate(&batch).is_err(){return Err("window media GPU: stale preparation".into());}
  let token=backend.stage(candidate.payload(),revision,frame_revision)?;
  if !snapshot.is_current(host)||!backend.is_pending(&token)||cache.validate(playback,frame,&candidate).is_err()||bindings.validate(&batch).is_err(){backend.abort(token);return Err("window media GPU: stale staging".into());}
  Ok(Self{candidate:Some(candidate),media:Some(batch),backend,token:Some(token),host:snapshot})
 }
 pub fn is_current(&self,cache:&WindowPlaybackMasks,playback:&ProjectPlayback,frame:&PreparedFrame,bindings:&crate::gif_bindings::GifBindings,host:&crate::draft_gpu_transaction::HostEpoch)->bool{
  self.host.is_current(host)&&bindings.matches_scene(playback.scene_owner())&&self.token.as_ref().is_some_and(|t|self.backend.is_pending(t))&&self.candidate.as_ref().is_some_and(|c|cache.validate(playback,frame,c).is_ok())&&self.media.as_ref().is_some_and(|b|bindings.validate(b).is_ok())
 }
 pub fn cancel(self){}
}
impl<B:WindowGpuStager> Drop for PendingWindowMediaGpu<'_,B>{fn drop(&mut self){if let Some(token)=self.token.take(){self.backend.abort(token);}}}
impl<B:WindowGpuCommitter> PendingWindowMediaGpu<'_,B>{
 /// # Safety
 /// Run on the event thread without re-entry; invalidate `host` for every
 /// relevant external change. The backend must implement the transactional
 /// contract, and the caller must retain the returned payload until all GPU
 /// surfaces stop borrowing it. Async failures/device loss are not covered.
 pub unsafe fn publish(mut self,cache:&mut WindowPlaybackMasks,playback:&ProjectPlayback,frame:&PreparedFrame,bindings:&mut crate::gif_bindings::GifBindings,host:&crate::draft_gpu_transaction::HostEpoch)->Result<WindowGpuPayload,String>{
  if !self.is_current(cache,playback,frame,bindings,host){return Err("window media GPU: stale publication".into());}
  self.backend.commit(self.token.as_ref().ok_or("window media GPU: missing token")?)?;self.token.take();
  let candidate=self.candidate.take().expect("validated window media candidate");let media=self.media.take().expect("validated media batch");
  bindings.commit_prevalidated(media);Ok(cache.commit_prevalidated(candidate))
 }
}

#[cfg(test)] mod tests {
 use super::*;
 #[derive(Default)] struct FakeGpu{pending:bool,fail_stage:bool,fail_commit:bool,stages:usize,aborts:usize,commits:usize,draws:*const crate::static_project::Draw}
 impl WindowGpuStager for FakeGpu {
    type Token=u64;
    fn stage(&mut self,payload:&WindowGpuPayload,_:u64,_:u64)->Result<u64,String>{if self.fail_stage{return Err("injected stage failure".into());}assert!(!self.pending);self.pending=true;self.stages+=1;self.draws=payload.draws().as_ptr();Ok(self.stages as u64)}
    fn is_pending(&self,token:&u64)->bool{self.pending&&*token==self.stages as u64}
    fn abort(&mut self,token:u64){assert!(self.is_pending(&token));self.pending=false;self.aborts+=1;}
 }
 unsafe impl WindowGpuCommitter for FakeGpu {fn commit(&mut self,token:&u64)->Result<(),String>{assert!(self.is_pending(token));if self.fail_commit{return Err("injected commit failure".into());}self.pending=false;self.commits+=1;Ok(())}}
 #[test] fn aggregate_budget_rejects_before_rasterizing(){
    use crate::static_masks::MaskRegion;
    let large=MaskRegion::new([0.,0.],[1.,1.],[4096,4096]).unwrap();let small=MaskRegion::new([0.,0.],[1.,1.],[1,1]).unwrap();let mut total=0;
    add_mask_regions(&mut total,&[(0,large)]).unwrap();add_mask_regions(&mut total,&[(0,large)]).unwrap();assert_eq!(total,MAX_WINDOW_MASK_BYTES);
    assert!(add_mask_regions(&mut total,&[(0,small)]).is_err());assert_eq!(total,MAX_WINDOW_MASK_BYTES);
    let mut overflow=usize::MAX;assert!(add_mask_regions(&mut overflow,&[(0,small)]).is_err());assert_eq!(overflow,usize::MAX);
    assert!(preflight_window_counts(64,15_625,15_625,0).is_ok());assert!(preflight_window_counts(64,15_626,1,0).is_err());assert!(preflight_window_counts(64,1,15_626,0).is_err());
    let mut work=0;add_mask_work(&mut work,crate::window_masks::MAX_BATCH_WORK).unwrap();assert!(add_mask_work(&mut work,1).is_err());assert_eq!(work,crate::window_masks::MAX_BATCH_WORK);let mut overflow_work=usize::MAX;assert!(add_mask_work(&mut overflow_work,1).is_err());assert_eq!(overflow_work,usize::MAX);
    assert!(preflight_window_counts(2,1,1,MAX_WINDOW_VERTEX_BYTES/64).is_ok());assert!(preflight_window_counts(2,1,1,MAX_WINDOW_VERTEX_BYTES/64+1).is_err());assert!(preflight_window_counts(2,1,1,usize::MAX).is_err());
 }
 #[test] fn overbudget_multiwindow_candidate_leaves_published_cache_intact(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut item=raw["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["id"]="budget".into();item["script"]="".into();item["base"]["x"]=10.into();item["base"]["y"]=10.into();item["width"]=20.into();item["height"]=20.into();item["pivot"]=serde_json::json!({"x":0,"y":0});item["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([item]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut playback=ProjectPlayback::new(scene,inspection).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();let mut cache=WindowPlaybackMasks::new(&playback,&[1,2,3]).unwrap();
    let normal=|id|WindowViewSpec{id,width:100,height:100,scale:[1.,1.],offset:[0.,0.],clip:[0.,0.,100.,100.]};let views=[normal(1),normal(2),normal(3)];let original=cache.stage(&playback,&frame,&views).unwrap();let owner=cache.commit_cpu(&playback,&frame,original).unwrap();let original_masks:Vec<_>=owner.views().iter().map(|v|v.masks[0].image.clone()).collect();
    let huge=|id|WindowViewSpec{id,width:4096,height:4096,scale:[250.,250.],offset:[-2500.,-2500.],clip:[0.,0.,4096.,4096.]};let bad=[huge(1),huge(2),huge(3)];let error=cache.stage(&playback,&frame,&bad).err().unwrap();assert!(error.contains("aggregate mask budget"),"{error}");
    let next=cache.stage(&playback,&frame,&views).unwrap();for (index,f) in next.frames.iter().enumerate(){assert!(f.updates().is_empty());assert!(Rc::ptr_eq(&original_masks[index],&next.payload().views()[index].masks[0].image));}assert!(frame.is_current(&playback));
 }
 #[test] fn multiwindow_blur_work_rejected_before_any_rasterization(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut item=raw["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["id"]="blur_budget".into();item["script"]="".into();item["base"]["x"]=10.into();item["base"]["y"]=10.into();item["width"]=20.into();item["height"]=20.into();item["pivot"]=serde_json::json!({"x":0,"y":0});item["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":2});raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([item]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection_at_with_window_masks(&inspection,None).unwrap());let mut playback=ProjectPlayback::new(scene,inspection).unwrap();let mut frame=playback.prepare(0.,Default::default()).unwrap();assert!(frame.masks.is_empty());assert_eq!(frame.cost.mask_updates,0);assert!(playback.validate_frame_masks(&frame).is_err());assert!(playback.commit_frame_masks(&mut frame).is_err());assert!(playback.commit_masks(Vec::new()).is_err());let cache=WindowPlaybackMasks::new(&playback,&[1,2,3,4,5]).unwrap();
    let large=|id|WindowViewSpec{id,width:1000,height:1000,scale:[100.,100.],offset:[-1000.,-1000.],clip:[0.,0.,1000.,1000.]};let views=[large(1),large(2),large(3),large(4),large(5)];let error=cache.stage(&playback,&frame,&views).err().unwrap();assert!(error.contains("aggregate mask work budget"),"{error}");
    let small=|id|WindowViewSpec{id,width:100,height:100,scale:[1.,1.],offset:[0.,0.],clip:[0.,0.,100.,100.]};let candidate=cache.stage(&playback,&frame,&[small(1),small(2),small(3),small(4),small(5)]).unwrap();assert!(candidate.frames.iter().all(|f|f.updates().len()==1));assert!(frame.is_current(&playback));
 }
 #[test] fn animated_mask_alpha_changes_consistently_across_windows_and_inversion(){
    use base64::{engine::general_purpose::STANDARD,Engine as _};use crate::gif_bindings::GifBindings;
    for invert in [false,true]{let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let src=format!("data:image/gif;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/media-mask.gif")));let bmp=format!("data:image/bmp;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/scene-basic.bmp")));
        let mut item=raw["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["id"]="gifmask".into();item["script"]="".into();item["image"]=bmp.into();item["base"]["x"]=10.into();item["base"]["y"]=10.into();item["width"]=20.into();item["height"]=20.into();item["pivot"]=serde_json::json!({"x":0,"y":0});item["mask"]=serde_json::json!({"kind":"file","file":src,"feather":0,"invert":invert});raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([item]);
        let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let (scene,animations)=crate::static_project::from_inspection_at_with_gifs(&inspection,None).unwrap();let scene=Rc::new(scene);let mut media=GifBindings::compile_for_scene(&animations,scene.clone(),0.).unwrap();let mut playback=ProjectPlayback::new(scene,inspection).unwrap();let mut frame=playback.prepare(0.,Default::default()).unwrap();assert!(frame.masks.is_empty());assert!(playback.validate_frame_masks(&frame).is_err());assert!(playback.commit_frame_masks(&mut frame).is_err());let mut cache=WindowPlaybackMasks::new(&playback,&[1,2]).unwrap();let view=|id,scale|WindowViewSpec{id,width:800,height:600,scale:[scale,scale],offset:[0.,0.],clip:[0.,0.,100.,100.]};let views=[view(1,1.),view(2,2.)];let host=crate::draft_gpu_transaction::HostEpoch::new();let mut backend=FakeGpu::default();
        let publish=|time,cache:&mut WindowPlaybackMasks,media:&mut GifBindings,backend:&mut FakeGpu|{let batch=media.prepare(time).unwrap();let pending=PendingWindowMediaGpu::prepare(cache,&playback,&frame,&views,media,batch,&host,if time==0. {11}else{12},if time==0. {11}else{12},backend).unwrap();unsafe{pending.publish(cache,&playback,&frame,media,&host)}.unwrap()};
        let first=publish(0.,&mut cache,&mut media,&mut backend);let hit=|payload:&WindowGpuPayload,id,x|{let v=payload.views().iter().find(|v|v.id==id).unwrap();crate::preview_hit::hit(payload.draws(),payload.images(),payload.order(),&v.points,x,20.,|index|v.masks.iter().find(|m|m.index==index).map(|m|m.image.as_ref())).unwrap()};
        for id in [1,2]{assert_eq!(hit(&first,id,12.).is_some(),!invert);assert_eq!(hit(&first,id,28.).is_some(),invert);}
        let second=publish(150.,&mut cache,&mut media,&mut backend);for id in [1,2]{assert_eq!(hit(&second,id,12.).is_some(),invert);assert_eq!(hit(&second,id,28.).is_some(),!invert);assert_eq!(hit(&first,id,12.).is_some(),!invert);}assert_eq!(backend.commits,2);
    }
 }
 #[test] fn independent_gif_texture_and_mask_timelines_publish_coherently(){
    use base64::{engine::general_purpose::STANDARD,Engine as _};use crate::gif_bindings::GifBindings;
    let image=format!("data:image/gif;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/media-loop.gif")));let mask=format!("data:image/gif;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/media-mask-short.gif")));let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut item=raw["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["id"]="both".into();item["script"]="".into();item["image"]=image.into();item["base"]["x"]=10.into();item["base"]["y"]=10.into();item["width"]=20.into();item["height"]=20.into();item["pivot"]=serde_json::json!({"x":0,"y":0});item["mask"]=serde_json::json!({"kind":"file","file":mask,"feather":0});raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([item]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let (scene,animations)=crate::static_project::from_inspection_at_with_gifs(&inspection,None).unwrap();let scene=Rc::new(scene);let image_slot=scene.draws[0].image as usize;assert_eq!(animations.len(),2);let mut media=GifBindings::compile_for_scene(&animations,scene.clone(),0.).unwrap();let mut playback=ProjectPlayback::new(scene,inspection).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();let mut cache=WindowPlaybackMasks::new(&playback,&[1,2]).unwrap();let view=|id,scale|WindowViewSpec{id,width:800,height:600,scale:[scale,scale],offset:[0.,0.],clip:[0.,0.,100.,100.]};let views=[view(1,1.),view(2,2.)];let host=crate::draft_gpu_transaction::HostEpoch::new();let mut backend=FakeGpu::default();
    let publish=|time,revision,cache:&mut WindowPlaybackMasks,media:&mut GifBindings,backend:&mut FakeGpu|{let batch=media.prepare(time).unwrap();let pending=PendingWindowMediaGpu::prepare(cache,&playback,&frame,&views,media,batch,&host,revision,revision,backend).unwrap();unsafe{pending.publish(cache,&playback,&frame,media,&host)}.unwrap()};
    let hit=|payload:&WindowGpuPayload,id,x|{let v=payload.views().iter().find(|v|v.id==id).unwrap();crate::preview_hit::hit(payload.draws(),payload.images(),payload.order(),&v.points,x,20.,|index|v.masks.iter().find(|m|m.index==index).map(|m|m.image.as_ref())).unwrap().is_some()};
    let first=publish(0.,20,&mut cache,&mut media,&mut backend);let mask_next=publish(100.,21,&mut cache,&mut media,&mut backend);let both_next=publish(150.,22,&mut cache,&mut media,&mut backend);
    assert_eq!(&first.images()[image_slot].rgba[..4],&[255,0,0,255]);assert_eq!(&mask_next.images()[image_slot].rgba[..4],&[255,0,0,255]);assert_eq!(&both_next.images()[image_slot].rgba[..4],&[0,0,255,255]);for id in [1,2]{assert!(hit(&first,id,12.));assert!(!hit(&first,id,28.));for payload in [&mask_next,&both_next]{assert!(!hit(payload,id,12.));assert!(hit(payload,id,28.));}}assert_eq!(backend.commits,3);
 }
 #[test] fn media_candidates_include_texture_and_every_window_mask_but_cannot_publish(){
    use base64::{engine::general_purpose::STANDARD,Engine as _};use crate::gif_bindings::{GifBindings,GifTarget};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let src=format!("data:image/gif;base64,{}",STANDARD.encode(include_bytes!("../tests/fixtures/media-loop.gif")));
    let mut item=raw["objects"][0].clone();item.as_object_mut().unwrap().remove("artMesh");item["id"]="animated".into();item["image"]=src.clone().into();item["mask"]=serde_json::json!({"kind":"file","file":src,"feather":0});raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([item]);
    let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let (scene,animations)=crate::static_project::from_inspection_at_with_gifs(&data,None).unwrap();let scene=Rc::new(scene);let image_slot=scene.draws[0].image;let mask_slot=scene.draws[0].mask;
    let mut media=GifBindings::compile_for_scene(&animations,scene.clone(),0.).unwrap();let batch=media.prepare(150.).unwrap();let mut textures=HashMap::new();let mut masks=HashMap::new();for update in batch.snapshot(){match update.target(){GifTarget::Texture(id)=>{textures.insert(id,update.image().clone());},GifTarget::MaskSource(id)=>{masks.insert(id,update.image().clone());}}}assert!(textures.contains_key(&image_slot));assert!(masks.contains_key(&mask_slot));
    assert!(scene.requires_media);assert_eq!(scene.images[mask_slot as usize].rgba,[0,0,0,0]);assert!(scene.mask_sources.contains_key(&mask_slot));assert!(GifBindings::compile_for_scene(&HashMap::new(),scene.clone(),0.).is_err());let mut foreign_assets=animations.clone();let key=foreign_assets.keys().next().unwrap().clone();foreign_assets.insert(key,Rc::new(crate::gif_media::GifMedia::decode(include_bytes!("../tests/fixtures/media-loop.gif")).unwrap()));assert!(GifBindings::compile_for_scene(&foreign_assets,scene.clone(),0.).is_err());let unbound=GifBindings::compile(&animations,&scene.images,&scene.mask_sources,0.).unwrap();assert!(!unbound.matches_scene(&scene));let (foreign,_)=crate::static_project::from_inspection_at_with_gifs(&data,None).unwrap();assert!(!media.matches_scene(&Rc::new(foreign)));assert!(media.matches_scene(&scene));
    let mut playback=ProjectPlayback::new(scene.clone(),data).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();let mut cache=WindowPlaybackMasks::new(&playback,&[1,2]).unwrap();let view=|id,scale|WindowViewSpec{id,width:800,height:600,scale:[scale,scale],offset:[0.,0.],clip:[0.,0.,100.,100.]};let views=[view(1,1.),view(2,2.)];
    let candidate=cache.stage_with_media(&playback,&frame,&views,&textures,&masks).unwrap();assert!(Rc::ptr_eq(&candidate.payload().images()[image_slot as usize],textures.get(&image_slot).unwrap()));assert_eq!(&candidate.payload().images()[image_slot as usize].rgba[..4],&[0,0,255,255]);assert_eq!(candidate.payload().views().len(),2);for view in candidate.payload().views(){assert_eq!(view.masks.len(),1);}assert!(cache.commit_cpu(&playback,&frame,candidate).is_err());
    let candidate=cache.stage_with_media(&playback,&frame,&views,&textures,&masks).unwrap();let mut backend=FakeGpu::default();let host=crate::draft_gpu_transaction::HostEpoch::new();assert!(PendingWindowGpu::prepare(&cache,&playback,&frame,candidate,&host,2,2,&mut backend).is_err());assert_eq!(backend.stages,0);
    let invalid=HashMap::from([(image_slot,Rc::new(crate::project_images::Image{width:1,height:1,rgba:vec![0;4]}))]);assert!(cache.stage_with_media(&playback,&frame,&views,&invalid,&masks).is_err());let invalid=HashMap::from([(999,masks.get(&mask_slot).unwrap().clone())]);assert!(cache.stage_with_media(&playback,&frame,&views,&textures,&invalid).is_err());assert!(media.validate(&batch).is_ok());
    // The combined guarded path binds this exact timeline to both windows.
    assert!(PendingWindowMediaGpu::prepare(&cache,&playback,&frame,&views,&unbound,unbound.prepare(150.).unwrap(),&host,3,3,&mut backend).is_err());assert_eq!(backend.stages,0);
    backend.fail_stage=true;let pending=PendingWindowMediaGpu::prepare(&cache,&playback,&frame,&views,&media,media.prepare(150.).unwrap(),&host,3,3,&mut backend);assert!(pending.is_err());drop(pending);assert_eq!(backend.aborts,0);backend.fail_stage=false;
    let mut host=host;let pending=PendingWindowMediaGpu::prepare(&cache,&playback,&frame,&views,&media,media.prepare(150.).unwrap(),&host,4,4,&mut backend).unwrap();host.invalidate();assert!(!pending.is_current(&cache,&playback,&frame,&media,&host));assert!(unsafe{pending.publish(&mut cache,&playback,&frame,&mut media,&host)}.is_err());assert_eq!(backend.aborts,1);
    let pending=PendingWindowMediaGpu::prepare(&cache,&playback,&frame,&views,&media,media.prepare(150.).unwrap(),&host,5,5,&mut backend).unwrap();media.commit(media.prepare(0.).unwrap()).unwrap();assert!(!pending.is_current(&cache,&playback,&frame,&media,&host));drop(pending);assert_eq!(backend.aborts,2);
    backend.fail_commit=true;let pending=PendingWindowMediaGpu::prepare(&cache,&playback,&frame,&views,&media,media.prepare(150.).unwrap(),&host,6,6,&mut backend).unwrap();assert!(unsafe{pending.publish(&mut cache,&playback,&frame,&mut media,&host)}.is_err());assert_eq!(backend.aborts,3);assert_eq!(media.prepare(150.).unwrap().updates().len(),2);backend.fail_commit=false;
    let pending=PendingWindowMediaGpu::prepare(&cache,&playback,&frame,&views,&media,media.prepare(150.).unwrap(),&host,7,7,&mut backend).unwrap();let owner=unsafe{pending.publish(&mut cache,&playback,&frame,&mut media,&host)}.unwrap();assert_eq!(backend.commits,1);assert_eq!(backend.draws,owner.draws().as_ptr());assert_eq!(&owner.images()[image_slot as usize].rgba[..4],&[0,0,255,255]);let next=media.prepare(151.).unwrap();assert!(next.updates().is_empty());assert_eq!(next.snapshot().len(),2);assert!(cache.stage(&playback,&frame,&views).is_err());
 }
 #[test] fn injected_mesh_masks_follow_real_state_frames_through_guarded_fake_gpu(){
    // Synthetic seam only: production compilation still rejects mesh-backed
    // shape masks. The fake backend is not real GPU or presentation coverage.
    let cases:serde_json::Value=serde_json::from_slice(include_bytes!("../tests/fixtures/mask-mesh-raster-reference.json")).unwrap();
    for inherited in [false,true] {
    let mut shape=cases.as_array().unwrap().iter().find(|v|v["name"]=="state-one"&&v["scale"]==1).unwrap()["shape"].clone();let mut parent=None;let animated_id=if inherited {shape["script"]="".into();shape["parentId"]="parent".into();shape["deformParent"]=true.into();let mut source=cases.as_array().unwrap().iter().find(|v|v["name"]=="parent-neutral"&&v["scale"]==1).unwrap()["parent"].clone();source["script"]="states_art_w0_0 = time\n// @states {\"layers\":[{\"poses\":[{\"at\":0,\"points\":{\"v0\":[6,0],\"v1\":[6,0],\"v2\":[6,0],\"v3\":[6,0]}}]}]}".into();parent=Some(source);"parent"}else{shape["script"]=format!("states_art_w0_0 = time\n{}",shape["script"].as_str().unwrap()).into();"shape"};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="sprite".into();sprite["parentId"]=serde_json::Value::Null;sprite["script"]="".into();sprite["base"]["x"]=0.into();sprite["base"]["y"]=0.into();sprite["width"]=80.into();sprite["height"]=48.into();sprite["pivot"]=serde_json::json!({"x":0,"y":0});sprite["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":80,"y":0},{"x":80,"y":48},{"x":0,"y":48}],"feather":0});raw["canvas"]=serde_json::json!({"width":80,"height":48});let mut objects=vec![sprite,shape];if let Some(source)=parent{objects.push(source);}raw["objects"]=objects.into();
    let data=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let mut scene=crate::static_project::from_inspection(&data).unwrap();let image_slot=scene.draws[0].image as usize;scene.images[image_slot]=Rc::new(crate::project_images::Image{width:1,height:1,rgba:vec![255;4]});let scene=Rc::new(scene);let mut playback=ProjectPlayback::new(scene,data.clone()).unwrap();let mut cache=WindowPlaybackMasks::new(&playback,&[1,2]).unwrap();for window in &mut cache.windows{window.layout.inject_mesh_source(Rc::new(data.clone()),1).unwrap();}
    let view=|id,scale|WindowViewSpec{id,width:160,height:96,scale:[scale,scale],offset:[0.,0.],clip:[0.,0.,160.,96.]};let views=[view(1,1.),view(2,2.)];let mut backend=FakeGpu::default();let mut host=crate::draft_gpu_transaction::HostEpoch::new();
    let first=playback.prepare(0.,Default::default()).unwrap();assert_eq!(first.evaluated().vars[animated_id]["states_art_w0_0"],0.);let candidate=cache.stage(&playback,&first,&views).unwrap();let pending=PendingWindowGpu::prepare(&cache,&playback,&first,candidate,&host,1,1,&mut backend).unwrap();let old=unsafe{pending.publish(&mut cache,&playback,&first,&host)}.unwrap();let original=old.views().iter().map(|v|v.masks[0].image.clone()).collect::<Vec<_>>();let modes=[crate::preview_hit::PickMode::Alpha];for id in [1,2]{assert_eq!(old.hit_editor(id,&modes,15.,8.).unwrap(),Some(0));}
    let next=playback.prepare(1.,Default::default()).unwrap();assert_eq!(next.evaluated().vars[animated_id]["states_art_w0_0"],1.);assert_eq!(first.evaluated().objects["shape"],next.evaluated().objects["shape"]);let stale=cache.stage(&playback,&next,&views).unwrap();for (view,old_image) in stale.payload().views().iter().zip(&original){assert_ne!(view.masks[0].image.rgba,old_image.rgba);}
    let pending=PendingWindowGpu::prepare(&cache,&playback,&next,stale,&host,2,2,&mut backend).unwrap();host.invalidate();assert!(unsafe{pending.publish(&mut cache,&playback,&next,&host)}.is_err());assert_eq!(backend.aborts,1);for (window,original) in cache.windows.iter().zip(&original){let slot=window.layout.draws()[0].mask;assert!(std::ptr::eq(window.layout.masks().image(slot).unwrap().0,original.as_ref()));}
    backend.fail_commit=true;let candidate=cache.stage(&playback,&next,&views).unwrap();let pending=PendingWindowGpu::prepare(&cache,&playback,&next,candidate,&host,3,3,&mut backend).unwrap();assert!(unsafe{pending.publish(&mut cache,&playback,&next,&host)}.is_err());assert_eq!(backend.aborts,2);backend.fail_commit=false;let candidate=cache.stage(&playback,&next,&views).unwrap();let pending=PendingWindowGpu::prepare(&cache,&playback,&next,candidate,&host,4,4,&mut backend).unwrap();let current=unsafe{pending.publish(&mut cache,&playback,&next,&host)}.unwrap();assert_eq!(backend.commits,2);for ((view,window),old_image) in current.views().iter().zip(&cache.windows).zip(&original){let slot=window.layout.draws()[0].mask;assert!(std::ptr::eq(window.layout.masks().image(slot).unwrap().0,view.masks[0].image.as_ref()));assert_ne!(view.masks[0].image.rgba,old_image.rgba);}assert_eq!(old.views()[0].masks[0].image.rgba,original[0].rgba);for id in [1,2]{assert_eq!(old.hit_editor(id,&modes,15.,8.).unwrap(),Some(0));assert_eq!(current.hit_editor(id,&modes,15.,8.).unwrap(),None);}
    }
 }
 #[test] fn playback_frame_prepares_distinct_windows_without_advancing_rig(){
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="masked".into();sprite["base"]["x"]=10.into();sprite["base"]["y"]=10.into();sprite["width"]=20.into();sprite["height"]=20.into();sprite["pivot"]=serde_json::json!({"x":0,"y":0});sprite["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([sprite]);
    let inspection=crate::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=Rc::new(crate::static_project::from_inspection(&inspection).unwrap());let mut live=ProjectPlayback::new(scene.clone(),inspection.clone()).unwrap();
    let mut cache=WindowPlaybackMasks::new(&live,&[1,2]).unwrap();assert!(WindowPlaybackMasks::new(&live,&[1,1]).is_err());
    let view=|id,scale|WindowViewSpec{id,width:800,height:600,scale:[scale,scale],offset:[0.,0.],clip:[0.,0.,100.,100.]};let views=[view(1,1.),view(2,2.)];
    let panel=crate::fixture_preview::Panel{x:200.25,y:10.5,width:300.,height:400.};let derived=WindowViewSpec::from_preview(1,800,600,&scene.geometry,panel,1.25).unwrap();assert_eq!(derived.clip,[200.,10.,301.,401.]);let t=crate::fixture_preview::clip_transform(&scene.geometry,[800.,600.],panel,1.25).unwrap();assert!((derived.scale[0]-t[0] as f64*400.).abs()<1e-12);assert!(WindowViewSpec::from_preview(0,800,600,&scene.geometry,panel,1.).is_err());
    let mut frame=live.prepare(0.,Default::default()).unwrap();let seq=frame.evaluated().seq;assert!(frame.is_current(&live));
    let candidate=cache.stage(&live,&frame,&views).unwrap();assert_eq!(frame.evaluated().seq,seq);assert_ne!(candidate.payload().views()[0].masks[0].image.width,candidate.payload().views()[1].masks[0].image.width);
    assert!(cache.stage(&live,&frame,&[views[1],views[0]]).is_err());
    let stale=cache.stage(&live,&frame,&views).unwrap();frame.points[0].x+=1.;assert!(cache.validate(&live,&frame,&candidate).is_err());frame.points[0].x-=1.;
    let old_mode=frame.pick_modes[0];frame.pick_modes[0]=crate::preview_hit::PickMode::Hidden;assert!(cache.validate(&live,&frame,&candidate).is_err());frame.pick_modes[0]=old_mode;assert!(cache.validate(&live,&frame,&candidate).is_ok());let owner=cache.commit_cpu(&live,&frame,candidate).unwrap();assert_eq!(owner.views().len(),2);let tri=&frame.points[..3];let x=tri.iter().map(|p|p.x as f64).sum::<f64>()/3.;let y=tri.iter().map(|p|p.y as f64).sum::<f64>()/3.;assert_eq!(owner.hit_published_editor(1,x,y).unwrap(),Some(0));frame.pick_modes[0]=crate::preview_hit::PickMode::Hidden;assert_eq!(owner.hit_published_editor(1,x,y).unwrap(),Some(0));frame.pick_modes[0]=old_mode;assert_eq!(owner.hit_editor(1,&frame.pick_modes,x,y).unwrap(),Some(0));assert_eq!(owner.hit_editor(2,&frame.pick_modes,x,y).unwrap(),Some(0));assert!(owner.hit_editor(999,&frame.pick_modes,x,y).is_err());assert!(cache.validate(&live,&frame,&stale).is_err());
    let pending=cache.stage(&live,&frame,&views).unwrap();let next=live.prepare(1.,Default::default()).unwrap();assert!(!frame.is_current(&live));assert!(next.is_current(&live));assert!(cache.validate(&live,&frame,&pending).is_err());
    let mut gpu=FakeGpu::default();let mut epoch=crate::draft_gpu_transaction::HostEpoch::new();
    gpu.fail_stage=true;let candidate=cache.stage(&live,&next,&views).unwrap();assert!(PendingWindowGpu::prepare(&cache,&live,&next,candidate,&epoch,2,2,&mut gpu).is_err());assert_eq!(gpu.aborts,0);gpu.fail_stage=false;
    let candidate=cache.stage(&live,&next,&views).unwrap();let pending=PendingWindowGpu::prepare(&cache,&live,&next,candidate,&epoch,2,2,&mut gpu).unwrap();assert!(pending.is_current(&cache,&live,&next,&epoch));epoch.invalidate();assert!(!pending.is_current(&cache,&live,&next,&epoch));drop(pending);assert_eq!(gpu.aborts,1);
    gpu.fail_commit=true;let candidate=cache.stage(&live,&next,&views).unwrap();let pending=PendingWindowGpu::prepare(&cache,&live,&next,candidate,&epoch,2,2,&mut gpu).unwrap();assert!(unsafe{pending.publish(&mut cache,&live,&next,&epoch)}.is_err());assert_eq!(gpu.aborts,2);gpu.fail_commit=false;
    let candidate=cache.stage(&live,&next,&views).unwrap();let pending=PendingWindowGpu::prepare(&cache,&live,&next,candidate,&epoch,2,2,&mut gpu).unwrap();let owner=unsafe{pending.publish(&mut cache,&live,&next,&epoch)}.unwrap();assert_eq!(gpu.commits,1);assert_eq!(owner.draws().as_ptr(),gpu.draws);assert!(!gpu.pending);
    let other=ProjectPlayback::new(scene,inspection).unwrap();assert!(!next.is_current(&other));assert!(cache.stage(&other,&next,&views).is_err());
 }
}
