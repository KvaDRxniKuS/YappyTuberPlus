//! Isolated manual diagnostic. Four real SDL windows and an intentionally
//! invalid GPU buffer; synthetic fixture only, never opens a user project.
#[path="gpu_host_stager.rs"] mod gpu_host_stager;
use native_window_rig_demo::{draft_gpu_transaction::{HistoryBoundEdit,HostEpoch,PublishedGpu},draft_scene_stage::{self,DraftAction},project_properties::{Draft,Field},project_playback::ProjectPlayback,static_project::{Draw,StaticProject}};
use std::{ffi::{c_char,c_int,CStr},rc::Rc};
#[repr(C)] struct ImageInput{rgba:*const u8,width:u32,height:u32}
unsafe extern "C"{
 fn host_open()->u32;fn host_open_child()->u32;fn host_close();fn host_select(id:u32)->c_int;
 fn host_gpu_backend()->*const c_char;fn host_test_inject_gpu_validation()->c_int;fn host_forget_project_gpu();
 fn host_gpu_project(images:*const ImageInput,count:u32,revision:u64,draws:*const Draw,draw_count:u32)->c_int;
 fn host_gpu_scene_clip(first:u32,overlay_count:u32,x:c_int,y:c_int,w:c_int,h:c_int);
 fn host_gpu_draw(vertices:*const f32,count:u32)->c_int;
 fn host_gpu_project_frame(points:*const f32,count:u32,revision:u64,transform:*const f32)->c_int;
 fn host_gpu_project_order(order:*const u32,count:u32,revision:u64)->c_int;
 fn host_gpu_project_masks(updates:*const std::ffi::c_void,count:u32,revision:u64)->c_int;
 fn host_gpu_fixture_textures(rgba:*const u8,len:usize,enabled:c_int)->c_int;
}
struct Host;
impl Drop for Host{fn drop(&mut self){unsafe{host_close()}}}
// The host must drop before the GPU owner on every return path.
struct OwnedPublication{_host:Host,published:PublishedGpu}
fn initialize(id:u32,scene:&StaticProject)->Result<(),String>{
 let images:Vec<_>=scene.images.iter().map(|v|ImageInput{rgba:v.rgba.as_ptr(),width:v.width,height:v.height}).collect();
 if unsafe{host_select(id)}==0||unsafe{host_gpu_project(images.as_ptr(),u32::try_from(images.len()).map_err(|_|"too many images")?,1,scene.draws.as_ptr(),u32::try_from(scene.draws.len()).map_err(|_|"too many draws")?)}==0{return Err("GPU fixture setup failed".into());}Ok(())
}
fn run()->Result<(),String>{
 let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).map_err(|e|e.to_string())?;
 let mut object=raw["objects"][0].clone();object.as_object_mut().ok_or("invalid fixture")?.remove("artMesh");object["base"]["x"]=0.into();object["script"]="y = time".into();raw["objects"]=serde_json::json!([object]);
 let bytes=serde_json::to_vec(&raw).map_err(|e|e.to_string())?;let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).map_err(|e|format!("inspection: {e:?}"))?;
 let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection)?);let mut playback=ProjectPlayback::new(scene.clone(),inspection.clone())?;
 if std::env::var_os("NATIVE_UI_FONT").is_none(){let win=std::env::var_os("WINDIR").ok_or("WINDIR unavailable")?;std::env::set_var("NATIVE_UI_FONT",std::path::PathBuf::from(win).join("Fonts").join("arial.ttf"));}
 if std::env::var_os("NATIVE_WGPU_BACKEND").is_none(){std::env::set_var("NATIVE_WGPU_BACKEND","dx12");}
 let host=Host;let a=unsafe{host_open()};if a==0{return Err("GPU window unavailable".into());}let mut ids=vec![a];
 for _ in 0..3{let id=unsafe{host_open_child()};if id==0{return Err("additional GPU window unavailable".into());}ids.push(id);}
 for &id in &ids{initialize(id,&scene)?;}let backend=unsafe{host_gpu_backend()};if !backend.is_null(){eprintln!("GPU backend: {}",unsafe{CStr::from_ptr(backend)}.to_string_lossy());}
 playback.prepare(0.,Default::default())?;let id=raw["objects"][0]["id"].as_str().ok_or("missing ID")?;let mut draft=Draft::new(&raw)?;
 let epoch=HostEpoch::new();let mut gpu=gpu_host_stager::SdlGpuStager;
 let first=draft_scene_stage::prepare_action(1,&inspection,&draft,DraftAction::Set{id,field:Field::X,value:5.},None)?.ok_or("first stage missing")?;
 let edit=HistoryBoundEdit::begin(&first,&draft,1,&epoch,&mut playback)?;let candidate=edit.prepare(&draft,&epoch,&playback,1.,Default::default())?;
 let pending=candidate.stage_gpu(&draft,&playback,&epoch,2,2,&mut gpu)?;
 // No event dispatch or re-entry; the owner is retained until all windows close.
 let published=unsafe{pending.publish(&mut draft,&mut playback,1,&epoch)}?;let owned=OwnedPublication{_host:host,published};
 let ui:[f32;24]=[-1.,-1.,0.,1.,1.,1.,0.,0., 3.,-1.,0.,1.,1.,1.,0.,0., -1.,3.,0.,1.,1.,1.,0.,0.];
 for &w in &ids {if unsafe{host_select(w)}==0{return Err("window missing".into());}unsafe{host_gpu_scene_clip(3,0,0,0,800,600)};
  let mut drawn=false;for _ in 0..8{match unsafe{host_gpu_draw(ui.as_ptr(),3)}{1=>{drawn=true;break},0=>std::thread::sleep(std::time::Duration::from_millis(20)),_=>return Err("initial draw failed".into())}}if !drawn{return Err("initial draw timed out".into());}}
 let next=draft_scene_stage::prepare_action(2,playback.inspection(),&draft,DraftAction::Set{id,field:Field::X,value:10.},None)?.ok_or("second stage missing")?;
 let edit=HistoryBoundEdit::begin(&next,&draft,2,&epoch,&mut playback)?;let candidate=edit.prepare(&draft,&epoch,&playback,2.,Default::default())?;
 let pending=candidate.stage_gpu(&draft,&playback,&epoch,3,3,&mut gpu)?;let before=draft.raw().clone();let depths=draft.history_depths();
 eprintln!("Injecting expected unscoped GPU validation error after staging...");
 if unsafe{host_test_inject_gpu_validation()}==0{return Err("GPU validation callback not observed".into());}
 if unsafe{pending.publish(&mut draft,&mut playback,2,&epoch)}.is_ok(){return Err("faulted GPU commit unexpectedly succeeded".into());}
 if draft.raw()!=&before||draft.history_depths()!=depths||playback.inspection().raw()!=&before{return Err("fault changed CPU scene/history".into());}
 let edit=HistoryBoundEdit::begin(&next,&draft,2,&epoch,&mut playback)?;let candidate=edit.prepare(&draft,&epoch,&playback,2.,Default::default())?;
 if candidate.stage_gpu(&draft,&playback,&epoch,4,4,&mut gpu).is_ok(){return Err("faulted GPU accepted new stage".into());}
 for &w in &ids{if unsafe{host_select(w)}==0||unsafe{host_gpu_draw(ui.as_ptr(),3)}!=-1{return Err("faulted surface still accepted a draw".into());}}
 // Observed failure must also reject the regular surface upload entrypoints;
 // this is a boundary check, not atomicity against a later concurrent fault.
 let images:Vec<_>=scene.images.iter().map(|v|ImageInput{rgba:v.rgba.as_ptr(),width:v.width,height:v.height}).collect();
 let transform=[1f32,1.,0.,0.];let order=[0u32];
 if unsafe{host_gpu_project(images.as_ptr(),images.len() as u32,99,scene.draws.as_ptr(),scene.draws.len() as u32)}!=0||
    unsafe{host_gpu_project_frame(ui.as_ptr(),3,99,transform.as_ptr())}!=0||unsafe{host_gpu_project_order(order.as_ptr(),1,99)}!=0||
    unsafe{host_gpu_project_masks(std::ptr::null(),0,99)}!=0||unsafe{host_gpu_fixture_textures(std::ptr::null(),0,0)}!=0 {
    return Err("faulted GPU accepted a surface upload".into());
 }
 if owned.published.frame.points.is_empty(){return Err("published owner unexpectedly empty".into());}
 unsafe{host_forget_project_gpu()};drop(owned);
 eprintln!("Four-window observed GPU fault stops commit, staging, uploads and draw: OK");Ok(())
}
fn main(){
 // First run the independent offscreen fault monitor in a fresh process. The
 // signal is intentionally sticky and cannot be reused for the window test.
 let result=(||->Result<(),String>{let exe=std::env::current_exe().map_err(|e|e.to_string())?;let dir=exe.parent().ok_or("missing diagnostic directory")?;
 let status=std::process::Command::new(dir.join("test-gpu-fault-offscreen.exe")).current_dir(dir).status().map_err(|e|format!("offscreen diagnostic: {e}"))?;
 if !status.success(){return Err(format!("offscreen fault diagnostic failed: {status}"));}run()})();
 if let Err(e)=result{eprintln!("GPU fault diagnostic FAILED: {e}");std::process::exit(1);}
}
