//! SDL host implementation for guarded GPU staging. Only the event thread
//! may call these functions. The application does not yet publish edits.
#[repr(C)] struct ProjectImageInput {rgba:*const u8,width:u32,height:u32}
#[repr(C)] struct ProjectMaskUpdate {index:u32,rgba:*const u8,width:u32,height:u32}
#[repr(C)] struct ProjectWindowInput {masks:*const ProjectMaskUpdate,mask_count:u32,points:*const f32,transform:*const f32}
#[repr(C)] struct HostWindowProjectInput {id:u32,width:i32,height:i32,input:ProjectWindowInput}
unsafe extern "C" {
    fn host_stage_project_gpu(images:*const ProjectImageInput,image_count:u32,draws:*const native_window_rig_demo::static_project::Draw,order:*const u32,draw_count:u32,points:*const f32,point_count:u32,revision:u64,frame_revision:u64)->u64;
    fn host_stage_project_windows(images:*const ProjectImageInput,image_count:u32,draws:*const native_window_rig_demo::static_project::Draw,order:*const u32,draw_count:u32,views:*const HostWindowProjectInput,view_count:u32,point_count:u32,revision:u64,frame_revision:u64)->u64;
    fn host_abort_project_gpu(token:u64)->std::ffi::c_int;
    fn host_commit_project_gpu(token:u64)->std::ffi::c_int;
    fn host_project_gpu_pending(token:u64)->std::ffi::c_int;
    fn host_stage_failure_text()->*const std::ffi::c_char;
}
/// Event-thread diagnostic for the last rejected staging call. The host keeps
/// the text in static storage; it names the first failed check.
fn stage_failure(prefix:&str)->String {
    // SAFETY: the host returns a non-null pointer to static NUL-terminated text.
    let reason=unsafe{std::ffi::CStr::from_ptr(host_stage_failure_text())};
    format!("{prefix}: {}",reason.to_string_lossy())
}
/// Event-thread adapter. Not used by the editor: lifecycle invalidation,
/// async GPU faults, and ownership after commit still require host integration.
/// The C host handles window changes by aborting the pending stage.
pub struct SdlGpuStager;
impl native_window_rig_demo::draft_gpu_transaction::GpuStager for SdlGpuStager {
    type Token=u64;
    fn stage(&mut self,payload:&native_window_rig_demo::draft_gpu_payload::GpuPayload,revision:u64,frame_revision:u64)->Result<u64,String>{
        use native_window_rig_demo::{fixture_preview::Point,static_project::Draw};
        const {assert!(std::mem::size_of::<Point>()==8*std::mem::size_of::<f32>());assert!(std::mem::size_of::<Draw>()==4*std::mem::size_of::<u32>());}
        let images:Vec<_>=payload.images().iter().map(|image|ProjectImageInput{rgba:image.rgba.as_ptr(),width:image.width,height:image.height}).collect();
        let image_count=u32::try_from(images.len()).map_err(|_|"too many GPU images")?;
        let draw_count=u32::try_from(payload.draws().len()).map_err(|_|"too many GPU draws")?;
        let point_count=u32::try_from(payload.points().len()).map_err(|_|"too many GPU vertices")?;
        // The host copies image bytes and points during this call; the payload
        // keeps draw/order arrays alive until the host candidate is aborted.
        let token=unsafe{host_stage_project_gpu(images.as_ptr(),image_count,payload.draws().as_ptr(),payload.order().as_ptr(),draw_count,payload.points().as_ptr().cast(),point_count,revision,frame_revision)};
        if token==0 {Err(stage_failure("GPU candidate staging failed"))}else{Ok(token)}
    }
    fn is_pending(&self,token:&u64)->bool{unsafe{host_project_gpu_pending(*token)!=0}}
    fn abort(&mut self,token:u64){unsafe{host_abort_project_gpu(token);}}
}

/// Experimental event-thread bridge; not yet used by playback.
///
/// # Safety
/// The caller must keep `payload` alive and immutable while a pending token or
/// any published surface borrows its draw/order arrays. Abort on CPU epoch,
/// camera, clip, window or project changes and revalidate every mask cache
/// immediately before commit. Stop using the payload only after all surfaces
/// have forgotten it. This does not protect against asynchronous GPU faults.
pub unsafe fn stage_window_payload(payload:&native_window_rig_demo::window_gpu_payload::WindowGpuPayload,revision:u64,frame_revision:u64)->Result<u64,String>{
    let images:Vec<_>=payload.images().iter().map(|image|ProjectImageInput{rgba:image.rgba.as_ptr(),width:image.width,height:image.height}).collect();
    let masks:Vec<Vec<_>>=payload.views().iter().map(|view|view.masks.iter().map(|m|ProjectMaskUpdate{index:m.index,rgba:m.image.rgba.as_ptr(),width:m.image.width,height:m.image.height}).collect()).collect();
    let mut views=Vec::new();views.try_reserve_exact(payload.views().len()).map_err(|_|"window GPU: allocation failed")?;
    for (view,mask) in payload.views().iter().zip(&masks){views.push(HostWindowProjectInput{id:view.id,width:view.width,height:view.height,input:ProjectWindowInput{masks:mask.as_ptr(),mask_count:u32::try_from(mask.len()).map_err(|_|"too many masks")?,points:view.points.as_ptr().cast(),transform:view.transform.as_ptr()}});}
    let image_count=u32::try_from(images.len()).map_err(|_|"too many images")?;let draw_count=u32::try_from(payload.draws().len()).map_err(|_|"too many draws")?;
    let count=u32::try_from(views.len()).map_err(|_|"too many windows")?;let point_count=u32::try_from(payload.views().first().ok_or("no windows")?.points.len()).map_err(|_|"too many vertices")?;
    let token=unsafe{host_stage_project_windows(images.as_ptr(),image_count,payload.draws().as_ptr(),payload.order().as_ptr(),draw_count,views.as_ptr(),count,point_count,revision,frame_revision)};
    if token==0{Err(stage_failure("window GPU candidate staging failed"))}else{Ok(token)}
}

// The C host validates every surface and resource before an all-or-nothing
// synchronous ownership swap, without pumping SDL events. This does not make
// asynchronous wgpu errors or device loss detectable.
unsafe impl native_window_rig_demo::draft_gpu_transaction::GpuCommitter for SdlGpuStager {
    fn commit(&mut self,token:&u64)->Result<(),String>{
        if unsafe{host_commit_project_gpu(*token)}==0{Err("GPU candidate commit failed".into())}else{Ok(())}
    }
}

impl native_window_rig_demo::window_playback::WindowGpuStager for SdlGpuStager {
    type Token=u64;
    fn stage(&mut self,payload:&native_window_rig_demo::window_gpu_payload::WindowGpuPayload,revision:u64,frame_revision:u64)->Result<u64,String>{unsafe{stage_window_payload(payload,revision,frame_revision)}}
    fn is_pending(&self,token:&u64)->bool{unsafe{host_project_gpu_pending(*token)!=0}}
    fn abort(&mut self,token:u64){unsafe{host_abort_project_gpu(token);}}
}
unsafe impl native_window_rig_demo::window_playback::WindowGpuCommitter for SdlGpuStager {
    fn commit(&mut self,token:&u64)->Result<(),String>{if unsafe{host_commit_project_gpu(*token)}==0{Err("window GPU candidate commit failed".into())}else{Ok(())}}
}
