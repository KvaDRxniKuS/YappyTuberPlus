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
#[derive(Debug,PartialEq,Eq)]
pub struct Summary {pub version:Option<u64>,pub objects:usize,pub modules:usize,pub sidecar_references:usize,pub inline_references:usize}
pub struct Inspection { raw:Value, summary:Summary }
impl Inspection {
    pub fn summary(&self)->&Summary {&self.summary}
    /// Untouched semantic JSON, not a supported serialization/save format.
    pub fn raw(&self)->&Value {&self.raw}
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
    }
    #[test] fn opening_never_modifies_file() {
        let path=std::env::temp_dir().join(format!("native-project-inspect-{}-{:?}.json",std::process::id(),std::thread::current().id()));
        let original=br#"{"objects":[],"future":{"x":42}}"#;
        std::fs::write(&path,original).unwrap();let result=inspect_file(&path).unwrap();
        assert_eq!(result.summary().version,None);assert_eq!(std::fs::read(&path).unwrap(),original);
        std::fs::remove_file(path).unwrap();
    }
}
