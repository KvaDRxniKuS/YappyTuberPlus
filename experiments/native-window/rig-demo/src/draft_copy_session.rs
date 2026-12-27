//! Internal coordinator binding copy preparation to the originally opened
//! project and the current draft. Native-only mode requires explicit opt-in.
use std::{io,path::{Path,PathBuf}};
use crate::{draft_copy_create::{self,CreatedCopy,Failure},draft_export::{self,PreparedDraftCopy},draft_sidecar_snapshot::{self,SnapshotError},project_inspect::{self,Inspection},project_properties::Draft};

#[derive(Debug)]
pub enum CopyError { InvalidRevision,StaleView,Preflight(String),Path(io::ErrorKind),Snapshot(SnapshotError),Write(Failure) }
#[derive(Clone,Copy)] enum Mode {Embedded,Sidecar}
/// Must be constructed from the inspection used at initial open, not from a
/// later edited playback inspection. Stores a snapshot, not a live file handle.
pub struct CopyOrigin {source:PathBuf,inspection:Inspection}
pub struct CopyPlan {source:PathBuf,original:Inspection,candidate:PreparedDraftCopy,revision:u64,mode:Mode}
impl CopyOrigin {
    pub fn new(source:&Path,original:&Inspection)->Self{Self{source:source.to_path_buf(),inspection:original.clone()}}
    /// No writes. The displayed inspection must match the draft exactly; a
    /// different revision, undo/redo or source modification invalidates a plan.
    pub fn prepare(&self,current:&Inspection,draft:&Draft,revision:u64)->Result<CopyPlan,CopyError>{
        self.prepare_format(current,draft,revision,draft_export::CopyFormat::Legacy)
    }
    /// This format is deliberately unreadable by the old WebView. Callers
    /// must obtain explicit user consent before choosing it or writing a copy.
    pub fn prepare_native(&self,current:&Inspection,draft:&Draft,revision:u64)->Result<CopyPlan,CopyError>{
        self.prepare_format(current,draft,revision,draft_export::CopyFormat::NativeExperimental)
    }
    fn prepare_format(&self,current:&Inspection,draft:&Draft,revision:u64,format:draft_export::CopyFormat)->Result<CopyPlan,CopyError>{
        if revision==0{return Err(CopyError::InvalidRevision);}
        if current.raw()!=draft.raw(){return Err(CopyError::StaleView);}
        let candidate=match format {draft_export::CopyFormat::Legacy=>draft_export::prepare(&self.inspection,draft,revision),draft_export::CopyFormat::NativeExperimental=>draft_export::prepare_native(&self.inspection,draft,revision)}.map_err(CopyError::Preflight)?;
        let sidecar=project_inspect::sidecar_dir(&self.source).map_err(|_|CopyError::Path(io::ErrorKind::InvalidInput))?;
        let mode=match std::fs::symlink_metadata(sidecar){Ok(_)=>Mode::Sidecar,Err(e) if e.kind()==io::ErrorKind::NotFound=>Mode::Embedded,Err(e)=>return Err(CopyError::Path(e.kind()))};
        match mode {
            Mode::Embedded=>{draft_sidecar_snapshot::capture_embedded(&self.source,&self.inspection,draft,revision,&candidate).map_err(CopyError::Snapshot)?;},
            Mode::Sidecar=>{draft_sidecar_snapshot::capture(&self.source,&self.inspection,draft,revision,&candidate).map_err(CopyError::Snapshot)?;},
        }
        Ok(CopyPlan{source:self.source.clone(),original:self.inspection.clone(),candidate,revision,mode})
    }
}
impl CopyPlan {
    pub fn format(&self)->draft_export::CopyFormat{self.candidate.format()}
    /// Execute only into an exclusively new directory, rechecking view, draft,
    /// source and resources. This remains experimental; see writer limitations.
    pub fn create(&self,current:&Inspection,draft:&Draft,revision:u64,new_directory:&Path)->Result<CreatedCopy,CopyError>{
        if revision==0{return Err(CopyError::InvalidRevision);}
        if current.raw()!=draft.raw()||!self.candidate.is_current(&self.original,draft,revision)||revision!=self.revision{return Err(CopyError::StaleView);}
        let result=match self.mode {
            Mode::Embedded=>draft_copy_create::create_embedded_copy(&self.source,&self.original,draft,revision,&self.candidate,new_directory),
            Mode::Sidecar=>draft_copy_create::create_sidecar_copy(&self.source,&self.original,draft,revision,&self.candidate,new_directory),
        };result.map_err(CopyError::Write)
    }
}

#[cfg(test)] mod tests {
 use super::*;use serde_json::Value;use std::sync::atomic::{AtomicU64,Ordering};static NEXT:AtomicU64=AtomicU64::new(0);
 fn setup()->(PathBuf,PathBuf,Value,Inspection,Draft){
    let root=std::env::temp_dir().join(format!("yappy-copy-session-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));std::fs::create_dir(&root).unwrap();
    let raw=serde_json::json!({"version":10,"canvas":{"width":1000,"height":600},"objects":[{"id":"a","image":"data:image/png;base64,AA==","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":"x = 0"}]});
    let source=root.join("source.yappy.json");std::fs::write(&source,serde_json::to_vec(&raw).unwrap()).unwrap();let original=project_inspect::inspect_value(raw.clone()).unwrap();let draft=Draft::new(&raw).unwrap();(root,source,raw,original,draft)
 }
 fn inspect(raw:&Value)->Inspection{project_inspect::inspect_value(raw.clone()).unwrap()}
 #[test] fn binds_original_current_history_and_source_before_any_creation(){
    let(root,source,raw,original,mut draft)=setup();let origin=CopyOrigin::new(&source,&original);draft.set("a",crate::project_properties::Field::X,5.).unwrap();let current=inspect(draft.raw());
    assert!(matches!(origin.prepare(&original,&draft,1),Err(CopyError::StaleView)));assert!(matches!(origin.prepare(&current,&draft,0),Err(CopyError::InvalidRevision)));
    let plan=origin.prepare(&current,&draft,1).unwrap();draft.undo().unwrap();draft.redo().unwrap();let stale=root.join("stale");assert!(matches!(plan.create(&current,&draft,1,&stale),Err(CopyError::StaleView)));assert!(!stale.exists());
    let plan=origin.prepare(&current,&draft,2).unwrap();let created=plan.create(&current,&draft,2,&root.join("copy")).unwrap();assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(created.path()).unwrap()).unwrap(),*draft.raw());assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(&source).unwrap()).unwrap(),raw);
    let plan=origin.prepare(&current,&draft,3).unwrap();std::fs::write(&source,b"{}").unwrap();let destination=root.join("changed");assert!(matches!(plan.create(&current,&draft,3,&destination),Err(CopyError::Write(_))));assert!(!destination.exists());std::fs::remove_dir_all(root).unwrap();
 }
 #[test] fn selects_sidecar_and_preserves_even_unreferenced_index_entries(){
    let(root,source,mut raw,_,_)=setup();raw["objects"][0]["image"]="asset:one".into();std::fs::write(&source,serde_json::to_vec(&raw).unwrap()).unwrap();let dir=root.join("source.assets");std::fs::create_dir(&dir).unwrap();
    let index=serde_json::to_vec(&serde_json::json!({"version":1,"assets":[{"id":"one","file":"one.png","name":"one","mime":"image/png","size":3},{"id":"unused","file":"unused.bin","name":"unused","mime":"application/octet-stream","size":2}]})).unwrap();std::fs::write(dir.join("index.json"),&index).unwrap();std::fs::write(dir.join("one.png"),b"abc").unwrap();std::fs::write(dir.join("unused.bin"),b"de").unwrap();
    let original=inspect(&raw);let origin=CopyOrigin::new(&source,&original);let mut draft=Draft::new(&raw).unwrap();draft.set("a",crate::project_properties::Field::X,3.).unwrap();let current=inspect(draft.raw());let plan=origin.prepare(&current,&draft,1).unwrap();let result=plan.create(&current,&draft,1,&root.join("copy")).unwrap();
    assert_eq!(std::fs::read(result.path().parent().unwrap().join("copy.assets/index.json")).unwrap(),index);assert_eq!(std::fs::read(result.path().parent().unwrap().join("copy.assets/unused.bin")).unwrap(),b"de");assert_eq!(std::fs::read(dir.join("one.png")).unwrap(),b"abc");std::fs::remove_dir_all(root).unwrap();
 }
 #[test] fn native_formula_copy_is_explicit_reopens_and_is_reeditable(){
    use std::rc::Rc;
    let(root,source,_,_,_)=setup();let mut raw:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();let mut sprite=raw["objects"][0].clone();sprite.as_object_mut().unwrap().remove("artMesh");sprite["id"]="target".into();sprite["parentId"]=Value::Null;sprite["base"]["x"]=0.into();sprite["script"]="x = 0\ny = 0".into();raw["objects"]=serde_json::json!([sprite]);raw["modules"]=serde_json::json!([{"type":"manual","name":"manual","enabled":true,"config":{"mode":"number","min":0,"max":1}}]);let bytes=serde_json::to_vec(&raw).unwrap();std::fs::write(&source,&bytes).unwrap();
    let original=inspect(&raw);let scene=Rc::new(crate::static_project::from_inspection(&original).unwrap());let mut base=crate::project_playback::ProjectPlayback::new(scene,original.clone()).unwrap();let initial=base.prepare(0.,Default::default()).unwrap();let origin=CopyOrigin::new(&source,&original);let mut draft=Draft::new(&raw).unwrap();draft.set_binding("target",crate::project_properties::BindingField::X,"manual.value*200 + 3").unwrap();let current=inspect(draft.raw());
    assert!(matches!(origin.prepare(&current,&draft,4),Err(CopyError::Preflight(_))));let plan=origin.prepare_native(&current,&draft,4).unwrap();assert_eq!(plan.format(),draft_export::CopyFormat::NativeExperimental);
    let path=root.join("native-copy");let created=plan.create(&current,&draft,4,&path).unwrap();assert_eq!(std::fs::read(&source).unwrap(),bytes);let reopened=project_inspect::inspect_file(created.path()).unwrap();assert_eq!(reopened.raw()["version"],draft_export::NATIVE_COPY_VERSION);assert_eq!(reopened.raw()["objects"][0]["baseBindings"]["x"],"manual.value*200 + 3");
    let scene=Rc::new(crate::static_project::from_inspection_at(&reopened,Some(created.path())).unwrap());let mut live=crate::project_playback::ProjectPlayback::new(scene,reopened.clone()).unwrap();live.set_manual("manual",0.5).unwrap();let frame=live.prepare(0.,Default::default()).unwrap();assert!((frame.points[0].x-initial.points[0].x-103.).abs()<1e-4);
    let origin2=CopyOrigin::new(created.path(),&reopened);let mut again=Draft::new(reopened.raw()).unwrap();again.set_binding("target",crate::project_properties::BindingField::Y,"manual.value*2").unwrap();let display=inspect(again.raw());let next=origin2.prepare_native(&display,&again,5).unwrap();let next_file=next.create(&display,&again,5,&root.join("second-copy")).unwrap();let reread=project_inspect::inspect_file(next_file.path()).unwrap();assert_eq!(reread.raw()["objects"][0]["baseBindings"]["y"],"manual.value*2");assert_eq!(reread.raw()["nativeExperimentalCopy"]["sourceFormat"],9);assert_eq!(std::fs::read(&source).unwrap(),bytes);std::fs::remove_dir_all(root).unwrap();
 }
 #[test] fn rejects_native_formula_without_touching_disk(){
    let(root,source,raw,original,mut draft)=setup();let origin=CopyOrigin::new(&source,&original);draft.set_binding("a",crate::project_properties::BindingField::X,"mouse.x*200").unwrap();let current=inspect(draft.raw());assert!(matches!(origin.prepare(&current,&draft,7),Err(CopyError::Preflight(_))));assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(&source).unwrap()).unwrap(),raw);assert_eq!(std::fs::read_dir(&root).unwrap().count(),1);std::fs::remove_dir_all(root).unwrap();
 }
}
