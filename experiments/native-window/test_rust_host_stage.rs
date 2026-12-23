//! Integration test: real Rust candidate -> SDL host -> fake GPU.
//! Dummy windows, no user project, physical GPU or editor publication.
#[path="gpu_host_stager.rs"] mod gpu_host_stager;
use native_window_rig_demo::{draft_gpu_transaction::{PendingGpu,PendingPreparedGpu,HostEpoch,HostBoundEdit},draft_scene_stage,project_properties::{Draft,Field},project_playback::ProjectPlayback};
use std::rc::Rc;
unsafe extern "C" {
    fn test_rust_host_start()->i32;fn test_rust_host_add()->u32;fn test_rust_host_end();
    fn test_rust_stage_fail(fail:i32);fn test_rust_stage_count()->i32;fn test_rust_abort_count()->i32;
    fn test_rust_window_count()->i32;fn test_rust_surface_count()->i32;
}
struct Host;
impl Drop for Host {fn drop(&mut self){unsafe{test_rust_host_end()}}}
#[test]
fn rust_payload_crosses_sdl_host_and_aborts_before_owner_is_dropped(){
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original).unwrap());let mut live=ProjectPlayback::new(scene,inspect()).unwrap();
    let first=live.prepare(0.,Default::default()).unwrap();let id=raw["objects"][0]["id"].as_str().unwrap();let x=raw["objects"][0]["base"]["x"].as_f64().unwrap();
    let mut draft=Draft::new(&raw).unwrap();draft.set(id,Field::X,x+5.).unwrap();let stage=draft_scene_stage::prepare(3,&original,&draft,None).unwrap().unwrap();
    let make=|live:&mut ProjectPlayback|live.begin_speculative_edit(3,&stage).unwrap().render(live,3,1.,Default::default()).unwrap().into_gpu_payload().unwrap();
    let mut gpu=gpu_host_stager::SdlGpuStager;
    unsafe{test_rust_stage_fail(1)};let payload=make(&mut live);assert!(PendingGpu::prepare(payload,&live,3,4,4,&mut gpu).is_err());
    assert_eq!(unsafe{test_rust_stage_count()},0);unsafe{test_rust_stage_fail(0)};
    let payload=make(&mut live);let pending=PendingGpu::prepare(payload,&live,3,4,4,&mut gpu).unwrap();
    assert!(pending.is_current(&live,3));assert_eq!(unsafe{test_rust_window_count()},2);assert_eq!(unsafe{test_rust_stage_count()},1);
    let mut second=gpu_host_stager::SdlGpuStager;let other=make(&mut live);assert!(PendingGpu::prepare(other,&live,3,4,4,&mut second).is_err());
    pending.cancel();assert_eq!(unsafe{test_rust_abort_count()},1);
    let payload=make(&mut live);let pending=PendingGpu::prepare(payload,&live,3,4,4,&mut gpu).unwrap();
    // Host window changes cancel its slot before Rust releases the arrays.
    assert_ne!(unsafe{test_rust_host_add()},0);assert_eq!(unsafe{test_rust_surface_count()},3);assert_eq!(unsafe{test_rust_abort_count()},2);
    drop(pending);assert_eq!(unsafe{test_rust_abort_count()},2);
    let payload=make(&mut live);let pending=PendingGpu::prepare(payload,&live,3,4,4,&mut gpu).unwrap();assert_eq!(unsafe{test_rust_window_count()},3);
    live.preview_visibility().toggle_index(0);assert!(!pending.is_current(&live,3));drop(pending);assert_eq!(unsafe{test_rust_abort_count()},3);
    // Exercise the CPU-preflighted, host-bound path across the same real SDL
    // host. Explicit invalidation models the integration contract; the editor
    // does not yet wire its real event sources to this epoch.
    let mut epoch=HostEpoch::new();
    let make_bound=|live:&mut ProjectPlayback,epoch:&HostEpoch|HostBoundEdit::begin(epoch,live,3,&stage).unwrap().prepare(epoch,live,1.,Default::default()).unwrap();
    let stale=make_bound(&mut live,&epoch);epoch.invalidate();let staged=unsafe{test_rust_stage_count()};
    assert!(PendingPreparedGpu::prepare(stale,&live,&epoch,5,5,&mut gpu).is_err());assert_eq!(unsafe{test_rust_stage_count()},staged);
    unsafe{test_rust_stage_fail(1)};let candidate=make_bound(&mut live,&epoch);
    assert!(PendingPreparedGpu::prepare(candidate,&live,&epoch,5,5,&mut gpu).is_err());assert_eq!(unsafe{test_rust_stage_count()},staged);unsafe{test_rust_stage_fail(0)};
    let candidate=make_bound(&mut live,&epoch);let pending=PendingPreparedGpu::prepare(candidate,&live,&epoch,5,5,&mut gpu).unwrap();
    assert!(pending.is_current(&live,3,&epoch));assert_eq!(pending.candidate().frame().points[0].color[3],0.);
    // Invalidate before changing windows; host itself aborts its old slot.
    epoch.invalidate();assert!(!pending.is_current(&live,3,&epoch));
    assert_ne!(unsafe{test_rust_host_add()},0);assert_eq!(unsafe{test_rust_surface_count()},4);assert_eq!(unsafe{test_rust_abort_count()},4);
    let candidate=make_bound(&mut live,&epoch);let newer=PendingPreparedGpu::prepare(candidate,&live,&epoch,5,5,&mut second).unwrap();
    drop(pending);assert_eq!(unsafe{test_rust_abort_count()},4);
    let candidate=make_bound(&mut live,&epoch);assert!(PendingPreparedGpu::prepare(candidate,&live,&epoch,5,5,&mut gpu).is_err());
    drop(newer);assert_eq!(unsafe{test_rust_abort_count()},5);
    let last=live.prepare(1.,Default::default()).unwrap();assert_eq!(last.points[0].color[3],0.);assert_eq!(last.points[0].x,first.points[0].x);assert_eq!(original.raw(),&raw);
}
