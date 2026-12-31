//! Real ProjectAnimation staging/publication with SDL dummy windows and fake
//! GPU. No user project, hardware GPU, device input, or UI event dispatch.
use super::*;
use native_window_rig_demo::{project_properties::BindingField,project_playback::ProjectPlayback};
use std::rc::Rc;
unsafe extern "C" {
    fn test_rust_host_start()->i32;fn test_rust_expect_window_order(ids:*mut u32)->i32;
    fn test_rust_reset_project_writes();fn test_rust_project_writes()->i32;
    fn test_rust_host_add()->u32;fn test_rust_expect_extra_window(id:u32)->i32;
    fn test_rust_selected_id()->u32;
    fn test_rust_commit_fail(fail:i32);
    fn test_rust_commit_count()->i32;
    fn test_rust_active_count()->i32;
    fn test_rust_active_valid()->i32;
    fn test_rust_push_inspector_navigation(key:i32,shift:i32)->i32;
    fn test_rust_push_inspector_history(redo:i32,shift:i32)->i32;
    fn test_rust_push_inspector_clipboard(paste:i32)->i32;
    fn test_rust_panel_spans()->i32;
    fn test_rust_text_uploads()->i32;fn test_rust_text_lines()->i32;
    fn test_copy_dialog(path:*const i8);fn test_copy_native_choice(choice:i32);fn test_copy_last_failed()->i32;fn test_copy_notice_count()->i32;
    fn test_discard_choice(choice:i32);fn test_discard_count()->i32;
    fn test_rust_queue_duplicate_close()->i32;fn test_rust_close_queue_filtered()->i32;
    fn test_rust_push_focus_event(which:i32)->i32;
    fn test_rust_push_manual_key(which:i32,shift:i32,ctrl:i32,repeat:i32)->i32;
    fn test_rust_push_manual_panel()->i32;
}

#[test]
fn copy_failures_report_source_changes_and_unfinished_output(){
    use native_window_rig_demo::{draft_copy_session::CopyError,draft_copy_create::{Failure,Reason},draft_sidecar_snapshot::SnapshotError,draft_asset_inventory::BundleError};
    let error=CopyError::Write(Failure{reason:Reason::Snapshot(SnapshotError::Bundle(BundleError::MissingReferences)),created_directory:true});
    let text=copy_error_text(error);assert!(text.contains("Не найдены некоторые ресурсы"));assert!(text.contains("не удалена автоматически"));
    let error=CopyError::Write(Failure{reason:Reason::SourceChanged,created_directory:true});assert!(copy_error_text(error).contains("изменились во время записи"));
    let error=CopyError::Write(Failure{reason:Reason::Verification,created_directory:true});assert!(copy_error_text(error).contains("не прошли повторную проверку"));
    let error=CopyError::Write(Failure{reason:Reason::Destination(std::io::ErrorKind::AlreadyExists),created_directory:false});assert!(copy_error_text(error).contains("папка уже существует"));
    assert!(copy_error_text(CopyError::Snapshot(SnapshotError::TooLarge)).contains("не обрезаются"));
    assert!(copy_error_text(CopyError::Snapshot(SnapshotError::LinkRejected)).contains("не следует"));
    assert!(copy_error_text(CopyError::Snapshot(SnapshotError::UnexpectedEntry)).contains("не будет молча отброшен"));
    assert!(copy_error_text(CopyError::Snapshot(SnapshotError::Bundle(BundleError::WrongSize))).contains("одной версии"));
}
#[test]
fn inspector_diagnostics_distinguish_common_errors_without_echoing_input(){
    use inspector_coordinator::error_label;
    assert!(error_label("stale project picker").contains("изменился"));
    assert!(error_label("mouse binding source is not active or is unavailable").contains("Источник"));
    assert!(error_label("inspector composition pending").contains("IME"));
    assert!(error_label("clipboard unavailable or exceeds 512 bytes").contains("буфер"));
    assert!(error_label("GPU surface lost").contains("изображения"));
    assert!(error_label("other window editing").contains("другом окне"));
    assert!(error_label("some secret user text").contains("F8"));
}

#[test]
fn application_editor_publication_handles_success_and_gpu_commit_failure(){
    assert_eq!(unsafe{test_rust_host_start()},1);
    let _host=Host;assert_eq!(unsafe{test_rust_panel_spans()},1);
    // Exercise the real layout -> paint -> Rust FFI -> SDL raster path with
    // fake GPU uploads; this does not imply live window event routing.
    let window_rect=rect(0.,0.,400.,300.);
    let layout=native_ui_core::inspector_interaction::InspectorLayout::new(rect(0.,0.,300.,140.),window_rect,5.,12.,Some((native_ui_core::inspector_grid::BaseField::X,2,0))).unwrap();
    let frame=native_ui_core::inspector_paint::frame(window_rect,&layout,["1";9],Some(native_ui_core::inspector_grid::BaseField::X),&["cursor.x","cursor.y"],Some(0),0,"").unwrap();
    assert!(!frame.base.is_empty()&&!frame.overlay.is_empty());
    inspector_host_text::upload(&frame.base_text,window_rect,false).unwrap();
    inspector_host_text::upload(&frame.popup_text,window_rect,true).unwrap();
    inspector_host_text::upload(&frame.popup_text,window_rect,true).unwrap();
    assert_ne!(unsafe{test_rust_host_add()},0);assert_ne!(unsafe{test_rust_host_add()},0);
    let window=unsafe{test_rust_selected_id()};assert_ne!(window,0);
    let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");
    object["base"]["x"]=0.into();object["script"]="y = time".into();
    let mut child=object.clone();child["id"]="test_child".into();child["parentId"]=object["id"].clone();child["base"]["x"]=10.into();child["script"]="".into();
    let mut grandchild=child.clone();grandchild["id"]="test_grandchild".into();grandchild["parentId"]="test_child".into();grandchild["base"]["x"]=20.into();
    object["kind"]="group".into();raw["objects"]=serde_json::json!([object,child,grandchild]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();
    let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();
    let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());
    let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();
    let group_id=raw["objects"][0]["id"].as_str().unwrap();
    playback.preview_visibility().restore_selection(&scene,Some(group_id)).unwrap();
    let id=playback.selected_id().unwrap().to_owned();assert_eq!(id,group_id);
    let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|revision|revision.set(11));
    let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:11,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};
    let copy_root=std::env::temp_dir().join(format!("yappy-host-copy-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir(&copy_root).unwrap();let original_file=copy_root.join("original.yappy.json");std::fs::write(&original_file,&bytes).unwrap();animation.project_path=original_file.clone();
    let mut slot=Some((11,scene));
    let preview=inspector_readonly_plan(&animation,rect(8.,82.,300.,500.),rect(8.,82.,300.,240.),rect(0.,0.,800.,600.)).unwrap();
    assert!(!preview.0.is_empty());assert!(preview.1.iter().any(|s|s.text=="База — только просмотр"));
    assert!(preview.1.iter().any(|s|s.text=="0"));inspector_host_text::upload(&preview.1,preview.2,true).unwrap();
    assert!(inspector_readonly_plan(&animation,rect(8.,82.,300.,250.),rect(8.,82.,300.,240.),rect(0.,0.,800.,600.)).is_none());
    assert_eq!(animation.playback.inspection().raw(),&raw);assert_eq!(unsafe{test_rust_commit_count()},0);
    let full=rect(8.,82.,300.,500.);let list=rect(8.,82.,300.,240.);let win=rect(0.,0.,800.,600.);let viewport=rect(8.,348.,300.,234.);
    let mut ui=inspector_coordinator::InspectorCoordinator::new(window).unwrap();
    let click=|kind|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.x=18;e.y=370;e};
    ui.event(&click(3),&mut animation,&owner,&mut slot,viewport,win).unwrap();ui.event(&click(5),&mut animation,&owner,&mut slot,viewport,win).unwrap();
    let surface=inspector_surface_plan::plan(&ui,&animation,full,list,win,"Объекты\n[+] group\n").unwrap();
    assert!(!surface.base.is_empty()&&!surface.overlay.is_empty()&&surface.caret.is_some());
    assert!(surface.panel_spans.iter().any(|s|s.text.contains("несохранённый")));assert!(surface.popup_region.is_some());
    inspector_host_text::upload(&surface.panel_spans,surface.panel_region,false).unwrap();
    inspector_host_text::upload(&surface.popup_spans,surface.popup_region.unwrap(),true).unwrap();
    let mut esc=Event::default();esc.window_id=window;esc.kind=26;
    assert_eq!(ui.event(&esc,&mut animation,&owner,&mut slot,viewport,win).unwrap(),inspector_coordinator::Outcome::Closed{published:false});
    assert_eq!(animation.playback.inspection().raw(),&raw);assert_eq!(unsafe{test_rust_commit_count()},0);
    // Exercise the event adapter without routing it into the temporary UI.
    // Composition keeps Enter pending; committed text only stages, never writes.
    let event=|kind:i32,text:&str|{let mut e=Event::default();e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    let mut keyboard=animation.begin_inspector(BindingField::X).unwrap();
    let frame=inspector_view_frame(&animation,rect(0.,0.,300.,180.),rect(0.,0.,800.,600.),0.,0,Some((native_ui_core::inspector_grid::BaseField::X,&keyboard)),true,0,"").unwrap();
    assert!(frame.layout.popup.is_some()&&!frame.paint.base.is_empty()&&!frame.paint.overlay.is_empty());
    assert!(frame.paint.base_text.iter().any(|s|s.text=="0"));assert!(frame.paint.popup_text.iter().any(|s|s.text=="cursor.x"));assert!(frame.omitted_modules.is_empty());
    assert!(inspector_view_frame(&animation,rect(0.,0.,300.,180.),rect(0.,0.,800.,600.),0.,0,Some((native_ui_core::inspector_grid::BaseField::Y,&keyboard)),true,0,"").is_err());
    assert!(matches!(animation.inspector_key(&mut keyboard,&event(29,"")),Ok(InspectorKeyResult::Updated)));
    assert!(matches!(animation.inspector_key(&mut keyboard,&event(11,"2")),Ok(InspectorKeyResult::Updated)));
    assert!(animation.inspector_key(&mut keyboard,&event(25,"")).is_err());
    assert!(matches!(animation.inspector_key(&mut keyboard,&event(10,"2")),Ok(InspectorKeyResult::Updated)));
    let proposed=animation.inspector_key(&mut keyboard,&event(25,"")).unwrap();assert!(matches!(proposed,InspectorKeyResult::Confirmed(Some(_))));
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);drop(proposed);
    let mut keyboard=animation.begin_inspector(BindingField::X).unwrap();
    // Feed the actual SDL-translated Down key through the adapter, instead of
    // treating an assumed numeric event as proof of platform behavior.
    assert_eq!(unsafe{test_rust_push_inspector_navigation(4,0)},1);
    let mut down=None;for _ in 0..100 {let mut e=Event::default();if unsafe{host_event(&mut e,100)}!=0 && e.kind==31 {down=Some(e);break;}}
    assert!(matches!(animation.inspector_key(&mut keyboard,&down.expect("SDL Down event")),Ok(InspectorKeyResult::Updated)));
    assert!(matches!(animation.inspector_key(&mut keyboard,&event(26,"")),Ok(InspectorKeyResult::Cancel)));
    // Search owns a separate IME buffer; Enter with no matches is a no-op,
    // and selecting a real source goes through the guarded publication gate.
    let mut search_session=animation.begin_inspector(BindingField::X).unwrap();
    let mut search=native_window_rig_demo::text::TextField::new("");search.focus();
    assert!(matches!(animation.inspector_search_key(&mut search_session,&mut search,&event(11,"x")),Ok(InspectorSearchResult::Updated)));
    assert!(animation.inspector_search_key(&mut search_session,&mut search,&event(25,"")).is_err());
    animation.inspector_search_key(&mut search_session,&mut search,&event(11,"")).unwrap();
    animation.inspector_search_key(&mut search_session,&mut search,&event(10,"no-such-source")).unwrap();
    assert!(matches!(animation.inspector_search_key(&mut search_session,&mut search,&event(25,"")),Ok(InspectorSearchResult::Updated)));
    assert_eq!(search_session.edit.text().text(),"0");
    animation.inspector_search_key(&mut search_session,&mut search,&event(29,"")).unwrap();
    animation.inspector_search_key(&mut search_session,&mut search,&event(10,"cursor.x")).unwrap();
    let proposed=animation.inspector_search_key(&mut search_session,&mut search,&event(25,"")).unwrap();
    let InspectorSearchResult::Confirmed(Some(stage))=proposed else{panic!("search did not stage the source")};
    assert!(animation.publish_staged(&stage,&owner,&mut slot).is_err());assert_eq!(unsafe{test_rust_commit_count()},0);assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);
    let mut stale=animation.begin_inspector(BindingField::X).unwrap();animation.reset_preview();
    animation.playback.preview_visibility().restore_selection(slot.as_ref().unwrap().1.as_ref(),Some(&id)).unwrap();
    assert_eq!(animation.playback.selected_id(),Some(id.as_str()));
    assert!(animation.inspector_key(&mut stale,&event(10,"7")).is_err());assert_eq!(stale.edit.text().text(),"0");
    let mut edit=animation.begin_inspector(BindingField::X).unwrap();
    edit.edit.text_mut().select_all();edit.edit.text_mut().commit("5");
    let stage=animation.stage_inspector_enter(&mut edit).unwrap().unwrap();
    animation.publish_staged(&stage,&owner,&mut slot).unwrap();
    assert_eq!(animation.project_revision,12);assert_eq!(animation.playback.selected_id(),Some(id.as_str()));
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],5.);
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["x"],15.);
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][2]["base"]["x"],25.);
    assert_eq!(animation.playback.inspection().raw(),animation.editor_draft.as_ref().unwrap().raw());
    // Actual inspector-published draft -> guarded copy, using the original
    // inspection captured before the first edit. This uses fake GPU and temp
    // files, not a real window or the user's project.
    let copy_plan=animation.prepare_copy().unwrap();let copy=copy_plan.create(animation.playback.inspection(),animation.editor_draft.as_ref().unwrap(),animation.project_revision,&copy_root.join("copy")).unwrap();
    let copied:serde_json::Value=serde_json::from_slice(&std::fs::read(copy.path()).unwrap()).unwrap();assert_eq!(copied,*animation.editor_draft.as_ref().unwrap().raw());assert_eq!(std::fs::read(&original_file).unwrap(),bytes);
    let stale_copy_plan=animation.prepare_copy().unwrap();
    assert_eq!(unsafe{test_rust_commit_count()},1);assert!(unsafe{test_rust_active_count()}>0);assert_eq!(unsafe{test_rust_active_valid()},1);
    assert_eq!(raw["objects"][0]["base"]["x"],0);
    let mut edit=animation.begin_inspector(BindingField::X).unwrap();
    edit.edit.text_mut().select_all();edit.edit.text_mut().commit("7");
    let stage=animation.stage_inspector_enter(&mut edit).unwrap().unwrap();
    unsafe{test_rust_commit_fail(1)};
    assert!(animation.publish_staged(&stage,&owner,&mut slot).is_err());
    unsafe{test_rust_commit_fail(0)};
    assert_eq!(animation.project_revision,12);assert_eq!(slot.as_ref().unwrap().0,12);
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],5.);
    assert_eq!(unsafe{test_rust_commit_count()},1);assert_eq!(unsafe{test_rust_active_valid()},1);
    // The failed edit must not create an undo step; real application history
    // methods restore the preceding state and then redo the one successful edit.
    let undo=animation.stage_history(true).unwrap().unwrap();
    animation.publish_history(&undo,&owner,&mut slot).unwrap();
    assert!(stale_copy_plan.create(animation.playback.inspection(),animation.editor_draft.as_ref().unwrap(),animation.project_revision,&copy_root.join("stale")).is_err());assert!(!copy_root.join("stale").exists());
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],0.);
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["x"],10.);
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][2]["base"]["x"],20.);
    assert_eq!(animation.playback.selected_id(),Some(id.as_str()));
    let redo=animation.stage_history(false).unwrap().unwrap();
    animation.publish_history(&redo,&owner,&mut slot).unwrap();
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],5.);
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["x"],15.);
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][2]["base"]["x"],25.);
    assert_eq!(animation.playback.selected_id(),Some(id.as_str()));
    assert_eq!(unsafe{test_rust_commit_count()},3);assert_eq!(unsafe{test_rust_active_valid()},1);
    // Selection/catalog changes invalidate an open session even if the same
    // selected ID is subsequently restored (ABA).
    let mut stale=animation.begin_inspector(BindingField::X).unwrap();
    stale.edit.text_mut().select_all();stale.edit.text_mut().commit("9");
    animation.catalog_epoch.invalidate();
    assert!(animation.stage_inspector_enter(&mut stale).is_err());
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],5.);
    assert_eq!(unsafe{test_rust_commit_count()},3);
    // A manually typed mouse binding must not be published when the project
    // has no configured mouse source, even if CPU-only staging accepts it.
    let mut unavailable=animation.begin_inspector(BindingField::X).unwrap();
    unavailable.edit.text_mut().select_all();unavailable.edit.text_mut().commit("mouse.x");
    let unavailable=animation.stage_inspector_enter(&mut unavailable).unwrap().unwrap();
    assert!(animation.publish_staged(&unavailable,&owner,&mut slot).is_err());
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],5.);
    assert_eq!(unsafe{test_rust_commit_count()},3);assert_eq!(unsafe{test_rust_active_valid()},1);
    // A renamed, configured mouse is recognized during staging, but the real
    // host publication must still reject it when the OS hook isn't open.
    let mut named=animation.begin_inspector(BindingField::X).unwrap();
    named.edit.text_mut().select_all();named.edit.text_mut().commit("cursor.x");
    let named=animation.stage_inspector_enter(&mut named).unwrap().unwrap();
    assert!(animation.playback.provides_mouse_axis("cursor.x"));
    assert!(animation.publish_staged(&named,&owner,&mut slot).is_err());
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],5.);
    assert_eq!(unsafe{test_rust_commit_count()},3);assert_eq!(unsafe{test_rust_active_valid()},1);
    // Exercise the application wrappers for internal focus, IME, blur and
    // popup choice without pretending that SDL has dispatched real UI events.
    use native_window_rig_demo::parameter_picker::{PickerBlur,PickerFocus};
    let mut blur=animation.begin_inspector(BindingField::X).unwrap();
    blur.edit.text_mut().select_all();blur.edit.text_mut().commit("8");
    assert!(animation.stage_inspector_blur(&mut blur,PickerBlur::Field,PickerFocus::Popup).unwrap().is_none());
    assert!(animation.stage_inspector_blur(&mut blur,PickerBlur::Field,PickerFocus::Unknown).is_err());
    blur.edit.text_mut().preedit("9",0,1);
    assert!(animation.stage_inspector_blur(&mut blur,PickerBlur::Search,PickerFocus::Outside).is_err());
    blur.edit.text_mut().commit("");
    let stage=animation.stage_inspector_blur(&mut blur,PickerBlur::Search,PickerFocus::Outside).unwrap().unwrap();
    animation.publish_staged(&stage,&owner,&mut slot).unwrap();
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],8.);
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][1]["base"]["x"],18.);
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][2]["base"]["x"],28.);
    assert_eq!(unsafe{test_rust_commit_count()},4);assert_eq!(unsafe{test_rust_active_valid()},1);
    // Controller choice uses the same guarded publication; a pending IME is
    // retryable, while a later stale catalog invalidates the session entirely.
    let mut controller=InspectorController::begin(window,&mut animation,BindingField::X).unwrap();
    let index=controller.session.as_ref().unwrap().picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).unwrap().iter().position(|item|item.name=="cursor.x").unwrap();
    controller.session.as_mut().unwrap().edit.text_mut().preedit("9",0,1);
    assert!(controller.choose(index,&mut animation,&owner,&mut slot).is_err());assert!(controller.session.is_some());
    animation.catalog_epoch.invalidate();assert!(controller.choose(index,&mut animation,&owner,&mut slot).is_err());assert!(controller.session.is_none());
    let mut controller=InspectorController::begin(window,&mut animation,BindingField::X).unwrap();
    let index=controller.session.as_ref().unwrap().picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).unwrap().iter().position(|item|item.name=="cursor.x").unwrap();
    assert!(controller.choose(index,&mut animation,&owner,&mut slot).is_err());assert_eq!(controller.session.as_ref().unwrap().edit.text().text(),"cursor.x"); // no OS hook
    controller.cancel();
    assert_eq!(unsafe{test_rust_commit_count()},4);
    let mut choice=animation.begin_inspector(BindingField::X).unwrap();
    let index=choice.picker.choices(animation.playback.inspection(),animation.project_revision,animation.playback.selected_id(),&animation.catalog_epoch).unwrap().iter().position(|item|item.name=="cursor.x").unwrap();
    let candidate=animation.stage_inspector_choice(&mut choice,index).unwrap().unwrap();
    assert!(animation.publish_staged(&candidate,&owner,&mut slot).is_err()); // no OS hook
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],8.);
    assert_eq!(unsafe{test_rust_commit_count()},4);assert_eq!(raw["objects"][0]["base"]["x"],0);
    unsafe{host_forget_project_gpu()};assert_eq!(unsafe{test_rust_active_count()},0);drop(animation);assert_eq!(std::fs::read(&original_file).unwrap(),bytes);std::fs::remove_dir_all(copy_root).unwrap();
}

#[test]
fn application_compound_binding_numeric_edit_rejects_failed_gpu_then_roundtrips(){
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;assert_ne!(unsafe{test_rust_host_add()},0);assert_ne!(unsafe{test_rust_host_add()},0);
    let window=unsafe{test_rust_selected_id()};let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut child=raw["objects"][0].clone();child.as_object_mut().unwrap().remove("artMesh");child["id"]="child".into();child["parentId"]="group".into();child["base"]["x"]=10.into();child["script"]="".into();
    let mut group=child.clone();group["id"]="group".into();group["parentId"]=serde_json::Value::Null;group["kind"]="group".into();group["base"]["x"]=0.into();group["script"]="y = time".into();group["baseBindings"]=serde_json::json!({"x":"twitch.cheer"});
    raw["objects"]=serde_json::json!([group,child]);raw["modules"]=serde_json::json!([{"type":"twitch","name":"twitch","enabled":true,"config":{"source":{"transport":"twitch","mapping":[{"event":"channel.cheer","input":"cheer","path":"$.payload.event.bits"}]}}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());
    let mut playback=ProjectPlayback::new_with_twitch(scene.clone(),inspection).unwrap();playback.preview_visibility().restore_selection(&scene,Some("group")).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|revision|revision.set(31));let mut slot=Some((31,scene));
    let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:31,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};
    let commits=unsafe{test_rust_commit_count()};
    let mut edit=animation.begin_inspector(BindingField::X).unwrap();edit.edit.text_mut().select_all();edit.edit.text_mut().commit("5");let stage=animation.stage_inspector_enter(&mut edit).unwrap().unwrap();
    unsafe{test_rust_commit_fail(1)};assert!(animation.publish_staged(&stage,&owner,&mut slot).is_err());unsafe{test_rust_commit_fail(0)};
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);assert_eq!(unsafe{test_rust_commit_count()},commits);
    let mut edit=animation.begin_inspector(BindingField::X).unwrap();edit.edit.text_mut().select_all();edit.edit.text_mut().commit("5");let stage=animation.stage_inspector_enter(&mut edit).unwrap().unwrap();animation.publish_staged(&stage,&owner,&mut slot).unwrap();
    let d=animation.editor_draft.as_ref().unwrap().raw();assert!(d["objects"][0].get("baseBindings").is_none());assert_eq!(d["objects"][0]["base"]["x"],5.);assert_eq!(d["objects"][1]["base"]["x"],15.);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);
    let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut slot).unwrap();let d=animation.editor_draft.as_ref().unwrap().raw();assert_eq!(d["objects"][1]["base"]["x"],15.);assert!(d["objects"][0].get("baseBindings").is_none());
    assert_eq!(unsafe{test_rust_commit_count()},commits+3);assert_eq!(animation.playback.selected_id(),Some("group"));assert_eq!(raw["objects"][0]["baseBindings"]["x"],"twitch.cheer");
    unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn inspector_event_owner_guards_focus_ime_and_failed_publication(){
    use native_window_rig_demo::parameter_picker::{PickerBlur,PickerFocus};
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};let other=unsafe{test_rust_host_add()};assert_ne!(other,0);
    let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    PRIMARY_MOUSE_WINDOW.with(|p|{let mut primary=mouse_window(&owner);primary.id=other;p.set(Some(primary));assert_eq!(publication_mouse_window(&owner).id,other);p.set(None);assert_eq!(publication_mouse_window(&owner).id,window);});
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["base"]["x"]=0.into();sprite["script"]="y = time".into();raw["objects"]=serde_json::json!([sprite]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|revision|revision.set(41));let mut slot=Some((41,scene));
    let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:41,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};
    let event=|window_id:u32,kind:i32,text:&str|{let mut e=Event::default();e.window_id=window_id;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    // Route real SDL dummy mouse events through layout/capture into the real
    // inspector controller. No live UI or hardware GPU is involved.
    let layout=native_ui_core::inspector_interaction::InspectorLayout::new(rect(0.,0.,300.,180.),rect(0.,0.,800.,600.),0.,12.,None).unwrap();
    let mut pointer=InspectorPointerBridge::new(window).unwrap();
    let pump=|kind:i32|{assert_eq!(unsafe{host_test_mouse(kind,10,40)},1);for _ in 0..100 {let mut e=Event::default();if unsafe{host_event(&mut e,100)}!=0 && e.kind==kind{return e;}}panic!("missing SDL mouse event");};
    assert_eq!(pointer.pointer(&pump(3),1,&layout,&mut animation,&owner,&mut slot).unwrap(),InspectorPointerResult::Pressed);
    assert_eq!(pointer.pointer(&pump(5),2,&layout,&mut animation,&owner,&mut slot).unwrap(),InspectorPointerResult::Ignored);assert!(pointer.session.is_none());
    assert_eq!(pointer.pointer(&pump(3),3,&layout,&mut animation,&owner,&mut slot).unwrap(),InspectorPointerResult::Pressed);
    assert_eq!(pointer.pointer(&pump(5),3,&layout,&mut animation,&owner,&mut slot).unwrap(),InspectorPointerResult::Editing);
    let control=&mut pointer.session.as_mut().unwrap().1;
    control.key(&event(window,29,""),&mut animation,&owner,&mut slot).unwrap();control.key(&event(window,10,"4"),&mut animation,&owner,&mut slot).unwrap();
    assert_eq!(control.key(&event(window,26,""),&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Closed{published:false});
    pointer.cancel();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);assert_eq!(unsafe{test_rust_commit_count()},0);
    // End-to-end coordinator flow over real project data and fake GPU; the
    // live UI has not yet adopted this coordinator.
    use inspector_coordinator::{InspectorCoordinator,Outcome};
    let mut ui=InspectorCoordinator::new(window).unwrap();let vp=rect(0.,0.,300.,180.);let win=rect(0.,0.,800.,600.);
    let mouse=|kind:i32,x:i32,y:i32|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.x=x;e.y=y;e};
    assert_eq!(ui.event(&mouse(3,10,40),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Consumed);
    assert_eq!(ui.event(&mouse(5,10,40),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Consumed);
    let painted=ui.frame(&animation,vp,win).unwrap();let popup=painted.layout.popup.unwrap();
    let (sx,sy)=((popup.search.x+1.) as i32,(popup.search.y+1.) as i32);
    ui.event(&mouse(3,sx,sy),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&mouse(5,sx,sy),&mut animation,&owner,&mut slot,vp,win).unwrap();
    assert_eq!(ui.event(&event(window,11,"я"),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Consumed);
    assert!(ui.event(&event(window,25,""),&mut animation,&owner,&mut slot,vp,win).is_err());
    let (cx,cy)=((popup.tabs[1].x+1.) as i32,(popup.tabs[1].y+1.) as i32);
    ui.event(&mouse(3,cx,cy),&mut animation,&owner,&mut slot,vp,win).unwrap();assert!(ui.event(&mouse(5,cx,cy),&mut animation,&owner,&mut slot,vp,win).is_err());
    ui.event(&event(window,11,""),&mut animation,&owner,&mut slot,vp,win).unwrap();
    ui.event(&event(window,10,"not-found"),&mut animation,&owner,&mut slot,vp,win).unwrap();
    assert_eq!(ui.event(&event(window,25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Consumed);
    assert_eq!(ui.event(&event(window,26,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Consumed);
    assert_eq!(ui.event(&event(window,26,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:false});
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);assert_eq!(unsafe{test_rust_commit_count()},0);
    let mut search_owner=InspectorController::begin(window,&mut animation,BindingField::X).unwrap();
    let mut search=native_window_rig_demo::text::TextField::new("");search.focus();
    assert_eq!(search_owner.search_key(&event(other,10,"x"),&mut search,&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Ignored);assert_eq!(search.text(),"");
    assert_eq!(search_owner.search_key(&event(window,11,"я"),&mut search,&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Editing);
    assert!(search_owner.category(1,&search,&mut animation,&owner).is_err());assert!(search_owner.search_key(&event(window,25,""),&mut search,&mut animation,&owner,&mut slot).is_err());
    search_owner.search_key(&event(window,11,""),&mut search,&mut animation,&owner,&mut slot).unwrap();
    assert_eq!(search_owner.category(1,&search,&mut animation,&owner).unwrap(),InspectorDispatch::Editing);
    assert!(search_owner.category(4,&search,&mut animation,&owner).is_err());assert!(search_owner.session.is_some());
    animation.catalog_epoch.invalidate();assert!(search_owner.search_key(&event(window,10,"x"),&mut search,&mut animation,&owner,&mut slot).is_err());assert!(search_owner.session.is_none());
    let mut search_owner=InspectorController::begin(window,&mut animation,BindingField::X).unwrap();search.preedit("я",0,1);animation.catalog_epoch.invalidate();
    assert!(search_owner.category(1,&search,&mut animation,&owner).is_err());assert!(search_owner.session.is_none());search.preedit("",0,0);
    // Stale selection/catalog must close even while IME composition is active.
    let mut stale=InspectorController::begin(window,&mut animation,BindingField::X).unwrap();
    stale.key(&event(window,11,"4"),&mut animation,&owner,&mut slot).unwrap();
    animation.catalog_epoch.invalidate();assert!(stale.key(&event(window,25,""),&mut animation,&owner,&mut slot).is_err());assert!(stale.session.is_none());
    let mut stale=InspectorController::begin(window,&mut animation,BindingField::X).unwrap();
    stale.key(&event(window,11,"4"),&mut animation,&owner,&mut slot).unwrap();animation.catalog_epoch.invalidate();
    assert!(stale.blur(PickerBlur::Field,PickerFocus::Unknown,&mut animation,&owner,&mut slot).is_err());assert!(stale.session.is_none());
    let mut ctrl=InspectorController::begin(window,&mut animation,BindingField::X).unwrap();
    assert_eq!(ctrl.key(&event(other,10,"8"),&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Ignored);
    assert_eq!(ctrl.key(&event(window,29,""),&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Editing);
    assert_eq!(ctrl.key(&event(window,11,"6"),&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Editing);
    assert!(ctrl.key(&event(window,25,""),&mut animation,&owner,&mut slot).is_err());assert!(ctrl.session.is_some());
    assert_eq!(ctrl.blur(PickerBlur::Field,PickerFocus::Popup,&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Editing);
    assert!(ctrl.blur(PickerBlur::Field,PickerFocus::Unknown,&mut animation,&owner,&mut slot).is_err());assert!(ctrl.session.is_some());
    assert!(ctrl.blur(PickerBlur::Field,PickerFocus::Outside,&mut animation,&owner,&mut slot).is_err());assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);
    assert_eq!(ctrl.key(&event(window,10,"6"),&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Editing);
    unsafe{test_rust_commit_fail(1)};assert!(ctrl.blur(PickerBlur::Field,PickerFocus::Outside,&mut animation,&owner,&mut slot).is_err());unsafe{test_rust_commit_fail(0)};
    assert!(ctrl.session.is_some());assert_eq!(ctrl.session.as_ref().unwrap().edit.text().text(),"6");assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);assert_eq!(unsafe{test_rust_commit_count()},0);
    assert_eq!(ctrl.key(&event(window,26,""),&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Closed{published:false});
    let mut ctrl=InspectorController::begin(window,&mut animation,BindingField::X).unwrap();ctrl.key(&event(window,29,""),&mut animation,&owner,&mut slot).unwrap();ctrl.key(&event(window,10,"7"),&mut animation,&owner,&mut slot).unwrap();
    assert_eq!(ctrl.key(&event(window,25,""),&mut animation,&owner,&mut slot).unwrap(),InspectorDispatch::Closed{published:true});
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],7.);assert_eq!(unsafe{test_rust_commit_count()},1);assert_eq!(raw["objects"][0]["base"]["x"],0);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);
    unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn coordinator_numeric_commit_undo_and_gpu_failure_across_windows(){
    use inspector_coordinator::{InspectorCoordinator,Outcome};
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};let other=unsafe{test_rust_host_add()};
    let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["base"]["x"]=0.into();object["script"]="y = time".into();raw["objects"]=serde_json::json!([object]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());
    let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|revision|revision.set(61));let mut slot=Some((61,scene));
    let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:61,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};
    let vp=rect(0.,0.,300.,180.);let win=rect(0.,0.,800.,600.);let mut ui=InspectorCoordinator::new(window).unwrap();
    let e=|window_id:u32,kind:i32,text:&str|{let mut e=Event::default();e.window_id=window_id;e.kind=kind;e.x=10;e.y=40;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    let small=rect(0.,0.,300.,60.);
    ui.event(&e(window,3,""),&mut animation,&owner,&mut slot,small,win).unwrap();ui.event(&e(window,5,""),&mut animation,&owner,&mut slot,small,win).unwrap();
    assert!(ui.frame(&animation,small,win).unwrap().layout.popup.is_some());
    let mut wheel=e(window,24,"");wheel.x=1;wheel.y=50;wheel.start=-10;
    assert_eq!(ui.event(&wheel,&mut animation,&owner,&mut slot,small,win).unwrap(),Outcome::Consumed);
    assert!(ui.frame(&animation,small,win).unwrap().layout.popup.is_none());
    assert_eq!(ui.event(&e(window,26,""),&mut animation,&owner,&mut slot,small,win).unwrap(),Outcome::Closed{published:false});
    let mut ui=InspectorCoordinator::new(window).unwrap();
    assert_eq!(ui.event(&e(other,3,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Ignored);
    ui.event(&e(window,3,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&e(window,5,""),&mut animation,&owner,&mut slot,vp,win).unwrap();
    ui.event(&e(window,29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&e(window,10,"9"),&mut animation,&owner,&mut slot,vp,win).unwrap();
    let mut other_field=e(window,3,"");other_field.x=120;
    assert_eq!(ui.event(&other_field,&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::NeedsFieldChange(native_ui_core::inspector_interaction::Target::Field(native_ui_core::inspector_grid::BaseField::Y)));
    let mut outside=e(window,3,"");outside.x=500;outside.y=400;
    assert_eq!(ui.event(&outside,&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Outside{published:true});
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],9.);assert_eq!(unsafe{test_rust_commit_count()},1);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);
    ui.event(&e(window,3,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&e(window,5,""),&mut animation,&owner,&mut slot,vp,win).unwrap();
    ui.event(&e(window,29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&e(window,10,"8"),&mut animation,&owner,&mut slot,vp,win).unwrap();
    unsafe{test_rust_commit_fail(1)};assert!(ui.event(&e(window,25,""),&mut animation,&owner,&mut slot,vp,win).is_err());unsafe{test_rust_commit_fail(0)};
    assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);assert_eq!(unsafe{test_rust_commit_count()},2);assert_eq!(unsafe{test_rust_active_valid()},1);
    assert!(ui.active());assert_eq!(ui.active_text_for_test(),Some(("8",false)));
    assert_eq!(ui.event(&e(window,25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true});assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],8.);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);
    unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn all_nine_inspector_fields_accept_numeric_edits_and_undo_on_fake_gpu(){
    use inspector_coordinator::{InspectorCoordinator,Outcome};
    use native_ui_core::inspector_grid::BaseField;
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};
    let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["script"]="layer = 0".into();object["base"]["layer"]=0.into();raw["objects"]=serde_json::json!([object]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());
    let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|r|r.set(81));let mut slot=Some((81,scene));
    let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:81,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};
    let vp=rect(0.,0.,300.,180.);let win=rect(0.,0.,800.,600.);let mut ui=InspectorCoordinator::new(window).unwrap();
    let key=|kind,text:&str|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    let cases=[(BaseField::X,"12",12.),(BaseField::Y,"7",7.),(BaseField::Rotation,"30",30.),(BaseField::SizeX,"2",2.),(BaseField::SizeY,"3",3.),(BaseField::Layer,"4",4.),(BaseField::SkewX,"15",15.),(BaseField::SkewY,"-15",-15.),(BaseField::Opacity,"0.5",0.5)];
    for (field,text,expected) in cases {
        let before=animation.playback.inspection().raw().clone();let layout=ui.frame(&animation,vp,win).unwrap().layout;let cell=layout.grid.cells.iter().find(|c|c.field==field).unwrap();let visible=cell.visible_input.unwrap();
        let mut down=key(3,"");down.x=(visible.x+5.) as i32;down.y=(visible.y+5.) as i32;let mut up=key(5,"");up.x=down.x;up.y=down.y;
        ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();assert!(ui.active(),"{field:?}");
        ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,text),&mut animation,&owner,&mut slot,vp,win).unwrap();
        assert_eq!(ui.event(&key(25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true},"{field:?}");
        assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"][field.key()].as_f64(),Some(expected),"{field:?}");
        let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&before,"{field:?}");
        let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"][field.key()].as_f64(),Some(expected),"{field:?}");
    }
    assert_eq!(unsafe{test_rust_commit_count()},27);unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn inspector_accepts_multiple_source_bindings_across_all_fields_on_fake_gpu(){
    use inspector_coordinator::{InspectorCoordinator,Outcome};use native_ui_core::inspector_grid::BaseField;
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["script"]="x = 0\ny = 0\nrotation = 0\nsizeX = 1\nsizeY = 1\nskewX = 0\nskewY = 0\nopacity = 1\nlayer = 0".into();object["base"]["layer"]=0.into();raw["objects"]=serde_json::json!([object]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|r|r.set(91));let mut slot=Some((91,scene));let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:91,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};
    let vp=rect(0.,0.,300.,180.);let win=rect(0.,0.,800.,600.);let mut ui=InspectorCoordinator::new(window).unwrap();let key=|kind,text:&str|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    for field in [BaseField::X,BaseField::Y,BaseField::Rotation,BaseField::SizeX,BaseField::SizeY,BaseField::SkewX,BaseField::SkewY,BaseField::Opacity,BaseField::Layer] {
        let before=animation.playback.inspection().raw().clone();let layout=ui.frame(&animation,vp,win).unwrap().layout;let visible=layout.grid.cells.iter().find(|c|c.field==field).unwrap().visible_input.unwrap();let mut down=key(3,"");down.x=(visible.x+5.) as i32;down.y=(visible.y+5.) as i32;let mut up=key(5,"");up.x=down.x;up.y=down.y;
        ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();assert!(ui.active(),"{field:?}");ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,"manual.value"),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.event(&key(25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true},"{field:?}");
        let after=animation.editor_draft.as_ref().unwrap().raw().clone();assert_eq!(after["objects"][0]["baseBindings"][field.key()],"manual.value");let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&before);let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&after);
    }
    let before=animation.editor_draft.as_ref().unwrap().raw().clone();let layout=ui.frame(&animation,vp,win).unwrap().layout;let visible=layout.grid.cells.iter().find(|c|c.field==BaseField::X).unwrap().visible_input.unwrap();let mut down=key(3,"");down.x=(visible.x+5.) as i32;down.y=(visible.y+5.) as i32;let mut up=key(5,"");up.x=down.x;up.y=down.y;
    ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,"manual.value*200"),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.event(&key(25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true});
    let after=animation.editor_draft.as_ref().unwrap().raw().clone();assert_eq!(after["objects"][0]["baseBindings"]["x"],"manual.value*200");let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&before);let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&after);
    assert_eq!(unsafe{test_rust_commit_count()},30);unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn inspector_edits_numeric_layer_without_losing_existing_bindings(){
    use inspector_coordinator::{InspectorCoordinator,Outcome};use native_ui_core::inspector_grid::BaseField;
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["script"]="x = 0\ny = 0\nlayer = 0".into();object["base"]["layer"]=0.into();object["baseBindings"]=serde_json::json!({"x":"manual.value","y":"manual.value"});raw["objects"]=serde_json::json!([object]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));let frame=playback.prepare(0.,Default::default()).unwrap();PROJECT_REVISION.with(|r|r.set(101));let mut slot=Some((101,scene));
    let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:101,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};let vp=rect(0.,0.,300.,180.);let win=rect(0.,0.,800.,600.);let mut ui=InspectorCoordinator::new(window).unwrap();let key=|kind,text:&str|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    let layout=ui.frame(&animation,vp,win).unwrap().layout;let visible=layout.grid.cells.iter().find(|c|c.field==BaseField::Layer).unwrap().visible_input.unwrap();let mut down=key(3,"");down.x=(visible.x+5.) as i32;down.y=(visible.y+5.) as i32;let mut up=key(5,"");up.x=down.x;up.y=down.y;ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,"2"),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.event(&key(25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true});
    let updated=animation.editor_draft.as_ref().unwrap().raw().clone();assert_eq!(updated["objects"][0]["base"]["layer"],2.);assert_eq!(updated["objects"][0]["baseBindings"],raw["objects"][0]["baseBindings"]);let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&updated);assert_eq!(unsafe{test_rust_commit_count()},3);unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn inspector_replaces_layer_binding_with_number_and_undoes(){
    use inspector_coordinator::{InspectorCoordinator,Outcome};use native_ui_core::inspector_grid::BaseField;
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["script"]="x = 0\ny = 0".into();object["base"]["layer"]=0.into();object["baseBindings"]=serde_json::json!({"x":"manual.value","layer":"manual.value"});raw["objects"]=serde_json::json!([object]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));let frame=playback.prepare(0.,Default::default()).unwrap();PROJECT_REVISION.with(|r|r.set(101));let mut slot=Some((101,scene));
    let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:101,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};let vp=rect(0.,0.,300.,180.);let win=rect(0.,0.,800.,600.);let mut ui=InspectorCoordinator::new(window).unwrap();let key=|kind,text:&str|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    let layout=ui.frame(&animation,vp,win).unwrap().layout;let visible=layout.grid.cells.iter().find(|c|c.field==BaseField::Layer).unwrap().visible_input.unwrap();let mut down=key(3,"");down.x=(visible.x+5.) as i32;down.y=(visible.y+5.) as i32;let mut up=key(5,"");up.x=down.x;up.y=down.y;ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,"2"),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.event(&key(25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true});
    let updated=animation.editor_draft.as_ref().unwrap().raw().clone();assert_eq!(updated["objects"][0]["base"]["layer"],2.);assert_eq!(updated["objects"][0]["baseBindings"],serde_json::json!({"x":"manual.value"}));let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&updated);assert_eq!(unsafe{test_rust_commit_count()},3);unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn inspector_completes_generated_object_local_and_undoes(){
    use inspector_coordinator::{InspectorCoordinator,Outcome};use native_ui_core::inspector_grid::BaseField;
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut target=raw["objects"][0].clone();let mut source=raw["objects"][1].clone();for obj in [&mut target,&mut source]{obj.as_object_mut().unwrap().remove("artMesh");obj["parentId"]=serde_json::Value::Null;obj["base"]["x"]=0.into();}target["id"]="target".into();target["script"]="x = 0".into();source["id"]="0000s_0002".into();source["script"]="sway = 5".into();raw["objects"]=serde_json::json!([target,source]);raw["modules"]=serde_json::json!([]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());let index=scene.draw_ids.iter().position(|id|id=="target").unwrap();let point=scene.draws[index].first as usize;let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(index));let frame=playback.prepare(0.,Default::default()).unwrap();let initial=frame.points[point].x;PROJECT_REVISION.with(|r|r.set(121));let mut slot=Some((121,scene));let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:121,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};let vp=rect(0.,0.,300.,180.);let win=rect(0.,0.,800.,600.);let mut ui=InspectorCoordinator::new(window).unwrap();let key=|kind,text:&str|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    let layout=ui.frame(&animation,vp,win).unwrap().layout;let visible=layout.grid.cells.iter().find(|c|c.field==BaseField::X).unwrap().visible_input.unwrap();let mut down=key(3,"");down.x=(visible.x+5.) as i32;down.y=(visible.y+5.) as i32;let mut up=key(5,"");up.x=down.x;up.y=down.y;ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,"0000s_"),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.event(&key(25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true});
    let after=animation.editor_draft.as_ref().unwrap().raw().clone();assert_eq!(after["objects"][0]["baseBindings"]["x"],"0000s_0002.sway");assert!((animation.frame.points[point].x-initial-5.).abs()<1e-4);let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&after);unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn inspector_accepts_generated_object_parameter_and_undoes(){
    use inspector_coordinator::{InspectorCoordinator,Outcome};use native_ui_core::inspector_grid::BaseField;
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut target=raw["objects"][0].clone();let mut source=raw["objects"][1].clone();for obj in [&mut target,&mut source]{obj.as_object_mut().unwrap().remove("artMesh");obj["parentId"]=serde_json::Value::Null;obj["base"]["x"]=0.into();}target["id"]="target".into();target["script"]="x = 0".into();source["id"]="0000s_0002".into();source["script"]="x = 5".into();raw["objects"]=serde_json::json!([target,source]);raw["modules"]=serde_json::json!([]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());let index=scene.draw_ids.iter().position(|id|id=="target").unwrap();let point=scene.draws[index].first as usize;let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(index));let frame=playback.prepare(0.,Default::default()).unwrap();let initial=frame.points[point].x;PROJECT_REVISION.with(|r|r.set(121));let mut slot=Some((121,scene));let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:121,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};let vp=rect(0.,0.,300.,180.);let win=rect(0.,0.,800.,600.);let mut ui=InspectorCoordinator::new(window).unwrap();let key=|kind,text:&str|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    let layout=ui.frame(&animation,vp,win).unwrap().layout;let visible=layout.grid.cells.iter().find(|c|c.field==BaseField::X).unwrap().visible_input.unwrap();let mut down=key(3,"");down.x=(visible.x+5.) as i32;down.y=(visible.y+5.) as i32;let mut up=key(5,"");up.x=down.x;up.y=down.y;ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,"0000s_0002.x"),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.event(&key(25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true});
    let after=animation.editor_draft.as_ref().unwrap().raw().clone();assert_eq!(after["objects"][0]["baseBindings"]["x"],"0000s_0002.x");assert!((animation.frame.points[point].x-initial-5.).abs()<1e-4);let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&after);unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn inspector_drag_selects_text_and_replaces_selection(){
    use inspector_coordinator::{InspectorCoordinator,Outcome};use native_ui_core::inspector_grid::BaseField;
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["script"]="".into();object["base"]["x"]=0.into();raw["objects"]=serde_json::json!([object]);
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|r|r.set(111));let mut slot=Some((111,scene));let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:111,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};let vp=rect(0.,0.,300.,180.);let win=rect(0.,0.,800.,600.);let mut ui=InspectorCoordinator::new(window).unwrap();let key=|kind,text:&str|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    let layout=ui.frame(&animation,vp,win).unwrap().layout;let cell=layout.grid.cells.iter().find(|c|c.field==BaseField::X).unwrap();let input=cell.input;let mut down=key(3,"");down.x=(input.x+5.) as i32;down.y=(input.y+5.) as i32;let mut up=key(5,"");up.x=down.x;up.y=down.y;ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,"123456"),&mut animation,&owner,&mut slot,vp,win).unwrap();
    let width=inspector_coordinator::measure_text("123");assert!(width>0.);let mut down=key(3,"");down.x=(input.x+4.+width) as i32;down.y=(input.y+5.) as i32;let mut movement=key(4,"");movement.x=down.x+200;movement.y=down.y+200;let mut up=key(5,"");up.x=movement.x;up.y=movement.y;
    ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&movement,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(34,""),&mut animation,&owner,&mut slot,vp,win).unwrap();let mut clipboard=[0u8;64];let n=unsafe{host_clipboard_get(clipboard.as_mut_ptr() as *mut i8,64)};assert_eq!(&clipboard[..n as usize],b"456");
    // Reverse direction must retain the same selection and release outside the field.
    let mut down=key(3,"");down.x=(input.x+4.+inspector_coordinator::measure_text("123456")) as i32;down.y=(input.y+5.) as i32;let mut movement=key(4,"");movement.x=(input.x+4.+width) as i32;movement.y=down.y-100;let mut up=key(5,"");up.x=movement.x;up.y=movement.y;
    ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&movement,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&up,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(34,""),&mut animation,&owner,&mut slot,vp,win).unwrap();let n=unsafe{host_clipboard_get(clipboard.as_mut_ptr() as *mut i8,64)};assert_eq!(&clipboard[..n as usize],b"456");ui.event(&key(14,""),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.event(&key(25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true});assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],123.);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert_eq!(animation.editor_draft.as_ref().unwrap().raw(),&raw);unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn inspector_wraps_live_numeric_input_and_selects_across_visual_lines(){
    use inspector_coordinator::{InspectorCoordinator,Outcome};use native_ui_core::inspector_grid::BaseField;
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let window=unsafe{test_rust_selected_id()};let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["script"]="".into();object["base"]["x"]=0.into();raw["objects"]=serde_json::json!([object]);
    let inspection=native_window_rig_demo::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|r|r.set(711));let mut slot=Some((711,scene));let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:711,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};
    let vp=rect(0.,0.,300.,250.);let win=rect(0.,0.,800.,600.);let mut ui=InspectorCoordinator::new(window).unwrap();let key=|kind,text:&str|{let mut e=Event::default();e.window_id=window;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    let input=ui.frame(&animation,vp,win).unwrap().layout.grid.cells[0].input;let click=|kind,x:f32,y:f32,shift:i32|{let mut e=key(kind,"");e.x=x as i32;e.y=y as i32;e.shift=shift;e};
    ui.event(&click(3,input.x+5.,input.y+5.,0),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&click(5,input.x+5.,input.y+5.,0),&mut animation,&owner,&mut slot,vp,win).unwrap();
    ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();let text="12345678901234567890";ui.event(&key(10,text),&mut animation,&owner,&mut slot,vp,win).unwrap();
    let (view,caret)=ui.render_frame(&animation,vp,win).unwrap();let cell=view.layout.grid.cells.iter().find(|c|c.field==BaseField::X).unwrap();assert!(cell.input.height>26.);assert!(caret.is_some());
    let wrapped=native_window_rig_demo::wrapped_text::WrappedText::new(text,cell.input.width-32.,inspector_coordinator::measure_text).unwrap();assert!(wrapped.lines.len()>=2);let first=wrapped.lines[0].end;assert!(view.paint.base_text.iter().any(|s|s.text.as_str()==&text[..first]));assert!(view.paint.base_text.iter().any(|s|s.text.as_str()==&text[wrapped.lines[1].start..wrapped.lines[1].end]));
    // A byte offset at a soft wrap has two visual caret positions. Clicking
    // the end of the first line must not jump the caret to the next line.
    let end_x=cell.input.x+4.+inspector_coordinator::measure_text(&text[..first]);let end_y=cell.input.y+5.;ui.event(&click(3,end_x,end_y,0),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&click(5,end_x,end_y,0),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.render_frame(&animation,vp,win).unwrap().1.unwrap().y,cell.input.y+4.);
    ui.event(&key(28,""),&mut animation,&owner,&mut slot,vp,win).unwrap();
    ui.event(&key(11,"я"),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.active_text_for_test(),Some((text,true)));assert!(ui.render_frame(&animation,vp,win).unwrap().1.is_some());ui.event(&key(10,""),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.active_text_for_test(),Some((text,false)));
    let input=cell.input;let x=input.x+4.;let y=input.y+5.;let next_x=x+inspector_coordinator::measure_text(&text[wrapped.lines[1].start..wrapped.lines[1].stops[1].0]);
    ui.event(&click(3,x,y,0),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&click(5,x,y,0),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&click(3,next_x,y+18.,1),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&click(5,next_x,y+18.,1),&mut animation,&owner,&mut slot,vp,win).unwrap();
    ui.event(&key(34,""),&mut animation,&owner,&mut slot,vp,win).unwrap();let mut clipboard=[0u8;128];let n=unsafe{host_clipboard_get(clipboard.as_mut_ptr() as *mut i8,128)};assert_eq!(&clipboard[..n as usize],&text.as_bytes()[..wrapped.lines[1].stops[1].0]);
    // The popup search is also wrapped; focus, pointer mapping and IME
    // preview use the same expanded search geometry as its paint plan.
    let search=ui.frame(&animation,vp,win).unwrap().layout.popup.unwrap().search;
    ui.event(&click(3,search.x+5.,search.y+5.,0),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&click(5,search.x+5.,search.y+5.,0),&mut animation,&owner,&mut slot,vp,win).unwrap();
    let chunk="abcdefghijklmnopqrstuvwx";ui.event(&key(10,chunk),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,chunk),&mut animation,&owner,&mut slot,vp,win).unwrap();
    let query=format!("{chunk}{chunk}");let (view,caret)=ui.render_frame(&animation,vp,win).unwrap();let search=view.layout.popup.as_ref().unwrap().search;assert!(search.height>26.);assert!(caret.is_some());let query_layout=native_window_rig_demo::wrapped_text::WrappedText::new(&query,search.width-8.,inspector_coordinator::measure_text).unwrap();assert!(query_layout.lines.len()>1);assert!(view.paint.popup_text.iter().any(|s|s.text.as_str()==&query[..query_layout.lines[0].end]));
    ui.event(&key(11,"я"),&mut animation,&owner,&mut slot,vp,win).unwrap();assert!(ui.render_frame(&animation,vp,win).unwrap().1.is_some());ui.event(&key(10,""),&mut animation,&owner,&mut slot,vp,win).unwrap();
    ui.event(&click(3,x,y,0),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&click(5,x,y,0),&mut animation,&owner,&mut slot,vp,win).unwrap();
    // Up/down remain picker navigation when open; closing it exposes visual
    // line navigation without changing Enter confirmation or authored text.
    let toggle_x=input.x+input.width-5.;ui.event(&click(3,toggle_x,y,0),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&click(5,toggle_x,y,0),&mut animation,&owner,&mut slot,vp,win).unwrap();assert!(ui.frame(&animation,vp,win).unwrap().layout.popup.is_none());
    ui.event(&key(27,""),&mut animation,&owner,&mut slot,vp,win).unwrap();let mut down=key(31,"");down.shift=1;ui.event(&down,&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(34,""),&mut animation,&owner,&mut slot,vp,win).unwrap();let n=unsafe{host_clipboard_get(clipboard.as_mut_ptr() as *mut i8,128)};assert_eq!(&clipboard[..n as usize],&text.as_bytes()[..wrapped.lines[1].start]);
    ui.event(&key(29,""),&mut animation,&owner,&mut slot,vp,win).unwrap();ui.event(&key(10,"123"),&mut animation,&owner,&mut slot,vp,win).unwrap();assert_eq!(ui.event(&key(25,""),&mut animation,&owner,&mut slot,vp,win).unwrap(),Outcome::Closed{published:true});assert_eq!(animation.editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],123.);
    unsafe{host_forget_project_gpu()};drop(animation);
}

#[test]
fn window_mask_path_publishes_from_live_animation_and_preserves_owner_on_failure(){
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;assert_eq!(unsafe{test_rust_panel_spans()},1);
    let mut ids=[0u32;2];assert_eq!(unsafe{test_rust_expect_window_order(ids.as_mut_ptr())},1);
    let field=Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new("")));
    let mut windows=vec![WindowView::new(ids[0],field.clone()),WindowView::new(ids[1],field)];
    for (window,scale) in windows.iter_mut().zip([1.,2.]){window.view.fixture_mode=true;window.view.fixture_scale.set(Some(scale));}
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["id"]="mask_test".into();object["base"]["x"]=10.into();object["base"]["y"]=10.into();object["width"]=20.into();object["height"]=20.into();object["pivot"]=serde_json::json!({"x":0,"y":0});object["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":3});raw["objects"]=serde_json::json!([object]);raw["canvas"]=serde_json::json!({"width":100,"height":100});
    let inspection=native_window_rig_demo::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();assert!(native_window_rig_demo::static_project::from_inspection(&inspection).is_err());let scene=Rc::new(native_window_rig_demo::static_project::from_inspection_at_with_window_masks(&inspection,None).unwrap());assert!(scene.requires_window_masks);let placeholder=scene.images[scene.draws[0].mask as usize].clone();assert_eq!(placeholder.rgba,[0,0,0,0]);let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();
    unsafe{test_rust_reset_project_writes()};assert!(prepare_project_gpu(900,&scene).unwrap_err().contains("per-window"));assert_eq!(unsafe{test_rust_project_writes()},0);
    PROJECT_REVISION.with(|r|r.set(900));let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:900,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};
    animation.publish_window_masks(&mut windows).unwrap();for view in animation.window_gpu.as_ref().unwrap().views(){assert_eq!(view.masks.len(),1);assert!(!Rc::ptr_eq(&view.masks[0].image,&placeholder));}let old=animation.window_gpu.as_ref().unwrap().draws().as_ptr();assert_eq!(unsafe{test_rust_commit_count()},1);assert_eq!(unsafe{test_rust_active_valid()},1);
    assert_ne!(animation.window_gpu.as_ref().unwrap().views()[0].transform,animation.window_gpu.as_ref().unwrap().views()[1].transform);
    unsafe{test_rust_commit_fail(1)};assert!(animation.publish_window_masks(&mut windows).is_err());assert_eq!(animation.window_gpu.as_ref().unwrap().draws().as_ptr(),old);assert_eq!(unsafe{test_rust_active_valid()},1);unsafe{test_rust_commit_fail(0)};
    animation.publish_window_masks(&mut windows).unwrap();assert_eq!(unsafe{test_rust_commit_count()},2);assert_eq!(unsafe{test_rust_active_valid()},1);
    PROJECT_STATIC.with(|slot|*slot.borrow_mut()=Some((900,scene)));PROJECT_ANIMATION.with(|slot|*slot.borrow_mut()=Some(animation));unsafe{test_rust_reset_project_writes()};
    for window in &windows {assert_ne!(unsafe{host_select(window.id)},0);assert!(window.view.draw().unwrap());}assert_eq!(unsafe{test_rust_project_writes()},0);
    PROJECT_ANIMATION.with(|slot|{let mut slot=slot.borrow_mut();let a=slot.as_mut().unwrap();a.disable_window_masks("injected failure");assert!(a.window_masks_failed&&a.window_gpu.is_none()&&a.window_masks.is_none());});assert_eq!(unsafe{test_rust_active_count()},0);assert_eq!(unsafe{test_rust_active_valid()},1);
    assert_ne!(unsafe{host_select(windows[0].id)},0);assert!(windows[0].view.draw().unwrap());assert_eq!(unsafe{test_rust_project_writes()},0);
    assert!(!select_canvas_at(windows[0].id,&windows[0].view,400,300));
    // Pending/failed playback has no published scene and cannot use the
    // legacy upload even if a draw is requested before another tick.
    PROJECT_ANIMATION.with(|slot|*slot.borrow_mut()=None);for window in &windows {assert_ne!(unsafe{host_select(window.id)},0);assert!(window.view.draw().unwrap());}assert_eq!(unsafe{test_rust_project_writes()},0);
    unsafe{host_forget_project_gpu()};PROJECT_STATIC.with(|slot|*slot.borrow_mut()=None);
}

#[test]
fn gif_playback_publishes_all_windows_and_hides_on_gpu_failure(){
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;assert_eq!(unsafe{test_rust_panel_spans()},1);let mut ids=[0u32;2];assert_eq!(unsafe{test_rust_expect_window_order(ids.as_mut_ptr())},1);
    let field=Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new("")));let mut windows=vec![WindowView::new(ids[0],field.clone()),WindowView::new(ids[1],field.clone())];for (window,scale) in windows.iter_mut().zip([1.,2.]){window.view.fixture_mode=true;window.view.fixture_scale.set(Some(scale));}
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let src="data:image/gif;base64,R0lGODlhAgACAIEAAP8AAAAAAAAAAAAAACH/C05FVFNDQVBFMi4wAwEAAAAh+QQIDwAAACwAAAAAAgACAAAIBgABCAQQEAAh+QQIGQAAACwAAAAAAgACAIEAAP8AAAAAAAAAAAAIBgABCAQQEAA7".to_owned();let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["id"]="gif_test".into();object["image"]=src.clone().into();object["mask"]=serde_json::json!({"kind":"file","file":src,"feather":0});raw["objects"]=serde_json::json!([object]);raw["canvas"]=serde_json::json!({"width":100,"height":100});
    let bytes=serde_json::to_vec(&raw).unwrap();for (masks,gifs) in [(false,false),(true,false),(false,true)]{assert!(decode_project_scene(&bytes,None,masks,gifs).is_err());}let (scene,media,inspection)=decode_project_scene(&bytes,None,true,true).unwrap();assert!(scene.requires_media);assert!(media.is_some());let image=scene.draws[0].image as usize;let mask_placeholder=scene.images[scene.draws[0].mask as usize].clone();assert_eq!(mask_placeholder.rgba,[0,0,0,0]);assert!(prepare_project_gpu(1000,&scene).is_err());let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|r|r.set(1000));PROJECT_STATIC.with(|slot|*slot.borrow_mut()=Some((1000,scene)));PROJECT_PREVIEW.store(true,std::sync::atomic::Ordering::Relaxed);PROJECT_ANIMATION.with(|slot|*slot.borrow_mut()=Some(ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:1000,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media}));
    unsafe{test_rust_reset_project_writes()};for window in &windows{assert_ne!(unsafe{host_select(window.id)},0);assert!(window.view.draw().unwrap());}assert_eq!(unsafe{test_rust_project_writes()},0);assert!(!select_canvas_at(windows[0].id,&windows[0].view,400,300));
    PROJECT_ANIMATION.with(|slot|{let mut slot=slot.borrow_mut();let animation=slot.as_mut().unwrap();animation.publish_window_masks_at(&mut windows,0.).unwrap();let payload=animation.window_gpu.as_ref().unwrap();assert_eq!(&payload.images()[image].rgba[..4],&[255,0,0,255]);assert_eq!(payload.views().len(),2);for view in payload.views(){assert_eq!(view.masks.len(),1);assert!(!Rc::ptr_eq(&view.masks[0].image,&mask_placeholder));}animation.publish_window_masks_at(&mut windows,150.).unwrap();assert_eq!(&animation.window_gpu.as_ref().unwrap().images()[image].rgba[..4],&[0,0,255,255]);});
    let id=unsafe{test_rust_host_add()};assert_ne!(id,0);assert_eq!(unsafe{test_rust_expect_extra_window(id)},1);let mut new=WindowView::new(id,field);new.view.fixture_mode=true;new.view.fixture_scale.set(Some(1.5));windows.push(new);
    PROJECT_ANIMATION.with(|slot|{let mut slot=slot.borrow_mut();let animation=slot.as_mut().unwrap();animation.publish_window_masks_at(&mut windows,151.).unwrap();let payload=animation.window_gpu.as_ref().unwrap();assert_eq!(payload.views().len(),3);assert_eq!(&payload.images()[image].rgba[..4],&[0,0,255,255]);});assert_eq!(unsafe{test_rust_active_valid()},1);
    unsafe{test_rust_commit_fail(1)};PROJECT_ANIMATION.with(|slot|{let mut slot=slot.borrow_mut();let animation=slot.as_mut().unwrap();assert!(animation.publish_window_masks_at(&mut windows,400.).is_err());assert_eq!(&animation.window_gpu.as_ref().unwrap().images()[image].rgba[..4],&[0,0,255,255]);assert!(!animation.media.as_ref().unwrap().prepare(400.).unwrap().updates().is_empty());animation.disable_window_masks("injected");});unsafe{test_rust_commit_fail(0)};assert_eq!(unsafe{test_rust_active_count()},0);
    for window in &windows{assert_ne!(unsafe{host_select(window.id)},0);assert!(window.view.draw().unwrap());}assert_eq!(unsafe{test_rust_project_writes()},0);assert!(!select_canvas_at(windows[0].id,&windows[0].view,400,300));
    unsafe{host_forget_project_gpu()};PROJECT_ANIMATION.with(|slot|*slot.borrow_mut()=None);PROJECT_STATIC.with(|slot|*slot.borrow_mut()=None);PROJECT_PREVIEW.store(false,std::sync::atomic::Ordering::Relaxed);assert_eq!(raw["objects"][0]["id"],"gif_test");
}

#[test]
fn incomplete_frame_mask_is_rejected_before_fake_gpu_frame_writes(){
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;assert_eq!(unsafe{test_rust_panel_spans()},1);let id=unsafe{test_rust_selected_id()};let mut window=WindowView::new(id,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));window.view.fixture_mode=true;
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["mask"]=serde_json::json!({"kind":"points","points":[{"x":0,"y":0},{"x":20,"y":0},{"x":0,"y":20}],"feather":0});raw["objects"]=serde_json::json!([object]);raw["canvas"]=serde_json::json!({"width":100,"height":100});let inspection=native_window_rig_demo::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();assert_eq!(frame.masks.len(),1);
    PROJECT_STATIC.with(|slot|*slot.borrow_mut()=Some((777,scene)));PROJECT_PREVIEW.store(true,std::sync::atomic::Ordering::Relaxed);PROJECT_ANIMATION.with(|slot|*slot.borrow_mut()=Some(ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:777,project_path:std::path::PathBuf::new(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None}));
    let saved=PROJECT_ANIMATION.with(|slot|std::mem::take(&mut slot.borrow_mut().as_mut().unwrap().frame.masks));unsafe{test_rust_reset_project_writes()};let error=window.view.draw().unwrap_err();assert!(error.contains("incomplete frame mask"),"{error}");assert_eq!(unsafe{test_rust_project_writes()},0);
    PROJECT_ANIMATION.with(|slot|slot.borrow_mut().as_mut().unwrap().frame.masks=saved);assert!(window.view.draw().unwrap());assert_eq!(unsafe{test_rust_project_writes()},3);assert!(window.view.draw().unwrap());assert_eq!(unsafe{test_rust_project_writes()},6);
    unsafe{host_forget_project_gpu()};PROJECT_ANIMATION.with(|slot|*slot.borrow_mut()=None);PROJECT_STATIC.with(|slot|*slot.borrow_mut()=None);PROJECT_PREVIEW.store(false,std::sync::atomic::Ordering::Relaxed);
}

#[test]
fn ordinary_text_block_handles_clipboard_without_inspector_focus(){
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;let id=unsafe{test_rust_selected_id()};
    let field=Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new("Привет")));
    let mut view=WindowView::new(id,field.clone());view.view.active_tab=Some(101);field.borrow_mut().focus();
    let event=|kind|{let mut e=Event::default();e.window_id=id;e.kind=kind;e};
    assert!(view.view.event(&event(29)));assert!(view.view.event(&event(34)));
    let mut data=[0u8;128];let n=unsafe{host_clipboard_get(data.as_mut_ptr() as *mut i8,128)};assert_eq!(std::str::from_utf8(&data[..n as usize]).unwrap(),"Привет");
    field.borrow_mut().commit("replacement");assert!(view.view.event(&event(32)));assert_eq!(field.borrow().text(),"Привет");
    assert!(view.view.event(&event(33)));assert_eq!(field.borrow().text(),"replacement");
    assert!(view.view.event(&event(29)));assert!(view.view.event(&event(35)));assert_eq!(field.borrow().text(),"Привет");
    field.borrow_mut().select_all();field.borrow_mut().preedit("я",0,0);assert!(view.view.event(&event(35)));assert_eq!(field.borrow().text(),"Привет");assert!(field.borrow().composition().is_some());
}

#[test]
fn ordinary_field_wrap_uses_one_geometry_for_paint_events_and_tabs(){
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;assert_eq!(unsafe{test_rust_panel_spans()},1);let id=unsafe{test_rust_selected_id()};
    let value="abcdefghijёж🙂".repeat(12);let field=Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(&value)));
    let mut window=WindowView::new(id,field.clone());window.view.width=400;window.view.height=400;window.view.ratio=0.25;window.view.active_tab=Some(101);window.view.tabs=vec![101];field.borrow_mut().focus();
    let plan=window.view.field_plan().unwrap();assert_eq!(plan.lines.len(),4);assert!(plan.first_line>0);assert_eq!(plan.height,104.);assert_eq!(window.view.tab_y(),120.);
    let (layout,_)=window.view.layout();assert_eq!(layout.clip(layout.len()-3).unwrap().height,104.);assert_eq!(project_panel_bounds(&window.view).y,154.);
    let expected=plan.layout.lines[plan.first_line].start;let mut down=Event::default();down.kind=3;down.window_id=id;down.x=12;down.y=13;assert!(window.view.event(&down));assert_eq!(field.borrow().caret(),expected);
    let mut up=Event::default();up.kind=5;up.window_id=id;up.x=12;up.y=13;assert!(window.view.event(&up));
    let mut next=Event::default();next.kind=31;next.shift=1;next.window_id=id;assert!(window.view.event(&next));assert!(field.borrow().selected_text().is_some());
    let current=window.view.field_plan().unwrap();assert!(!current.selection.is_empty());assert!(!window.view.field_decorations(&window.view.layout().0).is_empty());
    assert!(window.view.draw().unwrap());assert!(unsafe{test_rust_text_lines()}>=2);let uploads=unsafe{test_rust_text_uploads()};let measured=unsafe{host_test_measure_count()};let raster=unsafe{host_test_raster_count()};assert!(window.view.draw().unwrap());assert_eq!(unsafe{test_rust_text_uploads()},uploads);assert_eq!(unsafe{host_test_measure_count()},measured);assert_eq!(unsafe{host_test_raster_count()},raster);
    field.borrow_mut().preedit("я",0,0);let during=window.view.field_plan().unwrap();assert!(!during.selection.is_empty());let old=field.borrow().caret();assert!(window.view.event(&next));assert_eq!(field.borrow().caret(),old);field.borrow_mut().preedit("",0,0);
    assert_eq!(field.borrow().text(),value);let y=window.view.tab_y() as i32;assert!(tab_target(std::slice::from_ref(&window),id,12,y).is_some());assert!(tab_target(std::slice::from_ref(&window),id,12,48).is_none());
    window.view.height=64;let short=window.view.field_plan().unwrap();assert_eq!(short.lines.len(),1);assert_eq!(short.height,32.);let caret=window.view.layout().0.clip(window.view.layout().0.len()-1).unwrap();assert!(caret.y+caret.height<=40.);
    window.view.width=20000;window.view.height=400;window.view.ratio=1.;assert_eq!(window.view.field_width(),4096.);assert_eq!(window.view.field_plan().unwrap().content_width,4088.);
}

#[test]
fn opt_in_inspector_routes_real_dispatch_and_draws_with_fake_gpu(){
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;assert_eq!(unsafe{test_rust_panel_spans()},1);
    let id=unsafe{test_rust_selected_id()};let old=std::env::var_os("NATIVE_INSPECTOR_EXPERIMENT");std::env::set_var("NATIVE_INSPECTOR_EXPERIMENT","1");
    let mut w=WindowView::new(id,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));w.view.fixture_mode=true;
    let mut windows=vec![w];let mut workspace=Workspace::default();workspace.add_group(group(id)).unwrap();for tab in [101,102,103]{workspace.add_tab(group(id),tab).unwrap();}sync_tabs(&mut windows,&workspace);
    if let Some(old)=old{std::env::set_var("NATIVE_INSPECTOR_EXPERIMENT",old)}else{std::env::remove_var("NATIVE_INSPECTOR_EXPERIMENT")};
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut object=raw["objects"][0].clone();object.as_object_mut().unwrap().remove("artMesh");object["base"]["x"]=0.into();object["script"]="y = time".into();object["baseBindings"]=serde_json::json!({});raw["objects"]=serde_json::json!([object]);raw["modules"]=serde_json::json!([{"type":"mouse","name":"cursor","enabled":true,"config":{}},{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":-1,"max":1,"step":0.25}},{"type":"manual","name":"toggle","enabled":true,"config":{"mode":"flag"}},{"type":"manual","name":"mode","enabled":true,"config":{"mode":"enum","states":[{"name":"idle"},{"name":"walk"}]}}]);raw["globals"]="global_move = 10 + time".into();
    let bytes=serde_json::to_vec(&raw).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection(&inspection).unwrap());
    let copy_root=std::env::temp_dir().join(format!("yappy-dispatch-copy-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir(&copy_root).unwrap();let source_path=copy_root.join("source.yappy.json");std::fs::write(&source_path,&bytes).unwrap();
    let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));let frame=playback.prepare(0.,Default::default()).unwrap();
    PROJECT_REVISION.with(|r|r.set(71));PROJECT_STATIC.with(|s|*s.borrow_mut()=Some((71,scene)));PROJECT_PREVIEW.store(true,std::sync::atomic::Ordering::Relaxed);
    PROJECT_ANIMATION.with(|s|*s.borrow_mut()=Some(ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:71,project_path:source_path.clone(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None}));
    assert!(windows[0].view.draw().unwrap());
    let (panel,_)=project_list(&windows[0].view).unwrap();let full=project_panel_bounds(&windows[0].view);let viewport=inspector_surface_plan::viewport(full,panel,rect(0.,0.,800.,600.)).unwrap();
    let mouse=|kind|{let mut e=Event::default();e.window_id=id;e.kind=kind;e.x=(viewport.x+10.) as i32;e.y=(viewport.y+20.) as i32;e};
    assert!(dispatch(&mut windows,&mut workspace,id,&mouse(3)));assert!(dispatch(&mut windows,&mut workspace,id,&mouse(5)));
    assert!(windows[0].view.inspector.borrow().as_ref().unwrap().active());assert!(windows[0].view.draw().unwrap());
    let key=|kind,text:&str|{let mut e=Event::default();e.window_id=id;e.kind=kind;e.text[..text.len()].copy_from_slice(text.as_bytes());e};
    MANUAL_SELECTION.with(|s|*s.borrow_mut()=None);
    // Manual hotkeys never mutate runtime inputs during an active field edit.
    assert!(dispatch(&mut windows,&mut workspace,id,&key(40,"")));assert!(dispatch(&mut windows,&mut workspace,id,&key(41,"")));MANUAL_SELECTION.with(|s|assert!(s.borrow().is_none()));
    assert!(dispatch(&mut windows,&mut workspace,id,&key(45,"")));assert!(!windows[0].view.manual_panel);assert!(windows[0].view.inspector.borrow().as_ref().unwrap().active());
    PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().playback.manual_controls()[0].value,-1.));
    let target=copy_root.join("new-copy");let target_text=std::ffi::CString::new(target.to_str().unwrap()).unwrap();unsafe{test_copy_dialog(target_text.as_ptr())};std::env::set_var("NATIVE_INSPECTOR_EXPERIMENT","1");
    assert!(dispatch(&mut windows,&mut workspace,id,&key(36,"")));assert_eq!(unsafe{test_copy_last_failed()},1);assert!(!target.exists());
    // Even an active edit with an unchanged draft must not disappear silently.
    unsafe{test_discard_choice(0)};assert!(dispatch(&mut windows,&mut workspace,id,&key(18,"")));assert_eq!(unsafe{test_discard_count()},1);assert!(windows[0].view.inspector.borrow().as_ref().unwrap().active());
    assert_eq!(unsafe{test_rust_queue_duplicate_close()},1);assert!(dispatch(&mut windows,&mut workspace,id,&key(1,"")));assert_eq!(unsafe{test_discard_count()},2);assert_eq!(unsafe{test_rust_close_queue_filtered()},1);assert!(windows[0].view.inspector.borrow().as_ref().unwrap().active());
    // An independent later close attempt still prompts; there is no timeout.
    assert!(dispatch(&mut windows,&mut workspace,id,&key(1,"")));assert_eq!(unsafe{test_discard_count()},3);
    // Invalid input must stay visible and editable without changing the draft.
    assert!(dispatch(&mut windows,&mut workspace,id,&key(29,"")));assert!(dispatch(&mut windows,&mut workspace,id,&key(10,"1 +")));assert!(dispatch(&mut windows,&mut workspace,id,&key(25,"")));
    {let inspector=windows[0].view.inspector.borrow();let inspector=inspector.as_ref().unwrap();assert!(inspector.active());assert!(inspector.has_error());assert_eq!(inspector.active_text_for_test(),Some(("1 +",false)));}
    PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw(),&raw));
    // Suspend on focus loss/minimize: committed text survives, IME preedit is
    // cancelled, and mouse leave does not discard the editor either.
    assert!(dispatch(&mut windows,&mut workspace,id,&key(11,"preedit")));{let inspector=windows[0].view.inspector.borrow();assert_eq!(inspector.as_ref().unwrap().active_text_for_test(),Some(("1 +",true)));}
    for kind in [6,37,38,7,37] {assert!(dispatch(&mut windows,&mut workspace,id,&key(kind,"")));let inspector=windows[0].view.inspector.borrow();assert_eq!(inspector.as_ref().unwrap().active_text_for_test(),Some(("1 +",false)));}
    for (which,kind) in [(0,6),(1,37),(2,38)] {assert_eq!(unsafe{test_rust_push_focus_event(which)},1);let mut found=None;for _ in 0..100 {let mut e=Event::default();if unsafe{host_event(&mut e,100)}!=0 && e.kind==kind && e.window_id==id {found=Some(e);break;}}assert!(dispatch(&mut windows,&mut workspace,id,&found.expect("focus event")));let inspector=windows[0].view.inspector.borrow();assert_eq!(inspector.as_ref().unwrap().active_text_for_test(),Some(("1 +",false)));}
    // A second window cannot silently replace the selected project object or
    // start another edit while the first window owns uncommitted text.
    let other=unsafe{test_rust_host_add()};assert_ne!(other,0);let mut other_window=WindowView::new(other,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));other_window.view.fixture_mode=true;windows.push(other_window);workspace.add_group(group(other)).unwrap();
    let bounds=project_panel_bounds(&windows[1].view);let mut click=Event::default();click.window_id=other;click.kind=3;click.x=(bounds.x+5.) as i32;click.y=(bounds.y+5.) as i32;assert!(dispatch(&mut windows,&mut workspace,id,&click));
    let mut arrow=Event::default();arrow.window_id=other;arrow.kind=31;assert!(dispatch(&mut windows,&mut workspace,id,&arrow));
    {let inspector=windows[0].view.inspector.borrow();assert_eq!(inspector.as_ref().unwrap().active_text_for_test(),Some(("1 +",false)));}
    {let inspector=windows[1].view.inspector.borrow();assert!(inspector.as_ref().unwrap().has_error());}
    assert!(dispatch(&mut windows,&mut workspace,id,&key(29,"")));assert!(dispatch(&mut windows,&mut workspace,id,&key(10,"123")));
    {let inspector=windows[0].view.inspector.borrow();assert!(!inspector.as_ref().unwrap().has_error());}
    assert!(dispatch(&mut windows,&mut workspace,id,&key(32,"")));assert!(dispatch(&mut windows,&mut workspace,id,&key(33,"")));
    // SDL shortcut translation, clipboard round trip, and replacement of the
    // selected scalar without truncating to SDL's 32-byte text event buffer.
    assert!(dispatch(&mut windows,&mut workspace,id,&key(29,"")));
    for (paste,expected) in [(0,34),(1,35)] {
        assert_eq!(unsafe{test_rust_push_inspector_clipboard(paste)},1);
        let mut found=None;for _ in 0..100 {let mut e=Event::default();if unsafe{host_event(&mut e,100)}!=0 && e.kind==expected {found=Some(e);break;}}
        assert!(dispatch(&mut windows,&mut workspace,id,&found.expect("clipboard SDL event")));
    }
    let mut clipboard=[0u8;513];let len=unsafe{host_clipboard_get(clipboard.as_mut_ptr() as *mut i8,513)};
    assert_eq!(&clipboard[..len as usize],b"123");
    let at_start=|kind|{let mut e=mouse(kind);e.x=(viewport.x+5.) as i32;e};
    assert!(dispatch(&mut windows,&mut workspace,id,&at_start(3)));assert!(dispatch(&mut windows,&mut workspace,id,&at_start(5)));
    assert!(dispatch(&mut windows,&mut workspace,id,&key(10,"9")));assert!(dispatch(&mut windows,&mut workspace,id,&key(25,"")));
    assert!(!windows[0].view.inspector.borrow().as_ref().unwrap().active());
    PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],9123.));
    assert_eq!(raw["objects"][0]["base"]["x"],0);assert_eq!(unsafe{test_rust_commit_count()},1);assert!(windows[0].view.draw().unwrap());
    // SDL translation plus shared runtime manual control. It must not touch the
    // authored draft or add project undo entries.
    let pump_manual=|which,shift,repeat,kind|{assert_ne!(unsafe{host_select(id)},0);let ctrl=i32::from(matches!(kind,40|43|44));assert_eq!(unsafe{test_rust_push_manual_key(which,shift,ctrl,repeat)},1);for _ in 0..100 {let mut e=Event::default();if unsafe{host_event(&mut e,100)}!=0 && e.kind==kind && e.window_id==id{return e;}}panic!("missing manual SDL event")};
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(0,0,0,40)));assert!(manual_status().unwrap().contains("manual = -1"));
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(1,0,0,41)));assert!(manual_status().unwrap().contains("manual = -0.75"));
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(1,1,1,41)));assert!(manual_status().unwrap().contains("manual = 1"));
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(2,0,0,42)));assert!(manual_status().unwrap().contains("manual = 0.75"));
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(2,1,0,43)));assert!(manual_status().unwrap().contains("manual = -1"));
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(0,0,0,40)));assert!(manual_status().unwrap().contains("toggle = 0"));
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(1,0,0,41)));assert!(manual_status().unwrap().contains("toggle = 1"));
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(0,0,0,40)));assert!(manual_status().unwrap().contains("mode = 0 (idle)"));
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(1,0,0,41)));assert!(manual_status().unwrap().contains("mode = 1 (walk)"));
    assert!(dispatch(&mut windows,&mut workspace,id,&pump_manual(2,0,0,44)));assert!(manual_status().unwrap().contains("toggle = 1"));
    PROJECT_ANIMATION.with(|s|s.borrow_mut().as_mut().unwrap().costs.record(native_window_rig_demo::playback_diagnostics::FrameCost::default(),1.));
    let status=project_status();assert!(status.contains("Маски legacy-пути"));assert!(status.contains("Подготовка оконных масок и GPU здесь не измеряется"));for expected in ["Ручные входы: доступны 3", "manual: число", "toggle: флаг", "mode: состояние 1: walk", "не сохраняются", "toggle = 1"] {assert!(status.contains(expected),"missing {expected}: {status}");}
    // Non-modal panel: SDL shortcut, paint and actual down/up routing. It
    // modifies playback only; cancellation and a stale press never apply.
    assert_ne!(unsafe{host_select(id)},0);assert_eq!(unsafe{test_rust_push_manual_panel()},1);let mut open=None;for _ in 0..100 {let mut e=Event::default();if unsafe{host_event(&mut e,100)}!=0 && e.kind==45 && e.window_id==id{open=Some(e);break;}}
    assert!(dispatch(&mut windows,&mut workspace,id,&open.expect("Ctrl+M")));assert!(windows[0].view.manual_panel);assert!(windows[0].view.draw().unwrap());
    let bounds=manual_panel_bounds(&windows[0].view);let panel_mouse=|kind,x:f32,y:f32|{let mut e=Event::default();e.window_id=id;e.kind=kind;e.x=x as i32;e.y=y as i32;e};
    // First row is numeric manual: increase from -1 by its 0.25 step.
    let up_x=bounds.x+bounds.width-48.;let row_y=bounds.y+45.;
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,up_x,row_y)));assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,up_x,row_y)));assert!(manual_status().unwrap().contains("manual = -0.75"));
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,up_x,row_y)));assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,bounds.x+5.,row_y)));assert!(manual_status().unwrap().contains("manual = -0.75"));
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,up_x,row_y)));PROJECT_ANIMATION.with(|s|s.borrow_mut().as_mut().unwrap().playback.set_manual("manual",0.).unwrap());assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,up_x,row_y)));assert!(manual_status().unwrap().contains("manual = 0"));
    let reset_x=bounds.x+bounds.width-16.;assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,reset_x,row_y)));assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,reset_x,row_y)));assert!(manual_status().unwrap().contains("manual = -1"));
    // A focus loss cancels a held button, including when the pointer returns.
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,up_x,row_y)));assert!(dispatch(&mut windows,&mut workspace,id,&key(6,"")));assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,up_x,row_y)));assert!(manual_status().unwrap().contains("manual = -1"));
    // Numeric slider publishes live during capture, clamps outside the track,
    // cancels on focus loss or external changes and never edits the draft.
    let controls=PROJECT_ANIMATION.with(|s|s.borrow().as_ref().unwrap().playback.manual_controls());let panel=manual_panel::Panel::new(bounds,controls.len(),windows[0].view.manual_scroll.get()).unwrap();let track=panel.slider_rect(&controls,"manual").unwrap();let sy=track.y+7.;let mid=track.x+track.width*0.5;
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,mid,sy)));assert!(manual_status().unwrap().contains("manual = 0"));
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(4,track.x+track.width+80.,sy)));assert!(manual_status().unwrap().contains("manual = 1"));
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,track.x-80.,sy)));assert!(manual_status().unwrap().contains("manual = -1"));
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,mid,sy)));assert!(dispatch(&mut windows,&mut workspace,id,&key(6,"")));assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,track.x+track.width+80.,sy)));assert!(manual_status().unwrap().contains("manual = 0"));
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,mid,sy)));PROJECT_ANIMATION.with(|s|s.borrow_mut().as_mut().unwrap().playback.set_manual("manual",0.25).unwrap());assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(4,track.x+track.width+80.,sy)));assert!(manual_status().unwrap().contains("manual = 0.25"));assert!(windows[0].view.manual_press.is_none());
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,reset_x,row_y)));assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,reset_x,row_y)));assert!(manual_status().unwrap().contains("manual = -1"));
    // Mouse buttons support the discrete flag and enum modes as well.
    let flag_y=row_y+52.;let mode_y=row_y+104.;
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,up_x,flag_y)));assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,up_x,flag_y)));assert!(manual_status().unwrap().contains("toggle = 1"));
    let down_x=bounds.x+bounds.width-80.;assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,down_x,mode_y)));assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,down_x,mode_y)));assert!(manual_status().unwrap().contains("mode = 0 (idle)"));
    assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(3,reset_x,flag_y)));assert!(dispatch(&mut windows,&mut workspace,id,&panel_mouse(5,reset_x,flag_y)));assert!(manual_status().unwrap().contains("toggle = 0"));

    assert!(dispatch(&mut windows,&mut workspace,id,&key(45,"")));assert!(!windows[0].view.manual_panel);assert!(windows[0].view.draw().unwrap());

    // Reserved user keys must not trigger any native manual-control command.
    for which in [3,4] {assert_ne!(unsafe{host_select(id)},0);assert_eq!(unsafe{test_rust_push_manual_key(which,0,0,0)},1);let mut found=false;for _ in 0..100 {let mut event=Event::default();if unsafe{host_event(&mut event,100)}!=0 && event.window_id==id && event.kind==0 {assert!(dispatch(&mut windows,&mut workspace,id,&event));found=true;break;}}assert!(found);assert!(manual_status().unwrap().contains("toggle = 0"));}
    PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],9123.));assert_eq!(unsafe{test_rust_commit_count()},1);
    // Whole event route with mocked dialog and SDL dummy/fake GPU: the real
    // save dialog and actual GUI still require a manual Windows test.
    assert!(dispatch(&mut windows,&mut workspace,id,&key(36,"")));assert_eq!(unsafe{test_copy_last_failed()},0);assert!(unsafe{test_copy_notice_count()}>=3);
    let copied:serde_json::Value=serde_json::from_slice(&std::fs::read(target.join("copy.yappy.json")).unwrap()).unwrap();assert_eq!(copied["objects"][0]["base"]["x"],9123.);assert_eq!(std::fs::read(&source_path).unwrap(),bytes);
    assert!(dispatch(&mut windows,&mut workspace,id,&key(36,"")));assert_eq!(unsafe{test_copy_last_failed()},1);assert_eq!(std::fs::read(&source_path).unwrap(),bytes);
    // Translate real SDL Ctrl+Z, then exercise project redo and the guard
    // preventing global undo while a text edit is active.
    assert_eq!(unsafe{test_rust_push_inspector_history(0,0)},1);
    let mut undo=None;for _ in 0..100 {let mut e=Event::default();if unsafe{host_event(&mut e,100)}!=0 && e.kind==32 {undo=Some(e);break;}}
    assert!(dispatch(&mut windows,&mut workspace,id,&undo.expect("SDL Ctrl+Z")));
    PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw(),&raw));
    assert!(dispatch(&mut windows,&mut workspace,id,&key(33,"")));
    PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],9123.));
    assert!(dispatch(&mut windows,&mut workspace,id,&mouse(3)));assert!(dispatch(&mut windows,&mut workspace,id,&mouse(5)));
    assert!(dispatch(&mut windows,&mut workspace,id,&key(32,"")));assert!(windows[0].view.inspector.borrow().as_ref().unwrap().active());
    assert!(dispatch(&mut windows,&mut workspace,id,&key(26,"")));assert_eq!(unsafe{test_rust_commit_count()},3);
    // Drive the popup search and choose a project-provided mouse source. Since
    // this fake host has no OS mouse hook, the real publication guard rejects
    // it and the already-published numeric value remains unchanged.
    assert!(dispatch(&mut windows,&mut workspace,id,&mouse(3)));assert!(dispatch(&mut windows,&mut workspace,id,&mouse(5)));
    let win=rect(0.,0.,800.,600.);
    let frame=PROJECT_ANIMATION.with(|s|windows[0].view.inspector.borrow().as_ref().unwrap().frame(s.borrow().as_ref().unwrap(),viewport,win).unwrap());
    let popup=frame.layout.popup.unwrap();let click_at=|kind,x:f32,y:f32|{let mut e=mouse(kind);e.x=(x+1.) as i32;e.y=(y+1.) as i32;e};
    assert!(dispatch(&mut windows,&mut workspace,id,&click_at(3,popup.search.x,popup.search.y)));assert!(dispatch(&mut windows,&mut workspace,id,&click_at(5,popup.search.x,popup.search.y)));
    let source=std::ffi::CString::new("cursor.x").unwrap();assert_eq!(unsafe{host_clipboard_set(source.as_ptr())},1);
    assert!(dispatch(&mut windows,&mut workspace,id,&key(35,"")));
    // Search Enter failure restores the selected source in the field, rather
    // than discarding it or leaving focus trapped in a closed popup.
    assert!(dispatch(&mut windows,&mut workspace,id,&key(25,"")));{let inspector=windows[0].view.inspector.borrow();assert_eq!(inspector.as_ref().unwrap().active_text_for_test(),Some(("cursor.x",false)));}
    assert!(dispatch(&mut windows,&mut workspace,id,&key(26,"")));assert!(dispatch(&mut windows,&mut workspace,id,&mouse(3)));assert!(dispatch(&mut windows,&mut workspace,id,&mouse(5)));
    let frame=PROJECT_ANIMATION.with(|s|windows[0].view.inspector.borrow().as_ref().unwrap().frame(s.borrow().as_ref().unwrap(),viewport,win).unwrap());let popup=frame.layout.popup.unwrap();
    assert!(dispatch(&mut windows,&mut workspace,id,&click_at(3,popup.search.x,popup.search.y)));assert!(dispatch(&mut windows,&mut workspace,id,&click_at(5,popup.search.x,popup.search.y)));assert!(dispatch(&mut windows,&mut workspace,id,&key(35,"")));
    let frame=PROJECT_ANIMATION.with(|s|windows[0].view.inspector.borrow().as_ref().unwrap().frame(s.borrow().as_ref().unwrap(),viewport,win).unwrap());
    let row=frame.layout.popup.unwrap().rows[0];assert!(dispatch(&mut windows,&mut workspace,id,&click_at(3,row.bounds.x,row.bounds.y)));assert!(dispatch(&mut windows,&mut workspace,id,&click_at(5,row.bounds.x,row.bounds.y)));
    {let inspector=windows[0].view.inspector.borrow();assert_eq!(inspector.as_ref().unwrap().active_text_for_test(),Some(("cursor.x",false)));}assert_eq!(unsafe{test_rust_commit_count()},3);
    assert!(dispatch(&mut windows,&mut workspace,id,&key(26,"")));assert!(!windows[0].view.inspector.borrow().as_ref().unwrap().active());
    PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],9123.));
    // Real UI dispatch and fake GPU handoff for a global binding, including
    // project undo/redo. This is synthetic, not a real project/GPU test.
    assert!(dispatch(&mut windows,&mut workspace,id,&mouse(3)));assert!(dispatch(&mut windows,&mut workspace,id,&mouse(5)));
    assert!(dispatch(&mut windows,&mut workspace,id,&key(29,"")));assert!(dispatch(&mut windows,&mut workspace,id,&key(10,"global_move")));assert!(dispatch(&mut windows,&mut workspace,id,&key(25,"")));
    PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw()["objects"][0]["baseBindings"]["x"],"global_move"));assert_eq!(unsafe{test_rust_commit_count()},4);
    assert!(dispatch(&mut windows,&mut workspace,id,&key(32,"")));PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw()["objects"][0]["base"]["x"],9123.));
    assert!(dispatch(&mut windows,&mut workspace,id,&key(33,"")));PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw()["objects"][0]["baseBindings"]["x"],"global_move"));assert_eq!(unsafe{test_rust_commit_count()},6);
    let bound_target=copy_root.join("bound-copy");let bound_text=std::ffi::CString::new(bound_target.to_str().unwrap()).unwrap();unsafe{test_copy_dialog(bound_text.as_ptr())};assert!(dispatch(&mut windows,&mut workspace,id,&key(36,"")));assert_eq!(unsafe{test_copy_last_failed()},0);
    let bound_copy:serde_json::Value=serde_json::from_slice(&std::fs::read(bound_target.join("copy.yappy.json")).unwrap()).unwrap();assert_eq!(bound_copy["objects"][0]["baseBindings"]["x"],"global_move");assert_eq!(std::fs::read(&source_path).unwrap(),bytes);
    // Formula requires explicit native-only confirmation. Cancellation cannot
    // create files; acceptance can be reopened by native playback, not WebView.
    assert!(dispatch(&mut windows,&mut workspace,id,&mouse(3)));assert!(dispatch(&mut windows,&mut workspace,id,&mouse(5)));assert!(dispatch(&mut windows,&mut workspace,id,&key(29,"")));assert!(dispatch(&mut windows,&mut workspace,id,&key(10,"global_move*2")));assert!(dispatch(&mut windows,&mut workspace,id,&key(25,"")));
    PROJECT_ANIMATION.with(|s|assert_eq!(s.borrow().as_ref().unwrap().editor_draft.as_ref().unwrap().raw()["objects"][0]["baseBindings"]["x"],"global_move*2"));
    let native_target=copy_root.join("native-copy");let native_text=std::ffi::CString::new(native_target.to_str().unwrap()).unwrap();unsafe{test_copy_dialog(native_text.as_ptr());test_copy_native_choice(0)};assert!(dispatch(&mut windows,&mut workspace,id,&key(36,"")));assert!(!native_target.exists());
    unsafe{test_copy_native_choice(1)};assert!(dispatch(&mut windows,&mut workspace,id,&key(36,"")));assert_eq!(unsafe{test_copy_last_failed()},0);let native_path=native_target.join("copy.yappy.json");let native=native_window_rig_demo::project_inspect::inspect_file(&native_path).unwrap();assert_eq!(native.raw()["version"],native_window_rig_demo::draft_export::NATIVE_COPY_VERSION);assert_eq!(native.raw()["objects"][0]["baseBindings"]["x"],"global_move*2");
    let scene=Rc::new(native_window_rig_demo::static_project::from_inspection_at(&native,Some(&native_path)).unwrap());let mut reopened=ProjectPlayback::new(scene,native).unwrap();assert!(reopened.prepare(0.,Default::default()).is_ok());assert_eq!(std::fs::read(&source_path).unwrap(),bytes);
    // Deleting the produced file does not switch the open source. An existing
    // destination folder still cannot be reused; a fresh folder succeeds.
    std::fs::remove_file(&native_path).unwrap();assert!(dispatch(&mut windows,&mut workspace,id,&key(36,"")));assert_eq!(unsafe{test_copy_last_failed()},1);
    let fresh=copy_root.join("native-again");let fresh_text=std::ffi::CString::new(fresh.to_str().unwrap()).unwrap();unsafe{test_copy_dialog(fresh_text.as_ptr())};assert!(dispatch(&mut windows,&mut workspace,id,&key(36,"")));assert_eq!(unsafe{test_copy_last_failed()},0);
    assert_eq!(native_window_rig_demo::project_inspect::inspect_file(&fresh.join("copy.yappy.json")).unwrap().raw()["objects"][0]["baseBindings"]["x"],"global_move*2");assert_eq!(std::fs::read(&source_path).unwrap(),bytes);
    // Closing a secondary window must ask before discarding its own active
    // field, without dropping the shared project or existing copies.
    let (list,_)=project_list(&windows[1].view).unwrap();let full=project_panel_bounds(&windows[1].view);let second_viewport=inspector_surface_plan::viewport(full,list,rect(0.,0.,800.,600.)).unwrap();
    let mut down=Event::default();down.window_id=other;down.kind=3;down.x=(second_viewport.x+10.) as i32;down.y=(second_viewport.y+20.) as i32;let mut up=Event::default();up.window_id=other;up.kind=5;up.x=down.x;up.y=down.y;
    assert!(dispatch(&mut windows,&mut workspace,id,&down));assert!(dispatch(&mut windows,&mut workspace,id,&up));assert!(windows[1].view.inspector.borrow().as_ref().unwrap().active());
    let mut close=Event::default();close.window_id=other;close.kind=1;unsafe{test_discard_choice(0)};assert!(dispatch(&mut windows,&mut workspace,id,&close));assert_eq!(unsafe{test_discard_count()},1);assert!(windows[1].view.inspector.borrow().as_ref().unwrap().active());
    unsafe{test_discard_choice(1)};assert!(dispatch(&mut windows,&mut workspace,id,&close));assert_eq!(unsafe{test_discard_count()},1);assert!(!windows[1].visible);PROJECT_ANIMATION.with(|s|assert!(s.borrow().is_some()));assert!(fresh.join("copy.yappy.json").exists());
    // Creating a copy does not mark the opened source as saved. Cancel retains
    // the session; explicit confirmation discards it without deleting copies.
    unsafe{test_discard_choice(0)};assert!(dispatch(&mut windows,&mut workspace,id,&key(18,"")));assert_eq!(unsafe{test_discard_count()},1);PROJECT_ANIMATION.with(|s|assert!(s.borrow().is_some()));
    unsafe{test_discard_choice(1)};assert!(dispatch(&mut windows,&mut workspace,id,&key(18,"")));assert_eq!(unsafe{test_discard_count()},1);PROJECT_ANIMATION.with(|s|assert!(s.borrow().is_none()));assert!(fresh.join("copy.yappy.json").exists());
    unsafe{host_forget_project_gpu();test_copy_dialog(std::ptr::null())};PROJECT_ANIMATION.with(|s|*s.borrow_mut()=None);PROJECT_STATIC.with(|s|*s.borrow_mut()=None);PROJECT_PREVIEW.store(false,std::sync::atomic::Ordering::Relaxed);std::env::remove_var("NATIVE_INSPECTOR_EXPERIMENT");assert_eq!(std::fs::read(&source_path).unwrap(),bytes);std::fs::remove_dir_all(copy_root).unwrap();
}

#[test]
fn reopened_native_formula_can_be_edited_undone_and_copied_again(){
    use native_window_rig_demo::{draft_export,project_properties::Draft};
    assert_eq!(unsafe{test_rust_host_start()},1);let _host=Host;assert_ne!(unsafe{test_rust_host_add()},0);assert_ne!(unsafe{test_rust_host_add()},0);
    let window=unsafe{test_rust_selected_id()};let owner=WindowView::new(window,Rc::new(std::cell::RefCell::new(native_window_rig_demo::text::TextField::new(""))));
    let root=std::env::temp_dir().join(format!("yappy-reopened-native-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));std::fs::create_dir(&root).unwrap();
    let mut raw:serde_json::Value=serde_json::from_slice(include_bytes!("../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="target".into();sprite["parentId"]=serde_json::Value::Null;sprite["base"]["x"]=0.into();sprite["script"]="x = 0\ny = 0".into();raw["objects"]=serde_json::json!([sprite]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);
    let original=native_window_rig_demo::project_inspect::inspect_reader(serde_json::to_vec(&raw).unwrap().as_slice()).unwrap();let mut first_draft=Draft::new(&raw).unwrap();first_draft.set_binding("target",BindingField::X,"manual.value*20+1").unwrap();let native=draft_export::prepare_native(&original,&first_draft,1).unwrap();
    let source=root.join("source.yappy.json");std::fs::write(&source,native.bytes()).unwrap();let original_bytes=std::fs::read(&source).unwrap();let inspection=native_window_rig_demo::project_inspect::inspect_file(&source).unwrap();let scene=Rc::new(native_window_rig_demo::static_project::from_inspection_at(&inspection,Some(&source)).unwrap());
    let mut playback=ProjectPlayback::new(scene.clone(),inspection).unwrap();assert!(playback.preview_visibility().select_index(0));playback.set_manual("manual",0.5).unwrap();let frame=playback.prepare(0.,Default::default()).unwrap();let initial_x=frame.points[0].x;
    PROJECT_REVISION.with(|r|r.set(501));let mut slot=Some((501,scene));let mut animation=ProjectAnimation{playback,frame,revision:1,autosave:None,started:Instant::now(),running:true,failed:false,microphone:None,trackers:vec![],mouse:None,twitch:None,diagnostic_sample:None,costs:Default::default(),project_revision:501,project_path:source.clone(),host_epoch:Default::default(),catalog_epoch:Default::default(),editor_draft:None,copy_origin:None,selection_history:None,published_gpu:None,window_masks:None,window_gpu:None,window_masks_failed:false,media:None};
    let mut edit=animation.begin_inspector(BindingField::X).unwrap();assert_eq!(edit.edit.text().text(),"manual.value*20+1");edit.edit.text_mut().select_all();edit.edit.text_mut().commit("manual.value*30+1");let stage=animation.stage_inspector_enter(&mut edit).unwrap().unwrap();animation.publish_staged(&stage,&owner,&mut slot).unwrap();assert!((animation.frame.points[0].x-initial_x-5.).abs()<1e-4);
    let undo=animation.stage_history(true).unwrap().unwrap();animation.publish_history(&undo,&owner,&mut slot).unwrap();assert!((animation.frame.points[0].x-initial_x).abs()<1e-4);
    let redo=animation.stage_history(false).unwrap().unwrap();animation.publish_history(&redo,&owner,&mut slot).unwrap();assert!((animation.frame.points[0].x-initial_x-5.).abs()<1e-4);assert!(animation.prepare_copy().is_err());
    // A stopped preview still permits recovering an already committed draft;
    // serialization retains the same source/history/resource preflight.
    animation.failed=true;animation.running=false;let plan=animation.prepare_native_copy().unwrap();animation.failed=false;animation.running=true;let draft=animation.editor_draft.as_ref().unwrap();let copy=plan.create(animation.playback.inspection(),draft,animation.project_revision,&root.join("second-copy")).unwrap();let reopened=native_window_rig_demo::project_inspect::inspect_file(copy.path()).unwrap();assert_eq!(reopened.raw()["objects"][0]["baseBindings"]["x"],"manual.value*30+1");
    let scene=Rc::new(native_window_rig_demo::static_project::from_inspection_at(&reopened,Some(copy.path())).unwrap());let mut again=ProjectPlayback::new(scene,reopened).unwrap();again.set_manual("manual",0.5).unwrap();let frame=again.prepare(0.,Default::default()).unwrap();assert!((frame.points[0].x-animation.frame.points[0].x).abs()<1e-4);assert_eq!(std::fs::read(&source).unwrap(),original_bytes);
    unsafe{host_forget_project_gpu()};drop(animation);std::fs::remove_dir_all(root).unwrap();
}
