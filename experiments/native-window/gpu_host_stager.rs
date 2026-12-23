//! SDL host implementation for cancellable GPU staging. Only the event thread
//! may call these functions. This does not provide publication or commit.
#[repr(C)] struct ProjectImageInput {rgba:*const u8,width:u32,height:u32}
unsafe extern "C" {
    fn host_stage_project_gpu(images:*const ProjectImageInput,image_count:u32,draws:*const native_window_rig_demo::static_project::Draw,order:*const u32,draw_count:u32,points:*const f32,point_count:u32,revision:u64,frame_revision:u64)->u64;
    fn host_abort_project_gpu(token:u64)->std::ffi::c_int;
    fn host_project_gpu_pending(token:u64)->std::ffi::c_int;
}
/// Event-thread adapter for cancellation-only staging. Not used by the editor:
/// publishing still requires a coordinated CPU/GPU transaction and lifetime
/// ownership after commit. The C host handles window changes by aborting.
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
        if token==0 {Err("GPU candidate staging failed".into())}else{Ok(token)}
    }
    fn is_pending(&self,token:&u64)->bool{unsafe{host_project_gpu_pending(*token)!=0}}
    fn abort(&mut self,token:u64){unsafe{host_abort_project_gpu(token);}}
}
