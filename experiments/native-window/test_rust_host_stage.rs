//! Integration test: real Rust candidate -> SDL host -> fake GPU.
//! Dummy windows, no user project, physical GPU or editor publication.
#[path="gpu_host_stager.rs"] mod gpu_host_stager;
use native_window_rig_demo::{draft_gpu_transaction::{PendingGpu,PendingPreparedGpu,HostEpoch,HostBoundEdit,HistoryBoundEdit,GpuStager},draft_scene_stage,project_properties::{Draft,Field,BindingField},project_playback::ProjectPlayback};
use std::rc::Rc;
unsafe extern "C" {
    fn test_rust_expect_window_order(ids:*mut u32)->i32;fn test_rust_reset_stage_counters();
    fn test_rust_host_start()->i32;fn test_rust_host_add()->u32;fn test_rust_host_end();
    fn test_rust_push_copy_key(repeat:i32)->i32;
    fn test_rust_push_inspector_key(enter:i32,repeat:i32)->i32;fn test_rust_push_inspector_navigation(key:i32,shift:i32)->i32;fn host_test_text(text:*const i8,editing:i32,start:i32,length:i32)->i32;fn host_test_mouse_clicks(x:i32,y:i32,clicks:i32)->i32;fn host_event(event:*mut TestEvent,timeout:i32)->i32;
    fn test_rust_inject_gpu_fault()->i32;
    fn test_rust_stage_fail(fail:i32);fn test_rust_stage_count()->i32;fn test_rust_abort_count()->i32;
    fn test_rust_window_count()->i32;fn test_rust_surface_count()->i32;
    fn host_commit_project_gpu(token:u64)->i32;fn test_rust_commit_fail(fail:i32);fn test_rust_commit_count()->i32;fn test_rust_active_valid()->i32;fn test_rust_active_count()->i32;fn test_rust_forgotten()->i32;fn host_forget_project_gpu();
}
#[repr(C)] #[derive(Default)]
struct TestEvent {kind:i32,x:i32,y:i32,width:i32,height:i32,window_id:u32,text:[u8;32],start:i32,length:i32,shift:i32}
fn next_kind(kind:i32)->TestEvent {for _ in 0..100 {let mut e=TestEvent::default();if unsafe{host_event(&mut e,100)}!=0 && e.kind==kind{return e;}}panic!("missing SDL event {kind}")}
struct Host(bool);
impl Host {fn close(&mut self){if self.0 {unsafe{test_rust_host_end()};self.0=false;}}}
impl Drop for Host {fn drop(&mut self){self.close()}}
#[test]
fn rust_payload_crosses_sdl_host_and_aborts_before_owner_is_dropped(){
    assert_eq!(unsafe{test_rust_host_start()},1);let mut host=Host(true);
    // Two independently cropped CPU masks -> owned Rust payload -> SDL ID
    // mapping -> fake GPU staging -> guarded commit -> both CPU caches.
    // This exercises the bridge, not the real GPU or application playback.
    {
        use native_window_rig_demo::{window_masks::{WindowMasks,validate_window_frames,commit_window_frames},window_gpu_payload::{WindowFrameInput,WindowGpuPayload}};
        let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
        let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="mask_test".into();sprite["base"]["x"]=10.into();sprite["base"]["y"]=10.into();sprite["width"]=20.into();sprite["height"]=20.into();sprite["pivot"]=serde_json::json!({"x":0,"y":0});sprite["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});raw["canvas"]=serde_json::json!({"width":100,"height":100});raw["objects"]=serde_json::json!([sprite]);
        let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=native_window_rig_demo::static_project::from_inspection(&inspection).unwrap();
        let mut motion=native_window_rig_demo::project_motion::ProjectMotion::from_inspection(&inspection).unwrap();let frame=motion.tick(0.,Default::default()).unwrap();
        let mut a=WindowMasks::independent_layout(&scene,&inspection).unwrap();let mut b=WindowMasks::independent_layout(&scene,&inspection).unwrap();
        let fa=a.stage_for_view(&frame,&scene.geometry.triangles,[1.,1.],[0.,0.],[0.,0.,100.,100.]).unwrap();
        let fb=b.stage_for_view(&frame,&scene.geometry.triangles,[2.,2.],[0.,0.],[0.,0.,100.,100.]).unwrap();
        let mut ids=[0u32;2];assert_eq!(unsafe{test_rust_expect_window_order(ids.as_mut_ptr())},1);
        let views=[WindowFrameInput{id:ids[0],width:800,height:600,transform:[1.,1.,0.,0.],layout:&a,frame:&fa},WindowFrameInput{id:ids[1],width:800,height:600,transform:[1.,1.,0.,0.],layout:&b,frame:&fb}];
        let order=[0u32];let payload=WindowGpuPayload::build(&views,&order).unwrap();assert_ne!(payload.views()[0].masks[0].image.width,payload.views()[1].masks[0].image.width);
        let token=unsafe{gpu_host_stager::stage_window_payload(&payload,50,50)}.unwrap();assert_eq!(unsafe{test_rust_window_count()},2);
        validate_window_frames(&[(&a,&fa),(&b,&fb)]).unwrap();assert_eq!(unsafe{host_commit_project_gpu(token)},1);commit_window_frames(vec![(&mut a,fa),(&mut b,fb)]).unwrap();
        assert_eq!(unsafe{test_rust_active_valid()},1);unsafe{host_forget_project_gpu();test_rust_reset_stage_counters();}
    }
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
    assert_ne!(unsafe{test_rust_host_add()},0);assert_eq!(unsafe{test_rust_surface_count()},3);assert_eq!(unsafe{test_rust_abort_count()},2);assert!(!pending.is_current(&live,3));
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
    // The real host aborts its old slot on window change; demonstrate that
    // the token check notices even without an explicit epoch invalidation.
    assert_ne!(unsafe{test_rust_host_add()},0);assert_eq!(unsafe{test_rust_surface_count()},4);assert_eq!(unsafe{test_rust_abort_count()},4);
    assert!(!pending.is_current(&live,3,&epoch));epoch.invalidate();
    let candidate=make_bound(&mut live,&epoch);let newer=PendingPreparedGpu::prepare(candidate,&live,&epoch,5,5,&mut second).unwrap();
    drop(pending);assert_eq!(unsafe{test_rust_abort_count()},4);
    let candidate=make_bound(&mut live,&epoch);assert!(PendingPreparedGpu::prepare(candidate,&live,&epoch,5,5,&mut gpu).is_err());
    drop(newer);assert_eq!(unsafe{test_rust_abort_count()},5);
    // History-aware preflight through the real SDL host and fake GPU. A draft
    // can return to identical JSON after undo while retaining different redo
    // history; such an ABA candidate must not reach or remain current on GPU.
    let source_draft=Draft::new(&raw).unwrap();let text_value=format!("{}",x+5.);
    assert!(draft_scene_stage::prepare_action(3,&original,&source_draft,draft_scene_stage::DraftAction::SetText{id,field:BindingField::X,text:"1 +"},None).is_err());assert_eq!(source_draft.raw(),&raw);
    // Feed synthetic events through SDL's real queue/translation into the
    // isolated session; this never wires it to the user-facing editor.
    let mut session=native_window_rig_demo::inspector_edit::InspectorEdit::begin(3,&original,&source_draft,id,BindingField::X,&format!("{}",x)).unwrap();
    assert_eq!(unsafe{test_rust_push_copy_key(0)},1);next_kind(36);
    assert_eq!(unsafe{test_rust_push_inspector_navigation(0,0)},1);let event=next_kind(27);session.text_mut().home(event.shift!=0);assert_eq!(session.text().caret(),0);
    assert_eq!(unsafe{test_rust_push_inspector_navigation(1,1)},1);let event=next_kind(28);session.text_mut().end(event.shift!=0);assert_eq!(session.text().display_parts().2,(0,session.text().text().len()));
    assert_eq!(unsafe{test_rust_push_inspector_navigation(3,0)},1);let event=next_kind(30);session.text_mut().home(event.shift!=0);assert_eq!(session.text().caret(),0);
    assert_eq!(unsafe{test_rust_push_inspector_navigation(4,1)},1);let event=next_kind(31);session.text_mut().end(event.shift!=0);assert_eq!(session.text().display_parts().2,(0,session.text().text().len()));
    assert_eq!(unsafe{test_rust_push_inspector_navigation(2,0)},1);next_kind(29);session.text_mut().select_all();
    assert_eq!(unsafe{host_test_mouse_clicks(10,20,2)},1);let event=next_kind(3);assert_eq!(event.length,2);assert_ne!(event.window_id,0);
    let typed=std::ffi::CString::new(text_value).unwrap();assert_eq!(unsafe{host_test_text(typed.as_ptr(),0,0,0)},1);let event=next_kind(10);let end=event.text.iter().position(|&b|b==0).unwrap();session.text_mut().commit(std::str::from_utf8(&event.text[..end]).unwrap());
    assert_eq!(unsafe{test_rust_push_inspector_key(1,0)},1);let event=next_kind(25);assert_ne!(event.window_id,0);
    let staged_history=session.confirm(&original,&source_draft,3,Some(id),None).unwrap().unwrap();
    let mut cancelled=native_window_rig_demo::inspector_edit::InspectorEdit::begin(3,&original,&source_draft,id,BindingField::X,&format!("{}",x)).unwrap();cancelled.text_mut().commit("9");assert_eq!(unsafe{test_rust_push_inspector_key(0,0)},1);let event=next_kind(26);assert_ne!(event.window_id,0);cancelled.cancel();assert_eq!(source_draft.raw(),&raw);
    let mut composing=native_window_rig_demo::inspector_edit::InspectorEdit::begin(3,&original,&source_draft,id,BindingField::X,&format!("{}",x)).unwrap();let pre=std::ffi::CString::new("7").unwrap();assert_eq!(unsafe{host_test_text(pre.as_ptr(),1,0,1)},1);let event=next_kind(11);let end=event.text.iter().position(|&b|b==0).unwrap();composing.text_mut().preedit(std::str::from_utf8(&event.text[..end]).unwrap(),event.start,event.length);
    assert_eq!(unsafe{test_rust_push_inspector_key(1,0)},1);next_kind(25);assert!(composing.confirm(&original,&source_draft,3,Some(id),None).is_err());
    let mut aba=source_draft.clone();aba.set(id,Field::X,x+1.).unwrap();aba.undo().unwrap();assert_eq!(aba.raw(),source_draft.raw());
    let start=unsafe{test_rust_stage_count()};assert!(HistoryBoundEdit::begin(&staged_history,&aba,3,&epoch,&mut live).is_err());assert_eq!(unsafe{test_rust_stage_count()},start);
    let edit=HistoryBoundEdit::begin(&staged_history,&source_draft,3,&epoch,&mut live).unwrap();let candidate=edit.prepare(&source_draft,&epoch,&live,1.,Default::default()).unwrap();
    assert!(candidate.stage_gpu(&aba,&live,&epoch,8,8,&mut gpu).is_err());assert_eq!(unsafe{test_rust_stage_count()},start);
    let edit=HistoryBoundEdit::begin(&staged_history,&source_draft,3,&epoch,&mut live).unwrap();let candidate=edit.prepare(&source_draft,&epoch,&live,1.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&source_draft,&live,&epoch,8,8,&mut gpu).unwrap();assert!(pending.is_current(&source_draft,&live,3,&epoch));assert!(!pending.is_current(&aba,&live,3,&epoch));assert!((pending.candidate().frame().points[0].x-first.points[0].x-5.).abs()<1e-5);
    drop(pending);assert_eq!(unsafe{test_rust_abort_count()},6);assert_eq!(source_draft.raw(),&raw);
    // Narrow real-rig binding through the SDL host and fake GPU. The extra
    // playback is independent; no CPU/GPU candidate can be committed here.
    let binding_raw=raw.clone();let binding_bytes=serde_json::to_vec(&binding_raw).unwrap();
    let binding_inspect=||native_window_rig_demo::project_inspect::inspect_reader(binding_bytes.as_slice()).unwrap();let binding_original=binding_inspect();
    let binding_scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&binding_original).unwrap());let mut binding_live=ProjectPlayback::new(binding_scene,binding_inspect()).unwrap();let baseline=binding_live.prepare(0.,Default::default()).unwrap();
    let binding_draft=Draft::new(&binding_raw).unwrap();let binding_stage=draft_scene_stage::prepare_action(21,&binding_original,&binding_draft,draft_scene_stage::DraftAction::SetText{id,field:BindingField::X,text:" mouse.x "},None).unwrap().unwrap();
    let inputs=serde_json::from_value(serde_json::json!({"values":{"mouse.x":x+5.}})).unwrap();
    let edit=HistoryBoundEdit::begin(&binding_stage,&binding_draft,21,&epoch,&mut binding_live).unwrap();let candidate=edit.prepare(&binding_draft,&epoch,&binding_live,1.,inputs).unwrap();
    let pending=candidate.stage_gpu(&binding_draft,&binding_live,&epoch,9,9,&mut gpu).unwrap();assert!(pending.is_current(&binding_draft,&binding_live,21,&epoch));
    assert!((pending.candidate().frame().points[0].x-baseline.points[0].x-5.).abs()<1e-5);assert!((pending.candidate().frame().points[0].y-baseline.points[0].y-1.).abs()<1e-5);drop(pending);assert_eq!(unsafe{test_rust_abort_count()},7);assert_eq!(binding_draft.raw(),&binding_raw);
    // Both mouse axes can drive Y while an unrelated X animation continues.
    // Each aborted transaction leaves the authored draft and live frame intact.
    for source in ["mouse.x","mouse.y"] {
        let mut y_raw=raw.clone();y_raw["objects"][0]["script"]="x = time".into();
        let y= y_raw["objects"][0]["base"]["y"].as_f64().unwrap();
        let bytes=serde_json::to_vec(&y_raw).unwrap();let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
        let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original).unwrap());let mut playback=ProjectPlayback::new(scene,inspect()).unwrap();let baseline=playback.prepare(0.,Default::default()).unwrap();
        let draft=Draft::new(&y_raw).unwrap();let stage=draft_scene_stage::prepare_action(22,&original,&draft,draft_scene_stage::DraftAction::SetBinding{id,field:BindingField::Y,source},None).unwrap().unwrap();
        let inputs=if source=="mouse.x" {serde_json::json!({"values":{"mouse.x":y+8.,"mouse.y":y+100.}})}else{serde_json::json!({"values":{"mouse.x":y+100.,"mouse.y":y+8.}})};
        let edit=HistoryBoundEdit::begin(&stage,&draft,22,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,1.,serde_json::from_value(inputs).unwrap()).unwrap();
        let pending=candidate.stage_gpu(&draft,&playback,&epoch,10,10,&mut gpu).unwrap();assert!(pending.is_current(&draft,&playback,22,&epoch));
        assert!((pending.candidate().frame().points[0].x-baseline.points[0].x-1.).abs()<1e-5);assert!((pending.candidate().frame().points[0].y-baseline.points[0].y-8.).abs()<1e-5);
        drop(pending);assert_eq!(draft.raw(),&y_raw);assert_eq!(original.raw(),&y_raw);
        let active=playback.prepare(1.,Default::default()).unwrap();assert!((active.points[0].y-baseline.points[0].y).abs()<1e-5);
    }
    assert_eq!(unsafe{test_rust_abort_count()},9);
    for source in ["mouse.x","mouse.y"] {
        let mut rotation_raw=raw.clone();rotation_raw["objects"][0]["base"]["rotation"]=0.into();
        let bytes=serde_json::to_vec(&rotation_raw).unwrap();let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
        let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original).unwrap());let mut playback=ProjectPlayback::new(scene.clone(),inspect()).unwrap();let mut control=ProjectPlayback::new(scene,inspect()).unwrap();
        playback.prepare(0.,Default::default()).unwrap();control.prepare(0.,Default::default()).unwrap();let baseline=control.prepare(1.,Default::default()).unwrap();
        let draft=Draft::new(&rotation_raw).unwrap();let stage=draft_scene_stage::prepare_action(23,&original,&draft,draft_scene_stage::DraftAction::SetBinding{id,field:BindingField::Rotation,source},None).unwrap().unwrap();
        let values=if source=="mouse.x" {serde_json::json!({"values":{"mouse.x":90.,"mouse.y":0.}})}else{serde_json::json!({"values":{"mouse.x":0.,"mouse.y":90.}})};
        let edit=HistoryBoundEdit::begin(&stage,&draft,23,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,1.,serde_json::from_value(values).unwrap()).unwrap();
        let pending=candidate.stage_gpu(&draft,&playback,&epoch,11,11,&mut gpu).unwrap();assert!(pending.is_current(&draft,&playback,23,&epoch));
        assert!(pending.candidate().frame().points.iter().zip(&baseline.points).any(|(a,b)|(a.x-b.x).abs()>0.01||(a.y-b.y).abs()>0.01));
        drop(pending);assert_eq!(draft.raw(),&rotation_raw);let active=playback.prepare(1.,Default::default()).unwrap();assert!(active.points.iter().zip(&baseline.points).all(|(a,b)|(a.x-b.x).abs()<1e-5&&(a.y-b.y).abs()<1e-5));
    }
    assert_eq!(unsafe{test_rust_abort_count()},11);
    for field in [BindingField::SizeX,BindingField::SizeY] {for source in ["mouse.x","mouse.y"] {
        let mut scale_raw=raw.clone();scale_raw["objects"][0]["base"]["sizeX"]=1.into();scale_raw["objects"][0]["base"]["sizeY"]=1.into();
        let bytes=serde_json::to_vec(&scale_raw).unwrap();let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
        let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original).unwrap());let mut playback=ProjectPlayback::new(scene.clone(),inspect()).unwrap();let mut control=ProjectPlayback::new(scene,inspect()).unwrap();
        playback.prepare(0.,Default::default()).unwrap();control.prepare(0.,Default::default()).unwrap();let baseline=control.prepare(1.,Default::default()).unwrap();
        let draft=Draft::new(&scale_raw).unwrap();let stage=draft_scene_stage::prepare_action(24,&original,&draft,draft_scene_stage::DraftAction::SetBinding{id,field,source},None).unwrap().unwrap();
        let values=if source=="mouse.x" {serde_json::json!({"values":{"mouse.x":2.,"mouse.y":1.}})}else{serde_json::json!({"values":{"mouse.x":1.,"mouse.y":2.}})};
        let edit=HistoryBoundEdit::begin(&stage,&draft,24,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,1.,serde_json::from_value(values).unwrap()).unwrap();
        let pending=candidate.stage_gpu(&draft,&playback,&epoch,12,12,&mut gpu).unwrap();assert!(pending.is_current(&draft,&playback,24,&epoch));
        assert!(pending.candidate().frame().points.iter().zip(&baseline.points).any(|(a,b)|(a.x-b.x).abs()>0.01||(a.y-b.y).abs()>0.01));
        drop(pending);assert_eq!(draft.raw(),&scale_raw);let active=playback.prepare(1.,Default::default()).unwrap();assert!(active.points.iter().zip(&baseline.points).all(|(a,b)|(a.x-b.x).abs()<1e-5&&(a.y-b.y).abs()<1e-5));
    }}
    assert_eq!(unsafe{test_rust_abort_count()},15);
    // Move a shape mask with a speculative mouse binding, not the sprite.
    {
    let mut mask_raw=raw.clone();mask_raw["canvas"]=serde_json::json!({"width":100,"height":100});mask_raw["objects"][0]["mask"]=serde_json::json!({"kind":"shape","shapeId":"cut","feather":0});
    mask_raw["objects"].as_array_mut().unwrap().push(serde_json::json!({"id":"cut","kind":"shape","enabled":true,"parentId":null,"image":null,"width":40,"height":40,"pivot":{"x":0,"y":0},"base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":"x = time","shape":{"draw":false,"items":[{"kind":"rect","x":0,"y":0,"width":40,"height":40}]}}));
    let bytes=serde_json::to_vec(&mask_raw).unwrap();let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();
    let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original).unwrap());let mask=scene.draws[0].mask;let mut playback=ProjectPlayback::new(scene,inspect()).unwrap();let first=playback.prepare(0.,Default::default()).unwrap();playback.commit_masks(first.masks).unwrap();
    let alpha=|rgba:&[u8]|rgba[(10*100+5)*4+3];assert_eq!(alpha(&playback.mask_image(mask).unwrap().rgba),255);
    let draft=Draft::new(&mask_raw).unwrap();let stage=draft_scene_stage::prepare_action(25,&original,&draft,draft_scene_stage::DraftAction::SetBinding{id:"cut",field:BindingField::Y,source:"mouse.y"},None).unwrap().unwrap();
    let inputs=serde_json::from_value(serde_json::json!({"values":{"mouse.y":30.}})).unwrap();let edit=HistoryBoundEdit::begin(&stage,&draft,25,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,1.,inputs).unwrap();
    let pending=candidate.stage_gpu(&draft,&playback,&epoch,13,13,&mut gpu).unwrap();assert!(pending.is_current(&draft,&playback,25,&epoch));assert_eq!(alpha(&pending.candidate().gpu().images()[mask as usize].rgba),0);assert_eq!(alpha(&playback.mask_image(mask).unwrap().rgba),255);
    drop(pending);assert_eq!(alpha(&playback.mask_image(mask).unwrap().rgba),255);assert_eq!(draft.raw(),&mask_raw);assert_eq!(unsafe{test_rust_abort_count()},16);
    }
    // Offline reward fixture: verifies configured Twitch input staging and
    // event invalidation, not authentication or a network connection.
    {
    let mut twitch_raw=raw.clone();twitch_raw["objects"][0]["base"]["x"]=0.into();twitch_raw["modules"]=serde_json::json!([{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"input":"redeem_test","path":"$.payload.event.reward.title","kind":"flag","fallback":1,"holdMs":3000,"rewardMode":"timed-toggle","event":"channel.channel_points_custom_reward_redemption.add","when":{"path":"$.payload.event.reward.title","equals":"Reward"}}]}}}]);
    let bytes=serde_json::to_vec(&twitch_raw).unwrap();let inspect=||native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let original=inspect();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original).unwrap());let mut playback=ProjectPlayback::new_with_twitch(scene,inspect()).unwrap();let baseline=playback.prepare(0.,Default::default()).unwrap();
    let draft=Draft::new(&twitch_raw).unwrap();let stage=draft_scene_stage::prepare_action(26,&original,&draft,draft_scene_stage::DraftAction::SetBinding{id,field:BindingField::X,source:"twitch.redeem_test"},None).unwrap().unwrap();
    let edit=HistoryBoundEdit::begin(&stage,&draft,26,&epoch,&mut playback).unwrap();let stale=edit.prepare(&draft,&epoch,&playback,0.05,Default::default()).unwrap();playback.ingest_twitch_bytes(0,br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#,0.1).unwrap();let count=unsafe{test_rust_stage_count()};assert!(stale.stage_gpu(&draft,&playback,&epoch,14,14,&mut gpu).is_err());assert_eq!(unsafe{test_rust_stage_count()},count);
    let edit=HistoryBoundEdit::begin(&stage,&draft,26,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,1.,Default::default()).unwrap();let pending=candidate.stage_gpu(&draft,&playback,&epoch,14,14,&mut gpu).unwrap();
    assert!(pending.is_current(&draft,&playback,26,&epoch));assert!((pending.candidate().frame().points[0].x-baseline.points[0].x-1.).abs()<1e-5);assert!((pending.candidate().frame().points[0].y-baseline.points[0].y-1.).abs()<1e-5);
    playback.disconnect_twitch();assert!(!pending.is_current(&draft,&playback,26,&epoch));drop(pending);assert_eq!(unsafe{test_rust_abort_count()},17);
    let edit=HistoryBoundEdit::begin(&stage,&draft,26,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,1.,Default::default()).unwrap();let pending=candidate.stage_gpu(&draft,&playback,&epoch,15,15,&mut gpu).unwrap();
    assert!(pending.is_current(&draft,&playback,26,&epoch));assert!((pending.candidate().frame().points[0].x-baseline.points[0].x).abs()<1e-5);assert!((pending.candidate().frame().points[0].y-baseline.points[0].y-1.).abs()<1e-5);drop(pending);assert_eq!(unsafe{test_rust_abort_count()},18);
    playback.ingest_twitch_bytes(0,br#"{"payload":{"event":{"reward":{"title":"Reward"}}}}"#,0.2).unwrap();
    let edit=HistoryBoundEdit::begin(&stage,&draft,26,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,1.,Default::default()).unwrap();let pending=candidate.stage_gpu(&draft,&playback,&epoch,16,16,&mut gpu).unwrap();
    assert!(pending.is_current(&draft,&playback,26,&epoch));assert!((pending.candidate().frame().points[0].x-baseline.points[0].x-1.).abs()<1e-5);drop(pending);assert_eq!(draft.raw(),&twitch_raw);assert_eq!(original.raw(),&twitch_raw);assert_eq!(unsafe{test_rust_abort_count()},19);
    }
    let last=live.prepare(1.,Default::default()).unwrap();assert_eq!(last.points[0].color[3],0.);assert_eq!(last.points[0].x,first.points[0].x);assert_eq!(original.raw(),&raw);
    // Test-only direct token use, not a CPU/GPU publication API. The fake GPU
    // stores borrowed pointers after commit and validates them on every window
    // destruction. Rust keeps each payload until the fake stops using it.
    let active=make(&mut live);let token=gpu.stage(active.payload(),6,6).unwrap();
    assert_eq!(unsafe{host_commit_project_gpu(token)},1);assert_eq!(unsafe{host_commit_project_gpu(token)},0);
    assert_eq!(unsafe{test_rust_commit_count()},1);assert_eq!(unsafe{test_rust_active_valid()},1);
    let next=make(&mut live);let token=gpu.stage(next.payload(),7,7).unwrap();unsafe{test_rust_commit_fail(1)};
    assert_eq!(unsafe{host_commit_project_gpu(token)},0);assert_eq!(unsafe{host_commit_project_gpu(token)},0);unsafe{test_rust_commit_fail(0)};
    assert_eq!(unsafe{test_rust_commit_count()},1);assert_eq!(unsafe{test_rust_active_valid()},1);assert_eq!(unsafe{test_rust_abort_count()},20);
    let token=gpu.stage(next.payload(),7,7).unwrap();assert_eq!(unsafe{host_commit_project_gpu(token)},1);assert_eq!(unsafe{test_rust_active_valid()},1);
    drop(active);assert_eq!(unsafe{test_rust_active_valid()},1);
    // Coordinated API through the actual SDL slot and fake four-window GPU:
    // stale and failed candidates keep both old pointers and history intact.
    let mut source=Draft::new(&raw).unwrap();
    let staged=draft_scene_stage::prepare_action(31,&original,&source,draft_scene_stage::DraftAction::Set{id,field:Field::X,value:x+5.},None).unwrap().unwrap();
    let edit=HistoryBoundEdit::begin(&staged,&source,31,&epoch,&mut live).unwrap();let candidate=edit.prepare(&source,&epoch,&live,2.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&source,&live,&epoch,8,8,&mut gpu).unwrap();epoch.invalidate();
    assert!(unsafe{pending.publish(&mut source,&mut live,31,&epoch)}.is_err());assert_eq!(source.raw(),&raw);assert_eq!(unsafe{test_rust_commit_count()},2);assert_eq!(unsafe{test_rust_active_valid()},1);
    let edit=HistoryBoundEdit::begin(&staged,&source,31,&epoch,&mut live).unwrap();let candidate=edit.prepare(&source,&epoch,&live,2.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&source,&live,&epoch,8,8,&mut gpu).unwrap();unsafe{test_rust_commit_fail(1)};
    assert!(unsafe{pending.publish(&mut source,&mut live,31,&epoch)}.is_err());unsafe{test_rust_commit_fail(0)};
    assert_eq!(source.raw(),&raw);assert_eq!(unsafe{test_rust_commit_count()},2);assert_eq!(unsafe{test_rust_active_valid()},1);
    let edit=HistoryBoundEdit::begin(&staged,&source,31,&epoch,&mut live).unwrap();let candidate=edit.prepare(&source,&epoch,&live,2.,Default::default()).unwrap();
    let pending=candidate.stage_gpu(&source,&live,&epoch,8,8,&mut gpu).unwrap();
    // SAFETY: single event thread, no callbacks or event dispatch during
    // publish; both GPU generations remain owned until the host releases them.
    let published=unsafe{pending.publish(&mut source,&mut live,31,&epoch)}.unwrap();
    assert_eq!(unsafe{test_rust_commit_count()},3);assert_eq!(unsafe{test_rust_active_valid()},1);assert_eq!(source.raw()["objects"][0]["base"]["x"],x+5.);
    assert!((published.frame.points[0].x-first.points[0].x-5.).abs()<1e-5);
    drop(next);assert_eq!(unsafe{test_rust_active_valid()},1);assert!(unsafe{test_rust_active_count()}>0);
    unsafe{host_forget_project_gpu()};assert_eq!(unsafe{test_rust_forgotten()},4);assert_eq!(unsafe{test_rust_active_count()},0);
    drop(published); // all four surfaces have explicitly released its pointers
    // Selection-aware coalesced history through the real SDL host slot and
    // fake GPU. No project file, physical GPU, input devices or UI are used.
    {
        use native_window_rig_demo::{draft_gpu_transaction::PublishedGpu,draft_selection_history::SelectionHistory,draft_scene_stage::{DraftAction,HistoryOperation,StagedDraft}};
        fn publish(stage:&StagedDraft,draft:&mut Draft,history:&mut SelectionHistory,live:&mut ProjectPlayback,epoch:&HostEpoch,gpu:&mut gpu_host_stager::SdlGpuStager,revision:u64)->Result<PublishedGpu,String>{
            let plan=history.prepare(draft,stage,revision,live.selected_id(),epoch)?;let(next,target)=plan.checked(history,draft,stage,revision,live.selected_id(),epoch)?;
            let edit=HistoryBoundEdit::begin(stage,draft,revision,epoch,live)?.with_selection(target.as_deref());let candidate=edit.prepare(draft,epoch,live,revision as f64,Default::default())?;
            let pending=candidate.stage_gpu(draft,live,epoch,revision+100,revision+100,gpu)?;
            // Single event thread, no callbacks or input dispatch; the caller
            // keeps every returned owner alive until host_forget_project_gpu.
            let published=unsafe{pending.publish(draft,live,revision,epoch)}?;*history=next;Ok(published)
        }
        let mut fixture=raw.clone();let mut a=fixture["objects"][0].clone();a["id"]="a".into();a["base"]["x"]=0.into();a["base"]["y"]=0.into();let mut b=a.clone();b["id"]="b".into();fixture["objects"]=serde_json::json!([a,b]);
        let bytes=serde_json::to_vec(&fixture).unwrap();let original=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original).unwrap());
        let ai=scene.draw_ids.iter().position(|v|v=="a").unwrap();let bi=scene.draw_ids.iter().position(|v|v=="b").unwrap();let mut live=ProjectPlayback::new(scene,original.clone()).unwrap();assert!(live.preview_visibility().select_index(ai));live.prepare(0.,Default::default()).unwrap();
        let mut draft=Draft::new(&fixture).unwrap();let mut history=SelectionHistory::begin(&draft).unwrap();let mut epoch=HostEpoch::new();let mut gpu=gpu_host_stager::SdlGpuStager;let mut owners=Vec::new();
        let first=draft_scene_stage::prepare_action(41,live.inspection(),&draft,DraftAction::SetTextAt{id:"a",field:BindingField::X,text:"3",now_ms:100},None).unwrap().unwrap();assert_eq!(first.operation(),HistoryOperation::Edit);
        owners.push(publish(&first,&mut draft,&mut history,&mut live,&epoch,&mut gpu,41).unwrap());assert_eq!(history.depths(),(1,0));assert_eq!(unsafe{test_rust_window_count()},4);assert_eq!(unsafe{test_rust_active_valid()},1);
        epoch.invalidate();assert!(live.preview_visibility().select_index(bi));let second=draft_scene_stage::prepare_action(42,live.inspection(),&draft,DraftAction::SetTextAt{id:"b",field:BindingField::Y,text:"4",now_ms:799},None).unwrap().unwrap();assert_eq!(second.operation(),HistoryOperation::CoalescedEdit);
        owners.push(publish(&second,&mut draft,&mut history,&mut live,&epoch,&mut gpu,42).unwrap());assert_eq!(history.depths(),(1,0));assert_eq!(live.selected_id(),Some("b"));assert_eq!(unsafe{test_rust_active_valid()},1);
        let undo=draft_scene_stage::prepare_action(43,live.inspection(),&draft,DraftAction::Undo,None).unwrap().unwrap();unsafe{test_rust_commit_fail(1)};
        assert!(publish(&undo,&mut draft,&mut history,&mut live,&epoch,&mut gpu,43).is_err());unsafe{test_rust_commit_fail(0)};assert_eq!(history.depths(),(1,0));assert_eq!(live.selected_id(),Some("b"));assert_eq!(unsafe{test_rust_active_valid()},1);
        owners.push(publish(&undo,&mut draft,&mut history,&mut live,&epoch,&mut gpu,43).unwrap());assert_eq!(history.depths(),(0,1));assert_eq!(draft.raw(),&fixture);assert_eq!(live.selected_id(),Some("a"));assert_eq!(owners.last().unwrap().frame.selection.as_ref().map(|s|s.0.as_str()),Some("a"));
        let redo=draft_scene_stage::prepare_action(44,live.inspection(),&draft,DraftAction::Redo,None).unwrap().unwrap();owners.push(publish(&redo,&mut draft,&mut history,&mut live,&epoch,&mut gpu,44).unwrap());assert_eq!(history.depths(),(1,0));assert_eq!(live.selected_id(),Some("b"));assert_eq!(owners.last().unwrap().frame.selection.as_ref().map(|s|s.0.as_str()),Some("b"));assert_eq!(unsafe{test_rust_active_valid()},1);
        unsafe{host_forget_project_gpu()};assert_eq!(unsafe{test_rust_active_count()},0);drop(owners);
    }
    // Synthetic snapshots through the actual SDL slot and four fake GPU
    // surfaces. This does not open devices, sockets, or a real GPU.
    {
        use native_window_rig_demo::mouse_input::{MouseSample,Rect,Screen};
        let mut fixture=raw.clone();fixture["objects"][0]["base"]["y"]=0.into();
        fixture["objects"][0]["script"]="x = cursor.x * 10 + cursor.wheel + mic.talking * 10 + vts.head_x".into();
        fixture["modules"]=serde_json::json!([
            {"type":"mouse","name":"cursor","enabled":true,"config":{"space":"monitor","monitor":"0","offsetX":0,"offsetY":0,"buttons":[]}},
            {"type":"loudness","name":"mic","enabled":true,"source":"live","config":{"deviceId":"default"}},
            {"type":"vtuberstudio","name":"vts","enabled":true,"config":{"source":{"transport":"vtuberstudio","trackerStaleMs":3000,"mapping":[{"input":"head_x","path":"$.head.rx","min":-90,"max":90}]}}}
        ]);
        let bytes=serde_json::to_vec(&fixture).unwrap();let original=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
        let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&original).unwrap());let mut playback=ProjectPlayback::new(scene,original.clone()).unwrap();
        let baseline=playback.prepare(0.,Default::default()).unwrap();let mut draft=Draft::new(&fixture).unwrap();let id=fixture["objects"][0]["id"].as_str().unwrap();
        let stage=draft_scene_stage::prepare_action(61,&original,&draft,draft_scene_stage::DraftAction::SetText{id,field:BindingField::Y,text:"5"},None).unwrap().unwrap();
        let rect=Rect{x:0.,y:0.,width:100.,height:100.};let monitors=[(0,true,rect)];let screen=Screen{window:rect,scene:None,monitors:&monitors};
        playback.sample_mouse(&MouseSample{x:100.,y:50.,wheel:1.,..Default::default()},&screen);
        playback.sample_microphone(&[0.1;1024],0.04,48000.).unwrap();playback.ingest_vtube(0,br#"{"Rotation":{"x":20}}"#,0.04).unwrap();
        let edit=HistoryBoundEdit::begin(&stage,&draft,61,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,0.04,Default::default()).unwrap();
        let pending=candidate.stage_gpu(&draft,&playback,&epoch,201,201,&mut gpu).unwrap();assert!((pending.candidate().frame().points[0].x-baseline.points[0].x-41.).abs()<1e-5);
        playback.ingest_vtube(0,br#"{"Rotation":{"x":30}}"#,0.04).unwrap();assert!(!pending.is_current(&draft,&playback,61,&epoch));
        assert!(unsafe{pending.publish(&mut draft,&mut playback,61,&epoch)}.is_err());assert_eq!(draft.raw(),&fixture);assert_eq!(unsafe{test_rust_active_count()},0);
        let edit=HistoryBoundEdit::begin(&stage,&draft,61,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,0.04,Default::default()).unwrap();
        let pending=candidate.stage_gpu(&draft,&playback,&epoch,202,202,&mut gpu).unwrap();
        // SAFETY: the host retains the published buffers until forgotten and
        // this test dispatches no events during the synchronous publication.
        let published=unsafe{pending.publish(&mut draft,&mut playback,61,&epoch)}.unwrap();
        assert!((published.frame.points[0].x-baseline.points[0].x-51.).abs()<1e-5);assert!((published.frame.points[0].y-baseline.points[0].y-5.).abs()<1e-5);
        assert_eq!(unsafe{test_rust_window_count()},4);assert_eq!(unsafe{test_rust_active_valid()},1);assert_eq!(draft.raw()["objects"][0]["base"]["y"],5.);
        unsafe{host_forget_project_gpu()};assert_eq!(unsafe{test_rust_active_count()},0);drop(published);assert_eq!(original.raw(),&fixture);
    }
    // Simulated callback on a fake device after staging and before commit.
    // Unlike an actual GPU callback this injection is deliberately ordered;
    // it proves neither asynchronous timing nor rollback after publication.
    {
        let mut playback=ProjectPlayback::new(Rc::new(native_window_rig_demo::static_project::from_inspection(&original).unwrap()),original.clone()).unwrap();
        playback.prepare(0.,Default::default()).unwrap();let mut draft=Draft::new(&raw).unwrap();
        let stage=draft_scene_stage::prepare_action(70,&original,&draft,draft_scene_stage::DraftAction::Set{id,field:Field::X,value:x+5.},None).unwrap().unwrap();
        let edit=HistoryBoundEdit::begin(&stage,&draft,70,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,1.,Default::default()).unwrap();
        let pending=candidate.stage_gpu(&draft,&playback,&epoch,300,300,&mut gpu).unwrap();let commits_before=unsafe{test_rust_commit_count()};let aborts_before=unsafe{test_rust_abort_count()};
        assert_eq!(unsafe{test_rust_inject_gpu_fault()},2);
        assert!(unsafe{pending.publish(&mut draft,&mut playback,70,&epoch)}.is_err());assert_eq!(draft.raw(),&raw);assert_eq!(playback.inspection().raw(),&raw);
        assert_eq!(unsafe{test_rust_commit_count()},commits_before);assert_eq!(unsafe{test_rust_abort_count()},aborts_before+1);assert_eq!(unsafe{test_rust_active_count()},0);
        let edit=HistoryBoundEdit::begin(&stage,&draft,70,&epoch,&mut playback).unwrap();let candidate=edit.prepare(&draft,&epoch,&playback,1.,Default::default()).unwrap();
        assert!(candidate.stage_gpu(&draft,&playback,&epoch,301,301,&mut gpu).is_err());assert_eq!(draft.raw(),&raw);
        unsafe{host_forget_project_gpu()};assert_eq!(unsafe{test_rust_active_count()},0);
    }
    // Even an early-return close clears all window-side project references.
    let forgot_before=unsafe{test_rust_forgotten()};
    host.close();assert_eq!(unsafe{test_rust_surface_count()},0);
    assert_eq!(unsafe{test_rust_forgotten()},forgot_before+4);

}
