//! Experimental read-only sidecar snapshot for a possible future project copy.
//! Not connected to the host or saving. There is no race-free path traversal,
//! destination reservation or permission to write files in this module.
use std::{collections::BTreeSet,fs,io::{self,Read},path::Path};
use crate::{draft_asset_inventory::{BundleError,IndexedAssetBundle,InventoryError},draft_export::PreparedDraftCopy,project_inspect::{self,Inspection},project_properties::Draft};

const PROJECT_LIMIT:usize=64*1024*1024;
const INDEX_LIMIT:usize=8*1024*1024;
const TOTAL_LIMIT:usize=256*1024*1024;
const ENTRY_LIMIT:usize=10_000;

#[derive(Debug,PartialEq,Eq)]
pub enum SnapshotError {
    StaleDraft,SourceChanged,InvalidProject,InvalidPath,LinkRejected,TooLarge,
    UnexpectedEntry,ChangedDuringRead,Io(io::ErrorKind),Inventory(InventoryError),Bundle(BundleError),
}
fn metadata(path:&Path,dir:bool)->Result<fs::Metadata,SnapshotError>{
    let m=fs::symlink_metadata(path).map_err(|e|SnapshotError::Io(e.kind()))?;
    if project_inspect::is_link(&m){return Err(SnapshotError::LinkRejected);}
    if (dir&&!m.is_dir())||(!dir&&!m.is_file()){return Err(SnapshotError::InvalidPath);}
    Ok(m)
}
fn read_file(path:&Path,limit:usize)->Result<Vec<u8>,SnapshotError>{
    let before=metadata(path,false)?;if before.len()>limit as u64{return Err(SnapshotError::TooLarge);}
    let mut opts=fs::OpenOptions::new();opts.read(true);
    // Refuse a final-component reparse point opened during a Windows race.
    // This does not protect parent components or make traversal race-free.
    #[cfg(windows)] {use std::os::windows::fs::OpenOptionsExt;opts.custom_flags(0x0020_0000);}
    let file=opts.open(path).map_err(|e|SnapshotError::Io(e.kind()))?;
    let opened=file.metadata().map_err(|e|SnapshotError::Io(e.kind()))?;
    if project_inspect::is_link(&opened){return Err(SnapshotError::LinkRejected);}
    if !opened.is_file(){return Err(SnapshotError::InvalidPath);}
    if opened.len()>limit as u64{return Err(SnapshotError::TooLarge);}
    let mut bytes=Vec::new();file.take(limit as u64+1).read_to_end(&mut bytes).map_err(|e|SnapshotError::Io(e.kind()))?;
    if bytes.len()>limit{return Err(SnapshotError::TooLarge);}
    if bytes.len() as u64!=opened.len()||before.len()!=opened.len(){return Err(SnapshotError::ChangedDuringRead);}
    Ok(bytes)
}
// Compare a second read in bounded chunks rather than allocating another copy
// of a potentially large image. This detects ordinary changes, not path races.
pub(crate) fn file_matches(path:&Path,expected:&[u8])->Result<bool,SnapshotError>{
    let before=metadata(path,false)?;if before.len()!=expected.len() as u64{return Ok(false);}
    let mut opts=fs::OpenOptions::new();opts.read(true);
    #[cfg(windows)] {use std::os::windows::fs::OpenOptionsExt;opts.custom_flags(0x0020_0000);}
    let mut file=opts.open(path).map_err(|e|SnapshotError::Io(e.kind()))?;let opened=file.metadata().map_err(|e|SnapshotError::Io(e.kind()))?;
    if project_inspect::is_link(&opened){return Err(SnapshotError::LinkRejected);}
    if !opened.is_file(){return Err(SnapshotError::InvalidPath);}
    if opened.len()!=expected.len() as u64{return Ok(false);}
    let mut buffer=[0u8;64*1024];let mut offset=0usize;
    while offset<expected.len(){
        let count=file.read(&mut buffer).map_err(|e|SnapshotError::Io(e.kind()))?;
        if count==0||count>expected.len()-offset||buffer[..count]!=expected[offset..offset+count]{return Ok(false);}
        offset+=count;
    }
    let mut extra=[0u8;1];Ok(file.read(&mut extra).map_err(|e|SnapshotError::Io(e.kind()))?==0)
}
pub(crate) fn directory_names(dir:&Path)->Result<BTreeSet<String>,SnapshotError>{
    metadata(dir,true)?;let mut names=BTreeSet::new();
    for entry in fs::read_dir(dir).map_err(|e|SnapshotError::Io(e.kind()))? {
        let entry=entry.map_err(|e|SnapshotError::Io(e.kind()))?;
        let name=entry.file_name().into_string().map_err(|_|SnapshotError::UnexpectedEntry)?;
        if names.len()>=ENTRY_LIMIT+1{return Err(SnapshotError::TooLarge);}
        // Extra directories, links and unindexed files are not silently lost.
        metadata(&entry.path(),false)?;names.insert(name);
    }
    Ok(names)
}
/// An isolated JSON candidate for a project with no `asset:` references and
/// no existing sidecar. Its bytes are not permission to write to any path.
pub struct EmbeddedSnapshot {bytes:Vec<u8>,source_bytes:Vec<u8>}
impl EmbeddedSnapshot {pub fn bytes(&self)->&[u8]{&self.bytes} pub(crate) fn source_bytes(&self)->&[u8]{&self.source_bytes}}
fn require_no_sidecar(project:&Path)->Result<(),SnapshotError>{
    let dir=project_inspect::sidecar_dir(project).map_err(|_|SnapshotError::InvalidPath)?;
    match fs::symlink_metadata(dir) {
        Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),
        Err(e)=>Err(SnapshotError::Io(e.kind())),
        // Even an empty or unindexed sidecar may contain user data; do not
        // decide it is disposable merely because JSON has no references.
        Ok(_)=>Err(SnapshotError::UnexpectedEntry),
    }
}
/// Separate, conservative read-only path for entirely embedded projects.
/// Both source bytes and absence of a sidecar are checked twice, but this is
/// not an atomic filesystem snapshot and cannot guarantee later freshness.
pub fn capture_embedded(project:&Path,original:&Inspection,draft:&Draft,revision:u64,candidate:&PreparedDraftCopy)->Result<EmbeddedSnapshot,SnapshotError>{
    if !candidate.is_current(original,draft,revision){return Err(SnapshotError::StaleDraft);}
    // Check the opened project first: if it was deleted, report that rather
    // than misdiagnosing its now-missing sidecar as an embedded project.
    let source=read_file(project,PROJECT_LIMIT)?;
    let refs=candidate.asset_inventory(None).map_err(SnapshotError::Inventory)?;
    if !refs.missing_ids.is_empty(){return Err(SnapshotError::Bundle(BundleError::MissingReferences));}
    require_no_sidecar(project)?;
    let inspection=project_inspect::inspect_reader(source.as_slice()).map_err(|_|SnapshotError::InvalidProject)?;
    if inspection.raw()!=original.raw(){return Err(SnapshotError::SourceChanged);}
    if !file_matches(project,&source)?{return Err(SnapshotError::ChangedDuringRead);}
    require_no_sidecar(project)?;
    if !candidate.is_current(original,draft,revision){return Err(SnapshotError::StaleDraft);}
    Ok(EmbeddedSnapshot{bytes:candidate.bytes().to_vec(),source_bytes:source})
}

/// Read the source project, sidecar index and *every* indexed file twice,
/// checking byte-for-byte stability and a matching directory listing. Source
/// project JSON must still equal the inspection from which the draft arose.
/// This is only a best-effort diagnostic against ordinary concurrent changes:
/// parent links, races, ABA changes and subsequent edits remain possible. A
/// future writer must establish stronger identity/atomicity separately.
/// An existing sidecar and valid index are required, even for an empty project.
pub fn capture(project:&Path,original:&Inspection,draft:&Draft,revision:u64,candidate:&PreparedDraftCopy)->Result<IndexedAssetBundle,SnapshotError>{
    capture_full(project,original,draft,revision,candidate).map(|snapshot|snapshot.bundle)
}
pub(crate) struct SidecarSnapshot {pub(crate) bundle:IndexedAssetBundle,pub(crate) source_bytes:Vec<u8>}
pub(crate) fn capture_full(project:&Path,original:&Inspection,draft:&Draft,revision:u64,candidate:&PreparedDraftCopy)->Result<SidecarSnapshot,SnapshotError>{
    capture_inner(project,original,draft,revision,candidate,||{})
}
/// Recheck the existing source against one owned snapshot, without allocating a
/// second asset bundle. Two passes still cannot guarantee an atomic view or
/// prevent changes after this function returns.
pub(crate) fn verify_against(project:&Path,original:&Inspection,draft:&Draft,revision:u64,candidate:&PreparedDraftCopy,snapshot:&SidecarSnapshot)->Result<(),SnapshotError>{
    if !candidate.is_current(original,draft,revision){return Err(SnapshotError::StaleDraft);}
    let dir=project_inspect::sidecar_dir(project).map_err(|_|SnapshotError::InvalidPath)?;
    let mut names=BTreeSet::new();names.insert("index.json".to_owned());for (name,_) in snapshot.bundle.files(){names.insert(name.clone());}
    for _ in 0..2 {
        if !file_matches(project,&snapshot.source_bytes)? || directory_names(&dir)?!=names || !file_matches(&dir.join("index.json"),snapshot.bundle.index())? {return Err(SnapshotError::ChangedDuringRead);}
        for (name,bytes) in snapshot.bundle.files(){if !file_matches(&dir.join(name),bytes)?{return Err(SnapshotError::ChangedDuringRead);}}
    }
    if !file_matches(project,&snapshot.source_bytes)? || directory_names(&dir)?!=names || !file_matches(&dir.join("index.json"),snapshot.bundle.index())? {return Err(SnapshotError::ChangedDuringRead);}
    if !candidate.is_current(original,draft,revision){return Err(SnapshotError::StaleDraft);}Ok(())
}

// Hook enables deterministic concurrent-change regression tests; production
// uses an empty closure and does not yield an externally callable callback.
fn capture_inner<F:FnOnce()>(project:&Path,original:&Inspection,draft:&Draft,revision:u64,candidate:&PreparedDraftCopy,before_recheck:F)->Result<SidecarSnapshot,SnapshotError>{
    if !candidate.is_current(original,draft,revision){return Err(SnapshotError::StaleDraft);}
    let source=read_file(project,PROJECT_LIMIT)?;
    let inspected=project_inspect::inspect_reader(source.as_slice()).map_err(|_|SnapshotError::InvalidProject)?;
    if inspected.raw()!=original.raw(){return Err(SnapshotError::SourceChanged);}
    let dir=project_inspect::sidecar_dir(project).map_err(|_|SnapshotError::InvalidPath)?;
    let names=directory_names(&dir)?;
    let index=read_file(&dir.join("index.json"),INDEX_LIMIT)?;
    let audit=candidate.asset_inventory(Some(&index)).map_err(SnapshotError::Inventory)?;
    if !audit.missing_ids.is_empty(){return Err(SnapshotError::Bundle(BundleError::MissingReferences));}
    let mut expected=BTreeSet::new();expected.insert("index.json".to_string());
    for asset in &audit.indexed {expected.insert(asset.file.clone());}
    if names!=expected{return Err(SnapshotError::UnexpectedEntry);}
    let mut total=index.len();let mut owned=Vec::with_capacity(audit.indexed.len());
    for asset in &audit.indexed {
        let size=usize::try_from(asset.size).map_err(|_|SnapshotError::TooLarge)?;
        total=total.checked_add(size).filter(|n|*n<=TOTAL_LIMIT).ok_or(SnapshotError::TooLarge)?;
        let bytes=read_file(&dir.join(&asset.file),size)?;
        if bytes.len()!=size{return Err(SnapshotError::Bundle(BundleError::WrongSize));}
        owned.push((asset.file.clone(),bytes));
    }
    // A second read provides evidence of stability, not an atomic snapshot.
    before_recheck();
    if !file_matches(project,&source)? || !file_matches(&dir.join("index.json"),&index)? || directory_names(&dir)?!=names {return Err(SnapshotError::ChangedDuringRead);}
    for (name,bytes) in &owned {if !file_matches(&dir.join(name),bytes)?{return Err(SnapshotError::ChangedDuringRead);}}
    if !candidate.is_current(original,draft,revision){return Err(SnapshotError::StaleDraft);}
    let bundle=candidate.indexed_asset_bundle_owned(index,owned).map_err(SnapshotError::Bundle)?;
    Ok(SidecarSnapshot{bundle,source_bytes:source})
}

#[cfg(test)] mod tests {
 use super::*;use serde_json::Value;
 use std::sync::atomic::{AtomicU64,Ordering};
 static NEXT:AtomicU64=AtomicU64::new(0);
 fn setup()->(std::path::PathBuf,Inspection,Draft,PreparedDraftCopy,Vec<u8>,Vec<u8>){
    let root=std::env::temp_dir().join(format!("yappy-copy-readonly-{}-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),NEXT.fetch_add(1,Ordering::Relaxed)));fs::create_dir(&root).unwrap();
    let raw:Value=serde_json::json!({"version":9,"canvas":{"width":1000,"height":600},"objects":[{"id":"a","image":"asset:one","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":""}]});
    let source=serde_json::to_vec(&raw).unwrap();let path=root.join("модель.yappy.json");fs::write(&path,&source).unwrap();
    let dir=root.join("модель.assets");fs::create_dir(&dir).unwrap();let index=serde_json::to_vec(&serde_json::json!({"version":1,"assets":[{"id":"one","file":"one.png","name":"one","mime":"image/png","size":3},{"id":"unused","file":"two.bin","name":"two","mime":"application/octet-stream","size":2}]})).unwrap();
    fs::write(dir.join("index.json"),&index).unwrap();fs::write(dir.join("one.png"),b"abc").unwrap();fs::write(dir.join("two.bin"),b"de").unwrap();
    let original=project_inspect::inspect_reader(source.as_slice()).unwrap();let mut draft=Draft::new(&raw).unwrap();draft.set("a",crate::project_properties::Field::X,12.).unwrap();let candidate=crate::draft_export::prepare(&original,&draft,5).unwrap();
    (root,original,draft,candidate,source,index)
 }
 #[test] fn captures_read_only_all_entries_and_checks_draft_and_source(){
    let (root,original,mut draft,candidate,source,index)=setup();let project=root.join("модель.yappy.json");let dir=root.join("модель.assets");
    let bundle=capture(&project,&original,&draft,5,&candidate).unwrap();assert_eq!(bundle.index(),index);assert_eq!(bundle.files().len(),2);assert_eq!(fs::read(&project).unwrap(),source);assert_eq!(fs::read(dir.join("one.png")).unwrap(),b"abc");assert_eq!(fs::read(dir.join("two.bin")).unwrap(),b"de");
    assert!(matches!(capture(&project,&original,&draft,6,&candidate),Err(SnapshotError::StaleDraft)));
    draft.undo().unwrap();draft.redo().unwrap();assert!(matches!(capture(&project,&original,&draft,5,&candidate),Err(SnapshotError::StaleDraft)));
    fs::remove_dir_all(root).unwrap();
 }
 #[test] fn streamed_recheck_detects_equal_length_and_boundary_changes(){
    let(root,_,_,_,_,_)=setup();let path=root.join("large.bin");let bytes=vec![42u8;131_073];fs::write(&path,&bytes).unwrap();assert!(file_matches(&path,&bytes).unwrap());
    for position in [0,65_535,65_536,131_072] {let mut changed=bytes.clone();changed[position]=43;fs::write(&path,&changed).unwrap();assert!(!file_matches(&path,&bytes).unwrap());}
    fs::write(&path,&bytes[..65_536]).unwrap();assert!(!file_matches(&path,&bytes).unwrap());fs::write(&path,[]).unwrap();assert!(file_matches(&path,&[]).unwrap());fs::remove_dir_all(root).unwrap();
 }
 #[test] fn verification_against_snapshot_rejects_changed_assets_source_and_extra_entries(){
    let(root,original,mut draft,candidate,source,index)=setup();let project=root.join("модель.yappy.json");let dir=root.join("модель.assets");let snapshot=capture_full(&project,&original,&draft,5,&candidate).unwrap();
    assert!(verify_against(&project,&original,&draft,5,&candidate,&snapshot).is_ok());fs::write(dir.join("one.png"),b"xyz").unwrap();assert!(matches!(verify_against(&project,&original,&draft,5,&candidate,&snapshot),Err(SnapshotError::ChangedDuringRead)));fs::write(dir.join("one.png"),b"abc").unwrap();
    let mut altered=index.clone();altered[0]=b' ';fs::write(dir.join("index.json"),altered).unwrap();assert!(matches!(verify_against(&project,&original,&draft,5,&candidate,&snapshot),Err(SnapshotError::ChangedDuringRead)));fs::write(dir.join("index.json"),&index).unwrap();
    let mut changed=source.clone();changed.push(b' ');fs::write(&project,changed).unwrap();assert!(matches!(verify_against(&project,&original,&draft,5,&candidate,&snapshot),Err(SnapshotError::ChangedDuringRead)));fs::write(&project,&source).unwrap();
    fs::write(dir.join("extra.bin"),b"?").unwrap();assert!(matches!(verify_against(&project,&original,&draft,5,&candidate,&snapshot),Err(SnapshotError::ChangedDuringRead)));fs::remove_file(dir.join("extra.bin")).unwrap();draft.undo().unwrap();assert!(matches!(verify_against(&project,&original,&draft,5,&candidate,&snapshot),Err(SnapshotError::StaleDraft)));fs::remove_dir_all(root).unwrap();
 }
 #[test] fn detects_source_index_asset_and_directory_changes_during_capture(){
    for scenario in ["source","index","asset","extra"] {
        let (root,original,draft,candidate,source,index)=setup();let project=root.join("модель.yappy.json");let dir=root.join("модель.assets");
        let result=capture_inner(&project,&original,&draft,5,&candidate,||match scenario {
            "source"=>{let mut changed=source.clone();changed.push(b' ');fs::write(&project,changed).unwrap();},
            "index"=>{let mut changed=index.clone();changed[0]=b' ';fs::write(dir.join("index.json"),changed).unwrap();},
            "asset"=>fs::write(dir.join("one.png"),b"xyz").unwrap(),
            "extra"=>fs::write(dir.join("extra.bin"),b"?").unwrap(),
            _=>unreachable!(),
        });
        assert!(matches!(result,Err(SnapshotError::ChangedDuringRead)),"{scenario}");fs::remove_dir_all(root).unwrap();
    }
 }
 #[test] fn embedded_project_snapshot_rejects_assets_and_existing_sidecar(){
    let (root,_,_,_,_,_)=setup();let project=root.join("inline.yappy.json");
    let raw=serde_json::json!({"version":10,"canvas":{"width":1000,"height":600},"objects":[{"id":"a","image":"data:image/png;base64,AA==","base":{"x":0,"y":0,"rotation":0,"sizeX":1,"sizeY":1,"skewX":0,"skewY":0,"opacity":1,"visible":1,"layer":0},"script":""}]});
    let source=serde_json::to_vec(&raw).unwrap();fs::write(&project,&source).unwrap();let original=project_inspect::inspect_reader(source.as_slice()).unwrap();let mut draft=Draft::new(&raw).unwrap();draft.set("a",crate::project_properties::Field::X,5.).unwrap();let candidate=crate::draft_export::prepare(&original,&draft,1).unwrap();
    let snapshot=capture_embedded(&project,&original,&draft,1,&candidate).unwrap();assert_eq!(serde_json::from_slice::<Value>(snapshot.bytes()).unwrap(),*draft.raw());assert_eq!(fs::read(&project).unwrap(),source);
    fs::create_dir(root.join("inline.assets")).unwrap();assert!(matches!(capture_embedded(&project,&original,&draft,1,&candidate),Err(SnapshotError::UnexpectedEntry)));fs::remove_dir(root.join("inline.assets")).unwrap();
    let mut with_ref=raw.clone();with_ref["objects"][0]["image"]="asset:one".into();let referenced=project_inspect::inspect_value(with_ref.clone()).unwrap();let referenced_draft=Draft::new(&with_ref).unwrap();let referenced_candidate=crate::draft_export::prepare(&referenced,&referenced_draft,2).unwrap();
    assert!(matches!(capture_embedded(&project,&referenced,&referenced_draft,2,&referenced_candidate),Err(SnapshotError::Bundle(BundleError::MissingReferences))));
    draft.undo().unwrap();assert!(matches!(capture_embedded(&project,&original,&draft,1,&candidate),Err(SnapshotError::StaleDraft)));assert_eq!(fs::read(&project).unwrap(),source);fs::remove_dir_all(root).unwrap();
 }
 #[test] fn refuses_missing_changed_extra_and_unsafe_inputs_without_writing(){
    let (root,original,draft,candidate,source,index)=setup();let project=root.join("модель.yappy.json");let dir=root.join("модель.assets");
    fs::write(dir.join("extra.bin"),b"?").unwrap();assert!(matches!(capture(&project,&original,&draft,5,&candidate),Err(SnapshotError::UnexpectedEntry)));fs::remove_file(dir.join("extra.bin")).unwrap();
    fs::remove_file(dir.join("two.bin")).unwrap();assert!(matches!(capture(&project,&original,&draft,5,&candidate),Err(SnapshotError::UnexpectedEntry)));fs::write(dir.join("two.bin"),b"de").unwrap();
    fs::write(dir.join("one.png"),b"ab").unwrap();assert!(matches!(capture(&project,&original,&draft,5,&candidate),Err(SnapshotError::Bundle(BundleError::WrongSize))));fs::write(dir.join("one.png"),b"abc").unwrap();
    let mut changed:Value=serde_json::from_slice(&source).unwrap();changed["objects"][0]["base"]["x"]=99.into();fs::write(&project,serde_json::to_vec(&changed).unwrap()).unwrap();assert!(matches!(capture(&project,&original,&draft,5,&candidate),Err(SnapshotError::SourceChanged)));fs::write(&project,&source).unwrap();
    fs::write(dir.join("index.json"),b"{}").unwrap();assert!(matches!(capture(&project,&original,&draft,5,&candidate),Err(SnapshotError::Inventory(_))));fs::write(dir.join("index.json"),&index).unwrap();
    #[cfg(unix)] {use std::os::unix::fs::symlink;fs::remove_file(dir.join("one.png")).unwrap();symlink(&project,dir.join("one.png")).unwrap();assert!(matches!(capture(&project,&original,&draft,5,&candidate),Err(SnapshotError::LinkRejected)));}
    assert_eq!(fs::read(&project).unwrap(),source);assert_eq!(fs::read(dir.join("index.json")).unwrap(),index);fs::remove_dir_all(root).unwrap();
 }
}
