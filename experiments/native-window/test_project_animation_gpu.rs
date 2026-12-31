//! Manual physical-GPU diagnostic using the actual application transaction
//! methods. Uses a synthetic scene and live OS mouse; no project files are opened.
use super::*;
use native_window_rig_demo::{project_playback::ProjectPlayback,project_properties::BindingField,static_project::StaticProject};
use std::rc::Rc;
// Field order guarantees windows/surfaces close before the owned GPU payload on
// every error/unwind path. The initial scene also remains alive until closure.
struct Session {_host:Host,animation:Option<ProjectAnimation>,slot:Option<(u64,Rc<StaticProject>)>}
impl Drop for Session {
    fn drop(&mut self){
        // Release the mouse thread before SDL teardown, including panic paths.
        // Surface pointers must be forgotten while their payload is still alive.
        if let Some(animation)=self.animation.as_mut(){animation.mouse.take();}
        unsafe{host_forget_project_gpu()};
    }
}
fn draw(ids:&[u32]){
    let ui:[f32;24]=[-1.,-1.,0.,0.,0.1,0.2,0.3,1., 1.,-1.,0.,0.,0.1,0.2,0.3,1., 0.,1.,0.,0.,0.1,0.2,0.3,1.];
    for &id in ids {
        assert_ne!(unsafe{host_select(id)},0);
        unsafe{host_gpu_scene_clip(3,0,0,0,800,600)};
        let mut ok=false;for _ in 0..8 {match unsafe{host_gpu_draw(ui.as_ptr(),3)} {1=>{ok=true;break},0=>std::thread::sleep(std::time::Duration::from_millis(20)),_=>panic!("GPU draw failed")}}
        assert!(ok,"GPU draw timed out");
    }
}
#[test]
fn actual_application_edit_undo_redo_on_four_real_gpu_windows(){
    if std::env::var_os("NATIVE_UI_FONT").is_none(){let win=std::env::var_os("WINDIR").expect("WINDIR");std::env::set_var("NATIVE_UI_FONT",std::path::PathBuf::from(win).join("Fonts").join("arial.ttf"));}
    if std::env::var_os("NATIVE_WGPU_BACKEND").is_none(){std::env::set_var("NATIVE_WGPU_BACKEND","dx12");}
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut child=raw["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["id"]="child".into();child["parentId"]="group".into();child["base"]["x"]=0.into();child["script"]="x = -0.5".into();
    let mut group=child.clone();group["id"]="group".into();group["parentId"]=serde_json::Value::Null;group["kind"]="group".into();group["script"]="y = time".into();
    raw["objects"]=serde_json::json!([group,child]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());
    let mut session=Session{_host:Host,animation:None,slot:Some((11,scene.clone()))};
    let first=unsafe{host_open()};assert_ne!(first,0);let mut ids=vec![first];
    for _ in 0..3 {let id=unsafe{host_open_child()};assert_ne!(id,0);ids.push(id);}
    let backend=unsafe{host_gpu_backend()};assert!(!backend.is_null());eprintln!("GPU backend: {}",unsafe{std::ffi::CStr::from_ptr(backend)}.to_string_lossy());
    for &id in &ids {assert_ne!(unsafe{host_select(id)},0);prepare_project_gpu(11,&scene).unwrap();}
    let mut playback=ProjectPlayback::new(scene,inspection).unwrap();assert!(playback.preview_visibility().select_index(0));
    let id=playback.selected_id().unwrap().to_owned();let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|revision|revision.set(11));
    session.animation=Some(ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:Some(GlobalMouse::open().expect("global mouse hook")),twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:11,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None});
    let owner=WindowView::new(first,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let animation=session.animation.as_mut().unwrap();let mut edit=animation.begin_inspector(BindingField::X).unwrap();edit.edit.text_mut().select_all();edit.edit.text_mut().commit("5");
    let stage=animation.stage_inspector_enter(&mut edit).unwrap().unwrap();animation.publish_staged(&stage,&owner,&mut session.slot).unwrap();
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["x"],5.);assert_eq!(animation.playback.selected_id(),Some(id.as_str()));draw(&ids);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut session.slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["x"],0.);draw(&ids);
    let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut session.slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["x"],5.);draw(&ids);
    assert_eq!(animation.playback.selected_id(),Some(id.as_str()));assert_eq!(raw["objects"][1]["base"]["x"],0);
    // Child's authored x is a literal. This exercises the OS hook and a real
    // sampled coordinate, without requiring a specific pointer position.
    let before=animation.frame.points[0].x;let mut edit=animation.begin_inspector(BindingField::X).unwrap();
    edit.edit.text_mut().select_all();edit.edit.text_mut().commit("cursor.x");
    let binding=animation.stage_inspector_enter(&mut edit).unwrap().unwrap();animation.publish_staged(&binding,&owner,&mut session.slot).unwrap();
    let delta=animation.frame.points[0].x-before;assert!((-6.01..=-3.99).contains(&delta),"mouse binding delta out of range: {delta}");
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["baseBindings"]["x"],"cursor.x");draw(&ids);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut session.slot).unwrap();
    assert!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1].get("baseBindings").is_none());draw(&ids);
    let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut session.slot).unwrap();
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["baseBindings"]["x"],"cursor.x");draw(&ids);
    assert_eq!(animation.playback.selected_id(),Some(id.as_str()));assert_eq!(raw["objects"][1]["script"],"x = -0.5");
    unsafe{host_forget_project_gpu()};draw(&ids);
    eprintln!("Application child literal mouse binding and undo/redo on four GPU windows: OK");
    eprintln!("Application edit and undo/redo on four GPU windows: OK");
}

#[test]
fn loaded_child_binding_removal_undo_redo_on_four_real_gpu_windows(){
    if std::env::var_os("NATIVE_UI_FONT").is_none(){let win=std::env::var_os("WINDIR").expect("WINDIR");std::env::set_var("NATIVE_UI_FONT",std::path::PathBuf::from(win).join("Fonts").join("arial.ttf"));}
    if std::env::var_os("NATIVE_WGPU_BACKEND").is_none(){std::env::set_var("NATIVE_WGPU_BACKEND","dx12");}
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut child=raw["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["id"]="child".into();child["parentId"]="group".into();child["base"]["x"]=0.into();child["script"]="x = -0.5".into();child["baseBindings"]=serde_json::json!({"x":"cursor.x"});
    let mut group=child.clone();group["id"]="group".into();group["parentId"]=serde_json::Value::Null;group["kind"]="group".into();group["script"]="y = time".into();group.as_object_mut().unwrap().remove("baseBindings");
    raw["objects"]=serde_json::json!([group,child]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());
    let mut session=Session{_host:Host,animation:None,slot:Some((12,scene.clone()))};
    let first=unsafe{host_open()};assert_ne!(first,0);let mut ids=vec![first];for _ in 0..3 {let id=unsafe{host_open_child()};assert_ne!(id,0);ids.push(id);}
    let backend=unsafe{host_gpu_backend()};assert!(!backend.is_null());eprintln!("GPU backend: {}",unsafe{std::ffi::CStr::from_ptr(backend)}.to_string_lossy());
    for &id in &ids {assert_ne!(unsafe{host_select(id)},0);prepare_project_gpu(12,&scene).unwrap();}
    let mut playback=ProjectPlayback::new(scene,inspection).unwrap();assert!(playback.preview_visibility().select_index(0));assert_eq!(playback.selected_id(),Some("child"));let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|revision|revision.set(12));
    session.animation=Some(ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:Some(GlobalMouse::open().expect("global mouse hook")),twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:12,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None});
    let owner=WindowView::new(first,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));let animation=session.animation.as_mut().unwrap();
    let initial_y=raw["objects"][1]["base"]["y"].as_f64().unwrap();let changed_y=initial_y+2.;
    let mut edit=animation.begin_inspector(BindingField::Y).unwrap();edit.edit.text_mut().select_all();edit.edit.text_mut().commit(&changed_y.to_string());
    let stage=animation.stage_inspector_enter(&mut edit).unwrap().unwrap();animation.publish_staged(&stage,&owner,&mut session.slot).unwrap();
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["y"].as_f64(),Some(changed_y));draw(&ids);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut session.slot).unwrap();
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["y"].as_f64(),Some(initial_y));draw(&ids);
    let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut session.slot).unwrap();
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["y"].as_f64(),Some(changed_y));draw(&ids);
    eprintln!("Loaded child binding survives unrelated base edit and undo/redo on four GPU windows: OK");
    let bound_x=animation.frame.points[0].x;
    let mut edit=animation.begin_inspector(BindingField::X).unwrap();edit.edit.text_mut().select_all();edit.edit.text_mut().commit("3");
    let stage=animation.stage_inspector_enter(&mut edit).unwrap().unwrap();animation.publish_staged(&stage,&owner,&mut session.slot).unwrap();
    let numeric_x=animation.frame.points[0].x;assert!((1.99..=4.01).contains(&(numeric_x-bound_x)),"bound-to-numeric geometry mismatch");
    let d=animation.editor_draft.as_ref().unwrap().raw();assert!(d["objects"][1].get("baseBindings").is_none());assert_eq!(d["objects"][1]["base"]["x"].as_f64(),Some(3.));draw(&ids);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut session.slot).unwrap();
    assert!((-4.01..=-1.99).contains(&(animation.frame.points[0].x-numeric_x)),"undo geometry mismatch");
    let d=animation.editor_draft.as_ref().unwrap().raw();assert_eq!(d["objects"][1]["baseBindings"]["x"],"cursor.x");assert_eq!(d["objects"][1]["base"]["x"].as_f64(),Some(0.));draw(&ids);
    let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut session.slot).unwrap();
    assert!((animation.frame.points[0].x-numeric_x).abs()<1e-4,"redo geometry mismatch");
    let d=animation.editor_draft.as_ref().unwrap().raw();assert!(d["objects"][1].get("baseBindings").is_none());assert_eq!(d["objects"][1]["base"]["x"].as_f64(),Some(3.));assert_eq!(animation.playback.selected_id(),Some("child"));draw(&ids);
    eprintln!("Loaded child binding replaced by new numeric base and undo/redo on four GPU windows: OK");
    assert_eq!(raw["objects"][1]["baseBindings"]["x"],"cursor.x");assert_eq!(raw["objects"][1]["script"],"x = -0.5");
    unsafe{host_forget_project_gpu()};draw(&ids);
    eprintln!("Loaded child mouse binding removal and undo/redo on four GPU windows: OK");
}
