//! Read-only project inspection, not a renderer, migration, or project editor.
//!
//! The original JSON is retained as a value, including unknown fields. No
//! sidecar assets are read and no project/asset file is ever written. Core
//! conversion is deliberately absent: the current application normalizes and
//! compiles modules and bindings before feeding its Rust runtime.
use serde_json::Value;
use std::{fs::File, io::{self, Read}, path::Path};

const MAX_BYTES:u64=64*1024*1024;
#[derive(Debug,PartialEq,Eq)]
pub enum Error { Io(io::ErrorKind), TooLarge, InvalidJson, InvalidProject(&'static str) }
#[derive(Debug,Clone,PartialEq,Eq)]
pub struct Summary {pub version:Option<u64>,pub objects:usize,pub modules:usize,pub sidecar_references:usize,pub inline_references:usize}
#[derive(Debug,PartialEq,Eq)]
pub struct MeshSummary {pub meshes:usize,pub skipped_objects:usize,pub vertices:usize,pub triangles:usize}
#[derive(Debug,PartialEq,Eq)]
pub enum MeshError { InvalidObject(usize), UnsupportedSchema(usize), InvalidMesh(usize), InvalidTopology }
#[derive(Clone)]
pub struct Inspection { raw:Value, summary:Summary }
impl Inspection {
    pub fn summary(&self)->&Summary {&self.summary}
    /// Untouched semantic JSON, not a supported serialization/save format.
    pub fn raw(&self)->&Value {&self.raw}
    /// Compiles all explicitly present schema-1 art meshes or returns an error.
    /// No assets, transforms, artPose, states, scripts or modules are evaluated.
    /// Meshless objects are counted as skipped, never represented by substitutes.
    pub fn inspect_meshes(&self)->Result<MeshSummary,MeshError> {
        use rig_core::{mesh::MeshInput,mesh_scene::NativeMeshScene};
        let objects=self.raw["objects"].as_array().expect("validated at inspection");
        let mut inputs=Vec::new();let mut skipped=0;
        for (index,object) in objects.iter().enumerate() {
            let object=object.as_object().ok_or(MeshError::InvalidObject(index))?;
            let Some(mesh)=object.get("artMesh").filter(|v|!v.is_null()) else {skipped+=1;continue};
            if mesh.get("schema").and_then(Value::as_u64)!=Some(1) {return Err(MeshError::UnsupportedSchema(index));}
            let id=object.get("id").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or(MeshError::InvalidObject(index))?;
            let input:MeshInput=serde_json::from_value(mesh.clone()).map_err(|_|MeshError::InvalidMesh(index))?;
            inputs.push((id.to_string(),input));
        }
        let scene=NativeMeshScene::new([0;16],1,&inputs).map_err(|_|MeshError::InvalidTopology)?;
        let manifest=scene.manifest();
        Ok(MeshSummary{meshes:manifest.len(),skipped_objects:skipped,
            vertices:manifest.iter().map(|entry|entry.uv.len()).sum(),
            triangles:manifest.iter().map(|entry|entry.triangles.len()/3).sum()})
    }
}
fn read_bounded<R:Read>(reader:R,limit:u64)->Result<Vec<u8>,Error> {
    let mut bytes=Vec::new();reader.take(limit.saturating_add(1)).read_to_end(&mut bytes).map_err(|e|Error::Io(e.kind()))?;
    if bytes.len() as u64>limit {return Err(Error::TooLarge);} Ok(bytes)
}
fn count_refs(v:&Value,sidecar:&mut usize,inline:&mut usize) {
    match v {
        Value::String(s)=>{if s.starts_with("asset:"){*sidecar+=1;} else if s.starts_with("data:"){*inline+=1;}},
        Value::Array(a)=>for v in a {count_refs(v,sidecar,inline)},
        Value::Object(o)=>for v in o.values(){count_refs(v,sidecar,inline)},
        _=>{},
    }
}
/// Inspect explicit file contents only. Unsupported versions are reported, not
/// migrated or declared usable; callers must not infer rendering compatibility.
pub fn inspect_reader<R:Read>(reader:R)->Result<Inspection,Error> {
    let bytes=read_bounded(reader,MAX_BYTES)?;
    let raw:Value=serde_json::from_slice(&bytes).map_err(|_|Error::InvalidJson)?;
    inspect_value_unchecked_size(raw)
}
/// Validate a draft without a float-to-text-to-float conversion. JSON numbers
/// computed during editing must remain bit-exact for history and stale guards.
/// The serialized size limit still applies; this does not write project files.
pub(crate) fn inspect_value(raw:Value)->Result<Inspection,Error> {
    let bytes=serde_json::to_vec(&raw).map_err(|_|Error::InvalidJson)?;
    if bytes.len() as u64>MAX_BYTES{return Err(Error::TooLarge);}
    inspect_value_unchecked_size(raw)
}
fn inspect_value_unchecked_size(raw:Value)->Result<Inspection,Error>{
    let object=raw.as_object().ok_or(Error::InvalidProject("root must be an object"))?;
    let objects=object.get("objects").and_then(Value::as_array).ok_or(Error::InvalidProject("objects must be an array"))?;
    let version=match object.get("version") {None=>None,Some(v)=>Some(v.as_u64().ok_or(Error::InvalidProject("version must be a nonnegative integer"))?)};
    let modules=match object.get("modules") {None=>0,Some(v)=>v.as_array().ok_or(Error::InvalidProject("modules must be an array"))?.len()};
    let(mut sidecar_references,mut inline_references)=(0,0);
    for v in objects {count_refs(v,&mut sidecar_references,&mut inline_references);}
    let summary=Summary{version,objects:objects.len(),modules,sidecar_references,inline_references};
    Ok(Inspection{raw,summary})
}
pub fn inspect_file(path:&Path)->Result<Inspection,Error> {
    let file=File::open(path).map_err(|e|Error::Io(e.kind()))?;inspect_reader(file)
}
#[cfg(test)] mod tests {
    use super::*;
    #[test] fn preserves_unknown_fields_and_reports_assets_without_loading_them() {
        let source=br#"{"version":10,"objects":[{"id":"a","image":"asset:abc","future":{"nested":[1,2]}},{"id":"b","image":"data:image/png;base64,AA=="}],"modules":[{"type":"future"}],"unknown":{"secret":"kept"}}"#;
        let a=inspect_reader(&source[..]).unwrap();
        assert_eq!(*a.summary(),Summary{version:Some(10),objects:2,modules:1,sidecar_references:1,inline_references:1});
        assert_eq!(a.raw()["unknown"]["secret"],"kept");assert_eq!(a.raw()["objects"][0]["future"]["nested"][1],2);
    }
    #[test] fn rejects_invalid_input_and_size_without_silent_defaults() {
        assert_eq!(read_bounded(&b"12345"[..],4),Err(Error::TooLarge));
        assert!(matches!(inspect_reader(&b"{"[..]),Err(Error::InvalidJson)));
        assert!(matches!(inspect_reader(&b"{}"[..]),Err(Error::InvalidProject(_))));
        assert!(matches!(inspect_reader(&br#"{"version":"10","objects":[]}"#[..]),Err(Error::InvalidProject(_))));
        assert!(matches!(inspect_reader(&br#"{"objects":[],"modules":{}}"#[..]),Err(Error::InvalidProject(_))));
    }
    #[test] fn inspects_checked_in_project_fixture_without_compiling_or_modifying_it() {
        let bytes=include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json");
        let inspected=inspect_reader(&bytes[..]).unwrap();let summary=inspected.summary();
        assert_eq!(summary.version,Some(9));assert_eq!(summary.objects,100);
        assert_eq!(summary.inline_references,100);assert_eq!(summary.sidecar_references,0);
        assert!(inspected.raw()["objects"][0]["artMesh"].is_object());
        assert_eq!(inspected.inspect_meshes().unwrap(),MeshSummary{meshes:100,skipped_objects:0,vertices:10000,triangles:16200});
    }
    #[test] fn mesh_inspection_reports_unsupported_and_invalid_without_partial_result() {
        let project=inspect_reader(&br#"{"objects":[{"id":"ok","artMesh":{"schema":1,"vertices":[],"triangles":[]}},{"id":"bad","artMesh":{"schema":2,"vertices":[],"triangles":[]}}]}"#[..]).unwrap();
        assert_eq!(project.inspect_meshes(),Err(MeshError::UnsupportedSchema(1)));
        let invalid=inspect_reader(&br#"{"objects":[{"id":"x","artMesh":{"schema":1,"vertices":[],"triangles":[["x","y","z"]]}}]}"#[..]).unwrap();
        assert_eq!(invalid.inspect_meshes(),Err(MeshError::InvalidTopology));
        let absent=inspect_reader(&br#"{"objects":[{"id":"meshless"}]}"#[..]).unwrap();
        assert_eq!(absent.inspect_meshes().unwrap(),MeshSummary{meshes:0,skipped_objects:1,vertices:0,triangles:0});
    }
    #[test] fn opening_never_modifies_file() {
        let path=std::env::temp_dir().join(format!("native-project-inspect-{}-{:?}.json",std::process::id(),std::thread::current().id()));
        let original=br#"{"objects":[],"future":{"x":42}}"#;
        std::fs::write(&path,original).unwrap();let result=inspect_file(&path).unwrap();
        assert_eq!(result.summary().version,None);assert_eq!(std::fs::read(&path).unwrap(),original);
        std::fs::remove_file(path).unwrap();
    }
}

/// Diagnostic only: checks a v1 sidecar manifest and asset metadata, never
/// reads asset contents or writes the project. References are conservative:
/// every `asset:` string anywhere inside an object counts, including unknown
/// fields. This is not equivalent to the application's active asset selection.
#[derive(Debug,PartialEq,Eq)]
pub struct SidecarSummary {
    pub unique_references:usize,pub index_present:bool,pub indexed:usize,
    pub referenced_in_index:usize,pub missing_from_index:usize,pub unreferenced_entries:usize,
    pub matching_files:usize,pub missing_files:usize,pub wrong_size_files:usize,
}
#[derive(Debug,PartialEq,Eq)]
pub enum SidecarError { Io(io::ErrorKind), InvalidPath, LinkRejected, TooLarge, InvalidJson,
    UnsupportedVersion, InvalidIndex, InvalidFileName, DuplicateId, DuplicateFile }
pub(crate) fn sidecar_dir(project:&Path)->Result<std::path::PathBuf,SidecarError> {
    let name=project.file_name().and_then(|x|x.to_str()).ok_or(SidecarError::InvalidPath)?;
    // Match src-tauri's asset_dir, including the successive suffix removals.
    let stem=name.strip_suffix(".yappy.json").unwrap_or(name);
    let stem=stem.strip_suffix(".json").unwrap_or(stem);
    let parent=project.parent().filter(|p|!p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    Ok(parent.join(format!("{stem}.assets")))
}
pub(crate) fn is_link(meta:&std::fs::Metadata)->bool {
    if meta.file_type().is_symlink(){return true;}
    #[cfg(windows)] {use std::os::windows::fs::MetadataExt; if meta.file_attributes() & 0x400 != 0 {return true;}}
    false
}
fn reference_ids(v:&Value,ids:&mut std::collections::BTreeSet<String>) {
    match v {
        Value::String(s)=>if let Some(id)=s.strip_prefix("asset:") {if !id.is_empty(){ids.insert(id.to_owned());}},
        Value::Array(a)=>for v in a {reference_ids(v,ids)},
        Value::Object(o)=>for v in o.values(){reference_ids(v,ids)},
        _=>{},
    }
}
pub(crate) fn safe_asset_filename(name:&str)->bool {
    // Writer generates ASCII alphanumerics, '-' and '_' plus a single extension.
    if name.is_empty() || name.contains("..") || name.ends_with('.') ||
       !name.bytes().all(|b|b.is_ascii_alphanumeric() || matches!(b,b'-'|b'_'|b'.')) {return false;}
    let stem=name.split('.').next().unwrap_or("").to_ascii_uppercase();
    if matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL") {return false;}
    if stem.len()==4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && matches!(stem.as_bytes()[3],b'1'..=b'9') {return false;}
    true
}
impl Inspection {
    pub fn inspect_sidecar(&self,project:&Path)->Result<SidecarSummary,SidecarError> {
        use std::collections::{BTreeSet,HashSet};
        let mut refs=BTreeSet::new();
        for object in self.raw["objects"].as_array().expect("validated at inspection") {reference_ids(object,&mut refs);}
        let mut result=SidecarSummary{unique_references:refs.len(),index_present:false,indexed:0,
            referenced_in_index:0,missing_from_index:refs.len(),unreferenced_entries:0,
            matching_files:0,missing_files:0,wrong_size_files:0};
        let dir=sidecar_dir(project)?;
        let metadata=match std::fs::symlink_metadata(&dir) {Ok(m)=>m,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(result),Err(e)=>return Err(SidecarError::Io(e.kind()))};
        if is_link(&metadata){return Err(SidecarError::LinkRejected);}
        if !metadata.is_dir(){return Err(SidecarError::InvalidPath);}
        let index=dir.join("index.json");
        let metadata=match std::fs::symlink_metadata(&index) {Ok(m)=>m,Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(result),Err(e)=>return Err(SidecarError::Io(e.kind()))};
        if is_link(&metadata){return Err(SidecarError::LinkRejected);}
        if !metadata.is_file(){return Err(SidecarError::InvalidPath);}
        let file=File::open(&index).map_err(|e|SidecarError::Io(e.kind()))?;
        let bytes=read_bounded(file,MAX_BYTES).map_err(|e|match e {Error::TooLarge=>SidecarError::TooLarge,Error::Io(k)=>SidecarError::Io(k),_=>SidecarError::InvalidIndex})?;
        let data:Value=serde_json::from_slice(&bytes).map_err(|_|SidecarError::InvalidJson)?;
        if data.get("version").and_then(Value::as_u64)!=Some(1){return Err(SidecarError::UnsupportedVersion);}
        let entries=data.get("assets").and_then(Value::as_array).ok_or(SidecarError::InvalidIndex)?;
        let mut ids=HashSet::new();let mut files=HashSet::new();
        // Validate the complete index before checking any referenced filenames.
        let mut validated=Vec::new();
        for entry in entries {
            let id=entry.get("id").and_then(Value::as_str).filter(|s|!s.is_empty()).ok_or(SidecarError::InvalidIndex)?;
            let name=entry.get("file").and_then(Value::as_str).ok_or(SidecarError::InvalidIndex)?;
            let size=entry.get("size").and_then(Value::as_u64).ok_or(SidecarError::InvalidIndex)?;
            if !entry.get("name").is_some_and(Value::is_string) || !entry.get("mime").is_some_and(Value::is_string) {return Err(SidecarError::InvalidIndex);}
            if !safe_asset_filename(name){return Err(SidecarError::InvalidFileName);}
            if !ids.insert(id){return Err(SidecarError::DuplicateId);}
            // Portable case-insensitive check prevents collisions on Windows.
            if !files.insert(name.to_ascii_lowercase()){return Err(SidecarError::DuplicateFile);}
            validated.push((id,name,size));
        }
        result.index_present=true;result.indexed=validated.len();
        for (id,name,size) in validated {
            if !refs.contains(id){result.unreferenced_entries+=1;continue;}
            result.referenced_in_index+=1;
            match std::fs::symlink_metadata(dir.join(name)) {
                Err(e) if e.kind()==io::ErrorKind::NotFound=>result.missing_files+=1,
                Err(e)=>return Err(SidecarError::Io(e.kind())),
                Ok(m) if is_link(&m)=>return Err(SidecarError::LinkRejected),
                Ok(m) if !m.is_file()=>return Err(SidecarError::InvalidPath),
                Ok(m) if m.len()!=size=>result.wrong_size_files+=1,
                Ok(_)=>result.matching_files+=1,
            }
        }
        result.missing_from_index=result.unique_references-result.referenced_in_index;
        Ok(result)
    }
}

#[cfg(test)] mod sidecar_tests {
    use super::*;
    use std::time::{SystemTime,UNIX_EPOCH};
    fn dir()->std::path::PathBuf {
        let p=std::env::temp_dir().join(format!("yappy-sidecar-test-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&p).unwrap();p
    }
    fn entry(id:&str,file:&str,size:u64)->Value {serde_json::json!({"id":id,"file":file,"size":size,"name":"asset.png","mime":"image/png"})}
    #[test] fn exact_sidecar_name_matches_existing_application() {
        assert_eq!(sidecar_dir(Path::new("models/rig.yappy.json")).unwrap(),Path::new("models/rig.assets"));
        assert_eq!(sidecar_dir(Path::new("rig.json")).unwrap(),Path::new("./rig.assets"));
        assert_eq!(sidecar_dir(Path::new("rig.yappy.json.json")).unwrap(),Path::new("./rig.yappy.json.assets"));
    }
    #[test] fn reports_missing_unindexed_wrong_size_without_touching_sources() {
        let root=dir();let project=root.join("model.yappy.json");let folder=root.join("model.assets");
        let original=br#"{"objects":[{"image":"asset:a","mask":"asset:b","unknown":{"future":"asset:c"}},{"image":"asset:a"}]}"#;
        std::fs::write(&project,original).unwrap();let inspected=inspect_file(&project).unwrap();
        let absent=inspected.inspect_sidecar(&project).unwrap();assert!(!absent.index_present);assert_eq!(absent.missing_from_index,3);
        std::fs::create_dir(&folder).unwrap();std::fs::write(folder.join("a.png"),b"ABC").unwrap();std::fs::write(folder.join("c.png"),b"XY").unwrap();
        let index=serde_json::json!({"version":1,"assets":[entry("a","a.png",3),entry("b","b.png",4),entry("c","c.png",4),entry("unused","extra.png",1)]});
        let contents=serde_json::to_vec(&index).unwrap();std::fs::write(folder.join("index.json"),&contents).unwrap();
        let summary=inspected.inspect_sidecar(&project).unwrap();
        assert_eq!(summary,SidecarSummary{unique_references:3,index_present:true,indexed:4,referenced_in_index:3,missing_from_index:0,unreferenced_entries:1,matching_files:1,missing_files:1,wrong_size_files:1});
        assert_eq!(std::fs::read(&project).unwrap(),original);assert_eq!(std::fs::read(folder.join("index.json")).unwrap(),contents);assert_eq!(std::fs::read(folder.join("a.png")).unwrap(),b"ABC");
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test] fn rejects_malformed_unsupported_and_unsafe_entries() {
        let root=dir();let p=root.join("m.json");let d=root.join("m.assets");std::fs::create_dir(&d).unwrap();
        let data=inspect_reader(&br#"{"objects":[{"image":"asset:a"}]}"#[..]).unwrap();
        for invalid in ["../outside.png","C:other","dir/file.png","dir\\file.png","NUL.png","CON","a..png","asset."] {
            std::fs::write(d.join("index.json"),serde_json::to_vec(&serde_json::json!({"version":1,"assets":[entry("a",invalid,0)]})).unwrap()).unwrap();
            assert_eq!(data.inspect_sidecar(&p),Err(SidecarError::InvalidFileName),"{invalid}");
        }
        let mut index=serde_json::json!({"version":1,"assets":[entry("a","a.png",1),entry("a","b.png",1)]});
        std::fs::write(d.join("index.json"),serde_json::to_vec(&index).unwrap()).unwrap();assert_eq!(data.inspect_sidecar(&p),Err(SidecarError::DuplicateId));
        index=serde_json::json!({"version":1,"assets":[entry("a","a.png",1),entry("b","A.PNG",1)]});
        std::fs::write(d.join("index.json"),serde_json::to_vec(&index).unwrap()).unwrap();assert_eq!(data.inspect_sidecar(&p),Err(SidecarError::DuplicateFile));
        std::fs::write(d.join("index.json"),b"{\"version\":2,\"assets\":[]}").unwrap();assert_eq!(data.inspect_sidecar(&p),Err(SidecarError::UnsupportedVersion));
        std::fs::write(d.join("index.json"),b"{").unwrap();assert_eq!(data.inspect_sidecar(&p),Err(SidecarError::InvalidJson));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[cfg(unix)] #[test] fn refuses_linked_sidecar_and_manifest() {
        use std::os::unix::fs::symlink;
        let root=dir();let p=root.join("m.json");let folder=root.join("m.assets");let other=root.join("other");std::fs::create_dir(&other).unwrap();
        let data=inspect_reader(&br#"{"objects":[]}"#[..]).unwrap();symlink(&other,&folder).unwrap();assert_eq!(data.inspect_sidecar(&p),Err(SidecarError::LinkRejected));
        std::fs::remove_file(&folder).unwrap();std::fs::create_dir(&folder).unwrap();symlink(other.join("index.json"),folder.join("index.json")).unwrap();
        assert_eq!(data.inspect_sidecar(&p),Err(SidecarError::LinkRejected));std::fs::remove_dir_all(root).unwrap();
    }
}
