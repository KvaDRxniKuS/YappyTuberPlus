//! Stage 5 end-to-end check on a COPY of a bundled fixture (the repository copy
//! is never written). Covers: open, play, edit, save, reopen, edit again, and
//! fields outside the native model surviving the cycle. Automatic only; the
//! manual checks on the owner's machine are listed in docs/NATIVE_MVP_ACCEPTANCE.md.
use crate::{draft_copy_session::{CopyError,CopyOrigin},draft_overwrite_save::SaveError,project_inspect,project_playback::ProjectPlayback,project_properties::{Draft,Field},static_project};
use serde_json::{json,Value};
use std::rc::Rc;

fn temp_dir(name:&str)->std::path::PathBuf {
    let dir=std::env::temp_dir().join(format!("yappy-acceptance-{}-{}",std::process::id(),name));
    let _=std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    dir
}

#[test] fn open_play_edit_save_reopen_keeps_unmodelled_fields(){
    let root=temp_dir("flow");
    let mut raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    // Data the native model does not show: must survive open -> save -> reopen.
    raw["acceptanceNote"]=json!({"kept":[1,2,3]});
    raw["objects"][0]["acceptanceTag"]=json!("kept");
    let path=root.join("project.yappy.json");
    std::fs::write(&path,serde_json::to_vec(&raw).unwrap()).unwrap();

    // Open and play one frame.
    let opened=project_inspect::inspect_file(&path).unwrap();
    let scene=Rc::new(static_project::from_inspection_at(&opened,Some(path.as_path())).unwrap());
    let mut playback=ProjectPlayback::new(scene,opened.clone()).unwrap();
    assert!(playback.prepare(0.,Default::default()).is_ok());

    // Edit: move the first object by 25 units along x.
    let base_x=opened.raw()["objects"][0]["base"]["x"].as_f64().unwrap();
    let mut draft=Draft::new(opened.raw()).unwrap();
    draft.set("detail_0",Field::X,base_x+25.).unwrap();
    let current=project_inspect::inspect_value(draft.raw().clone()).unwrap();
    let origin=CopyOrigin::new(&path,&opened);
    let plan=origin.prepare(&current,&draft,1).unwrap();
    plan.overwrite_source(&current,&draft,1).unwrap();
    assert!(!root.join("project.yappy.json.partial").exists());

    // Reopen: the edit is in the file, unknown data is intact, and it plays.
    let reopened=project_inspect::inspect_file(&path).unwrap();
    assert_eq!(reopened.raw()["objects"][0]["base"]["x"].as_f64(),Some(base_x+25.));
    assert_eq!(reopened.raw()["acceptanceNote"],json!({"kept":[1,2,3]}));
    assert_eq!(reopened.raw()["objects"][0]["acceptanceTag"],json!("kept"));
    let reopened_scene=Rc::new(static_project::from_inspection_at(&reopened,Some(path.as_path())).unwrap());
    let mut again=ProjectPlayback::new(reopened_scene,reopened.clone()).unwrap();
    assert!(again.prepare(0.,Default::default()).is_ok());

    // The old plan no longer matches the file: it must refuse, not write old data over new.
    assert!(matches!(plan.overwrite_source(&current,&draft,1),Err(CopyError::Overwrite(SaveError::SourceChanged))));
    assert_eq!(reopened.raw()["objects"][0]["base"]["x"].as_f64(),Some(base_x+25.));

    // Edit again from the reopened project: a second edit keeps the first one.
    let mut draft2=Draft::new(reopened.raw()).unwrap();
    draft2.set("detail_1",Field::X,-7.).unwrap();
    let current2=project_inspect::inspect_value(draft2.raw().clone()).unwrap();
    let origin2=CopyOrigin::new(&path,&reopened);
    origin2.prepare(&current2,&draft2,1).unwrap().overwrite_source(&current2,&draft2,1).unwrap();
    let third=project_inspect::inspect_file(&path).unwrap();
    assert_eq!(third.raw()["objects"][0]["base"]["x"].as_f64(),Some(base_x+25.));
    assert_eq!(third.raw()["objects"][1]["base"]["x"].as_f64(),Some(-7.));
    assert_eq!(third.raw()["acceptanceNote"],json!({"kept":[1,2,3]}));
    std::fs::remove_dir_all(root).unwrap();
}
