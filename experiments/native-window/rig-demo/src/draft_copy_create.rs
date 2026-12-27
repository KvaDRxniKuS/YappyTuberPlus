//! Internal experiment: create a copy inside an exclusively new
//! directory. Not exposed in the UI. Never replaces an existing file; only
//! the newly created staging filename is removed after successful publication.
//! This is not a complete Save As implementation: incomplete staging files
//! can remain on failure, directory metadata is not durably committed, and
//! path traversal is not hardened against concurrent replacement of parents.
use std::{fs,io::{self,Write},path::{Path,PathBuf}};
use crate::{draft_export::PreparedDraftCopy,draft_sidecar_snapshot::{self,SnapshotError},project_inspect::Inspection,project_properties::Draft};

const COPY_NAME:&str="copy.yappy.json";
const STAGE_NAME:&str="copy.yappy.json.partial";
#[derive(Debug,PartialEq,Eq)]
pub enum Reason {Snapshot(SnapshotError),Destination(io::ErrorKind),Write(io::ErrorKind),Publish(io::ErrorKind),Verification,SourceChanged}
#[derive(Debug,PartialEq,Eq)]
pub struct Failure {pub reason:Reason,/// An exclusively created directory may contain incomplete new files; never remove automatically.
    pub created_directory:bool}
pub struct CreatedCopy {path:PathBuf,leftover_staging:Option<PathBuf>}
impl CreatedCopy {pub fn path(&self)->&Path{&self.path} pub fn leftover_staging(&self)->Option<&Path>{self.leftover_staging.as_deref()}}
fn fail(reason:Reason,created_directory:bool)->Failure{Failure{reason,created_directory}}
// Once linked, both names refer to the same data until the staging name is
// removed. A cleanup failure is reported as a successful copy with a warning,
// never as an operation that can safely be retried into the same directory.
fn publish_staged<F:FnOnce(&Path)->io::Result<()>>(stage:&Path,path:&Path,cleanup:F)->Result<CreatedCopy,Failure>{
    fs::hard_link(stage,path).map_err(|e|fail(Reason::Publish(e.kind()),true))?;
    let leftover_staging=if cleanup(stage).is_err(){Some(stage.to_path_buf())}else{None};
    Ok(CreatedCopy{path:path.to_path_buf(),leftover_staging})
}

/// Create only in a previously nonexistent directory. A successful result
/// means the bytes were written, flushed, read back and linked to a previously
/// nonexistent final name. This does NOT establish full WebView compatibility,
/// durable directory metadata, or immunity to path races. Publication requires
/// hard-link support. On failure, inspect the new directory manually; no
/// existing project or resource is intentionally changed.
pub fn create_embedded_copy(source:&Path,original:&Inspection,draft:&Draft,revision:u64,candidate:&PreparedDraftCopy,new_directory:&Path)->Result<CreatedCopy,Failure>{
    create_inner(source,original,draft,revision,candidate,new_directory,||{},|file,bytes|file.write_all(bytes))
}
fn create_inner<H:FnOnce(),W:FnOnce(&mut fs::File,&[u8])->io::Result<()>>(source:&Path,original:&Inspection,draft:&Draft,revision:u64,candidate:&PreparedDraftCopy,new_directory:&Path,after_reservation:H,write:W)->Result<CreatedCopy,Failure>{
    let snapshot=draft_sidecar_snapshot::capture_embedded(source,original,draft,revision,candidate).map_err(|e|fail(Reason::Snapshot(e),false))?;
    // create_dir is exclusive: existing files, dirs and links must all fail.
    fs::create_dir(new_directory).map_err(|e|fail(Reason::Destination(e.kind()),false))?;
    after_reservation();
    let again=draft_sidecar_snapshot::capture_embedded(source,original,draft,revision,candidate).map_err(|e|fail(Reason::Snapshot(e),true))?;
    if snapshot.bytes()!=again.bytes()||snapshot.source_bytes()!=again.source_bytes(){return Err(fail(Reason::SourceChanged,true));}
    let path=new_directory.join(COPY_NAME);let stage=new_directory.join(STAGE_NAME);
    // A failed write remains a .partial file, not an apparently valid project.
    // create_new never truncates an existing file, even if unexpectedly present.
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&stage).map_err(|e|fail(Reason::Destination(e.kind()),true))?;
    write(&mut file,snapshot.bytes()).and_then(|_|file.sync_all()).map_err(|e|fail(Reason::Write(e.kind()),true))?;
    drop(file);
    if !draft_sidecar_snapshot::file_matches(&stage,snapshot.bytes()).map_err(|_|fail(Reason::Verification,true))?{return Err(fail(Reason::Verification,true));}
    let latest=draft_sidecar_snapshot::capture_embedded(source,original,draft,revision,candidate).map_err(|e|fail(Reason::Snapshot(e),true))?;
    if snapshot.bytes()!=latest.bytes()||snapshot.source_bytes()!=latest.source_bytes(){return Err(fail(Reason::SourceChanged,true));}
    // A hard link is a no-replace operation: it cannot overwrite an existing
    // final file. If unsupported, keep .partial and report failure. Both paths
    // are inside the just-created directory; no source path is removed.
    publish_staged(&stage,&path,|p|fs::remove_file(p))
}

/// Experimental sidecar path: all indexed files (including unreferenced
/// entries) are written into a fresh directory before the JSON final name is
/// published. Unindexed files, missing resources and native-only bindings are
/// rejected by the preflight/snapshot. Never overwrites an existing path.
/// Not connected to the UI; path-race and durability limitations still apply.
pub fn create_sidecar_copy(source:&Path,original:&Inspection,draft:&Draft,revision:u64,candidate:&PreparedDraftCopy,new_directory:&Path)->Result<CreatedCopy,Failure>{
    create_sidecar_inner(source,original,draft,revision,candidate,new_directory,||{})
}
fn write_verified(path:&Path,bytes:&[u8])->Result<(),Failure>{
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|e|fail(Reason::Destination(e.kind()),true))?;
    file.write_all(bytes).and_then(|_|file.sync_all()).map_err(|e|fail(Reason::Write(e.kind()),true))?;drop(file);
    if !draft_sidecar_snapshot::file_matches(path,bytes).map_err(|_|fail(Reason::Verification,true))?{return Err(fail(Reason::Verification,true));}Ok(())
}
fn create_sidecar_inner<H:FnOnce()>(source:&Path,original:&Inspection,draft:&Draft,revision:u64,candidate:&PreparedDraftCopy,new_directory:&Path,before_recheck:H)->Result<CreatedCopy,Failure>{
    let snapshot=draft_sidecar_snapshot::capture_full(source,original,draft,revision,candidate).map_err(|e|fail(Reason::Snapshot(e),false))?;
    fs::create_dir(new_directory).map_err(|e|fail(Reason::Destination(e.kind()),false))?;
    let sidecar=new_directory.join("copy.assets");fs::create_dir(&sidecar).map_err(|e|fail(Reason::Destination(e.kind()),true))?;
    // Filenames and collisions are validated by snapshot inventory before any
    // directory is created. create_new prevents accidental truncation.
    for (name,bytes) in snapshot.bundle.files(){write_verified(&sidecar.join(name),bytes)?;}
    write_verified(&sidecar.join("index.json"),snapshot.bundle.index())?;
    let stage=new_directory.join(STAGE_NAME);write_verified(&stage,candidate.bytes())?;
    before_recheck();
    draft_sidecar_snapshot::verify_against(source,original,draft,revision,candidate,&snapshot).map_err(|e|fail(if e==SnapshotError::ChangedDuringRead{Reason::SourceChanged}else{Reason::Snapshot(e)},true))?;
    // Recheck *all* staged bytes and the sidecar listing together just before
    // publishing. Earlier per-file checks alone miss later accidental changes.
    // This narrows the window but cannot prevent concurrent path replacement.
    let mut names=std::collections::BTreeSet::new();names.insert("index.json".to_owned());
    for (name,_) in snapshot.bundle.files(){names.insert(name.clone());}
    let valid=||->Result<bool,SnapshotError>{
        if draft_sidecar_snapshot::directory_names(&sidecar)?!=names || !draft_sidecar_snapshot::file_matches(&sidecar.join("index.json"),snapshot.bundle.index())? || !draft_sidecar_snapshot::file_matches(&stage,candidate.bytes())? {return Ok(false);}
        for (name,bytes) in snapshot.bundle.files(){if !draft_sidecar_snapshot::file_matches(&sidecar.join(name),bytes)?{return Ok(false);}}
        Ok(true)
    };
    if !valid().unwrap_or(false){return Err(fail(Reason::Verification,true));}
    let path=new_directory.join(COPY_NAME);publish_staged(&stage,&path,|p|fs::remove_file(p))
}

#[cfg(test)] mod tests {
 use super::*;use serde_json::Value;use std::sync::atomic::{AtomicU64,Ordering};
 static NEXT:AtomicU64=AtomicU64::new(0);
 fn setup()->(PathBuf,PathBuf,Inspection,Draft,PreparedDraftCopy,Vec<u8>){
    let root=std::env::temp_dir().join(format!("yappy-copy-experiment-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));fs::create_dir(&root).unwrap();
    let raw=serde_json::json!({"version":10,"canvas":{"width":1000,"height":600},"objects":[{"id":"a","image":"data:image/png;base64,AA==","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":"x = 0"}]});
    let source=root.join("оригинал.yappy.json");let bytes=serde_json::to_vec(&raw).unwrap();fs::write(&source,&bytes).unwrap();let original=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let mut draft=Draft::new(&raw).unwrap();draft.set("a",crate::project_properties::Field::X,7.).unwrap();let candidate=crate::draft_export::prepare(&original,&draft,5).unwrap();(root,source,original,draft,candidate,bytes)
 }
 #[test] fn cleanup_failure_reports_remaining_hard_link_without_removing_the_copy(){
    let(root,source,_,_,_,bytes)=setup();let stage=root.join("temporary.partial");let target=root.join("temporary.yappy.json");fs::write(&stage,b"prepared data").unwrap();
    let copy=publish_staged(&stage,&target,|_|Err(io::Error::new(io::ErrorKind::PermissionDenied,"simulated cleanup failure"))).unwrap();
    assert_eq!(copy.path(),target);assert_eq!(copy.leftover_staging(),Some(stage.as_path()));assert_eq!(fs::read(&stage).unwrap(),b"prepared data");assert_eq!(fs::read(&target).unwrap(),b"prepared data");assert_eq!(fs::read(&source).unwrap(),bytes);fs::remove_dir_all(root).unwrap();
 }
 #[test] fn creates_a_separate_copy_without_touching_the_original(){
    let(root,source,original,draft,candidate,bytes)=setup();let target=root.join("новая копия");
    let copy=create_embedded_copy(&source,&original,&draft,5,&candidate,&target).unwrap();assert_eq!(copy.path(),target.join(COPY_NAME));assert!(copy.leftover_staging().is_none());
    let decoded:Value=serde_json::from_slice(&fs::read(copy.path()).unwrap()).unwrap();assert_eq!(decoded,*draft.raw());assert_eq!(fs::read(&source).unwrap(),bytes);assert_eq!(fs::read_dir(&target).unwrap().count(),1);
    let existing=fs::read(copy.path()).unwrap();let err=create_embedded_copy(&source,&original,&draft,5,&candidate,&target).err().unwrap();assert!(!err.created_directory);assert_eq!(fs::read(copy.path()).unwrap(),existing);assert_eq!(fs::read(&source).unwrap(),bytes);
    let err=create_embedded_copy(&source,&original,&draft,5,&candidate,&source).err().unwrap();assert!(!err.created_directory);assert_eq!(fs::read(&source).unwrap(),bytes);fs::remove_dir_all(root).unwrap();
 }
 #[test] fn refuses_stale_and_source_changes_and_leaves_no_written_copy(){
    let(root,source,original,mut draft,candidate,bytes)=setup();let target=root.join("new");
    let result=create_inner(&source,&original,&draft,5,&candidate,&target,||{let mut changed=bytes.clone();changed.push(b' ');fs::write(&source,changed).unwrap();},|f,b|f.write_all(b));
    assert!(matches!(result,Err(Failure{reason:Reason::SourceChanged,created_directory:true})));assert!(!target.join(COPY_NAME).exists());assert_eq!(fs::read(&source).unwrap().len(),bytes.len()+1);
    fs::write(&source,&bytes).unwrap();draft.undo().unwrap();let stale=root.join("stale");let err=create_embedded_copy(&source,&original,&draft,5,&candidate,&stale).err().unwrap();assert!(!err.created_directory);assert!(!stale.exists());assert_eq!(fs::read(&source).unwrap(),bytes);fs::remove_dir_all(root).unwrap();
 }
 fn with_sidecar()->(PathBuf,PathBuf,Inspection,Draft,PreparedDraftCopy,Vec<u8>,Vec<u8>){
    let(root,source,_,_,_,_)=setup();let mut raw:Value=serde_json::from_slice(&fs::read(&source).unwrap()).unwrap();raw["objects"][0]["image"]="asset:one".into();let bytes=serde_json::to_vec(&raw).unwrap();fs::write(&source,&bytes).unwrap();
    let dir=root.join("оригинал.assets");fs::create_dir(&dir).unwrap();let index=serde_json::to_vec(&serde_json::json!({"version":1,"assets":[{"id":"one","file":"one.png","name":"one","mime":"image/png","size":3},{"id":"unused","file":"unused.bin","name":"unused","mime":"application/octet-stream","size":2}]})).unwrap();fs::write(dir.join("index.json"),&index).unwrap();fs::write(dir.join("one.png"),b"abc").unwrap();fs::write(dir.join("unused.bin"),b"de").unwrap();
    let original=crate::project_inspect::inspect_reader(bytes.as_slice()).unwrap();let mut draft=Draft::new(&raw).unwrap();draft.set("a",crate::project_properties::Field::X,7.).unwrap();let candidate=crate::draft_export::prepare(&original,&draft,5).unwrap();(root,source,original,draft,candidate,bytes,index)
 }
 #[test] fn sidecar_copy_preserves_all_indexed_files_and_never_changes_source(){
    let(root,source,original,draft,candidate,bytes,index)=with_sidecar();let target=root.join("копия с ресурсами");
    let copy=create_sidecar_copy(&source,&original,&draft,5,&candidate,&target).unwrap();assert_eq!(copy.path(),target.join(COPY_NAME));assert!(copy.leftover_staging().is_none());
    assert_eq!(fs::read(&source).unwrap(),bytes);assert_eq!(fs::read(target.join("copy.assets/index.json")).unwrap(),index);assert_eq!(fs::read(target.join("copy.assets/one.png")).unwrap(),b"abc");assert_eq!(fs::read(target.join("copy.assets/unused.bin")).unwrap(),b"de");
    assert_eq!(fs::read(root.join("оригинал.assets/one.png")).unwrap(),b"abc");let decoded:Value=serde_json::from_slice(&fs::read(copy.path()).unwrap()).unwrap();assert_eq!(decoded,*draft.raw());
    assert!(create_sidecar_copy(&source,&original,&draft,5,&candidate,&target).is_err());assert_eq!(fs::read(&source).unwrap(),bytes);fs::remove_dir_all(root).unwrap();
 }
 #[test] fn copied_sidecar_png_reopens_with_native_project_image_reader(){
    use base64::{engine::general_purpose::STANDARD,Engine as _};
    let(root,source,_,_,_,_,_)=with_sidecar();let dir=root.join("оригинал.assets");
    let benchmark:Value=serde_json::from_slice(include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json")).unwrap();
    let png=STANDARD.decode(benchmark["objects"][0]["image"].as_str().unwrap().strip_prefix("data:image/png;base64,").unwrap()).unwrap();
    let index=serde_json::json!({"version":1,"assets":[{"id":"one","file":"one.png","name":"one","mime":"image/png","size":png.len()},{"id":"unused","file":"unused.bin","name":"unused","mime":"application/octet-stream","size":2}]});
    fs::write(dir.join("one.png"),&png).unwrap();fs::write(dir.join("index.json"),serde_json::to_vec(&index).unwrap()).unwrap();
    let original=crate::project_inspect::inspect_file(&source).unwrap();let mut draft=Draft::new(original.raw()).unwrap();draft.set("a",crate::project_properties::Field::X,7.).unwrap();let candidate=crate::draft_export::prepare(&original,&draft,5).unwrap();
    let before=crate::project_images::project_pngs(&original,Some(&source)).unwrap();let copy=create_sidecar_copy(&source,&original,&draft,5,&candidate,&root.join("png-copy")).unwrap();let reopened=crate::project_inspect::inspect_file(copy.path()).unwrap();let after=crate::project_images::project_pngs(&reopened,Some(copy.path())).unwrap();
    assert_eq!(before.images[0].as_ref().unwrap().rgba,after.images[0].as_ref().unwrap().rgba);assert_eq!(fs::read(copy.path().parent().unwrap().join("copy.assets/one.png")).unwrap(),png);fs::remove_dir_all(root).unwrap();
 }
 #[test] fn changed_or_missing_sidecar_never_publishes_a_project(){
    let(root,source,original,draft,candidate,bytes,_)=with_sidecar();let target=root.join("target");let asset=root.join("оригинал.assets/one.png");
    let result=create_sidecar_inner(&source,&original,&draft,5,&candidate,&target,||fs::write(&asset,b"xyz").unwrap());
    assert!(matches!(result,Err(Failure{reason:Reason::SourceChanged,created_directory:true})));assert!(!target.join(COPY_NAME).exists());assert!(target.join(STAGE_NAME).exists());assert_eq!(fs::read(&source).unwrap(),bytes);
    fs::remove_file(&asset).unwrap();let absent=root.join("absent");let result=create_sidecar_copy(&source,&original,&draft,5,&candidate,&absent);assert!(matches!(result,Err(Failure{reason:Reason::Snapshot(_),created_directory:false})));assert!(!absent.exists());assert_eq!(fs::read(&source).unwrap(),bytes);fs::remove_dir_all(root).unwrap();
 }
 #[test] fn refuses_changed_staged_sidecar_and_json_before_publication(){
    for scenario in ["asset","index","json","extra","missing"] {
        let(root,source,original,draft,candidate,bytes,_)=with_sidecar();let target=root.join("target");
        let result=create_sidecar_inner(&source,&original,&draft,5,&candidate,&target,||{
            let dir=target.join("copy.assets");match scenario {
                "asset"=>fs::write(dir.join("one.png"),b"xyz").unwrap(),
                "index"=>fs::write(dir.join("index.json"),b"{}").unwrap(),
                "json"=>fs::write(target.join(STAGE_NAME),b"{}").unwrap(),
                "extra"=>fs::write(dir.join("extra.bin"),b"?").unwrap(),
                "missing"=>fs::remove_file(dir.join("one.png")).unwrap(),_=>unreachable!(),
            }
        });
        assert!(matches!(result,Err(Failure{reason:Reason::Verification,created_directory:true})),"{scenario}");
        assert!(!target.join(COPY_NAME).exists());assert_eq!(fs::read(&source).unwrap(),bytes);fs::remove_dir_all(root).unwrap();
    }
 }
 #[test] fn file_collision_and_partial_write_never_remove_or_truncate_other_files(){
    let(root,source,original,draft,candidate,bytes)=setup();let target=root.join("collision");
    let result=create_inner(&source,&original,&draft,5,&candidate,&target,||fs::write(target.join(COPY_NAME),b"other").unwrap(),|f,b|f.write_all(b));
    assert!(matches!(result,Err(Failure{reason:Reason::Publish(_),created_directory:true})));assert_eq!(fs::read(target.join(COPY_NAME)).unwrap(),b"other");
    let staging_collision=root.join("staging-collision");let result=create_inner(&source,&original,&draft,5,&candidate,&staging_collision,||fs::write(staging_collision.join(STAGE_NAME),b"other stage").unwrap(),|f,b|f.write_all(b));
    assert!(matches!(result,Err(Failure{reason:Reason::Destination(_),created_directory:true})));assert_eq!(fs::read(staging_collision.join(STAGE_NAME)).unwrap(),b"other stage");assert!(!staging_collision.join(COPY_NAME).exists());
    let changed_during_write=root.join("changed-during-write");let result=create_inner(&source,&original,&draft,5,&candidate,&changed_during_write,||{},|f,b|{f.write_all(b)?;let mut changed=bytes.clone();changed.push(b' ');fs::write(&source,changed)?;Ok(())});
    assert!(matches!(result,Err(Failure{reason:Reason::SourceChanged,created_directory:true})));assert!(!changed_during_write.join(COPY_NAME).exists());fs::write(&source,&bytes).unwrap();
    let corrupt=root.join("corrupt");let result=create_inner(&source,&original,&draft,5,&candidate,&corrupt,||{},|f,b|f.write_all(&vec![b'x';b.len()]));
    assert!(matches!(result,Err(Failure{reason:Reason::Verification,created_directory:true})));assert!(!corrupt.join(COPY_NAME).exists());
    let partial=root.join("partial");let result=create_inner(&source,&original,&draft,5,&candidate,&partial,||{},|f,b|{f.write_all(&b[..5])?;Err(io::Error::new(io::ErrorKind::Other,"simulated full disk"))});
    assert!(matches!(result,Err(Failure{reason:Reason::Write(_),created_directory:true})));assert_eq!(fs::read(partial.join(STAGE_NAME)).unwrap(),&candidate.bytes()[..5]);assert!(!partial.join(COPY_NAME).exists());assert_eq!(fs::read(&source).unwrap(),bytes);fs::remove_dir_all(root).unwrap();
 }
}
