//! Transactional selection for the deliberately limited read-only preview.
use crate::fixture_preview::{self,FixtureGeometry};
use std::{fs::File,io::Read,path::Path,rc::Rc};
#[derive(Default)]
pub struct PreviewSource {project:Option<Rc<FixtureGeometry>>}
impl PreviewSource {
    pub fn current(&self)->Option<Rc<FixtureGeometry>> {self.project.clone()}
    /// Returns true for an exact copy of the built-in fixture. Read once so a
    /// changing file cannot be identified as one scene while rendering another.
    pub fn load(&mut self,path:&Path)->Result<bool,String> {
        let bytes=read_file(path)?;self.load_bytes(&bytes)
    }
    pub fn load_bytes(&mut self,bytes:&[u8])->Result<bool,String> {
        let next=fixture_preview::from_bytes(bytes)?;
        let fixture=bytes==include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json");
        if !fixture {self.project=Some(Rc::new(next));}
        Ok(fixture)
    }
    pub fn replace(&mut self,geometry:FixtureGeometry) {self.project=Some(Rc::new(geometry));}
    pub fn clear(&mut self) {self.project=None;}
}
pub fn read_file(path:&Path)->Result<Vec<u8>,String>{
    let file=File::open(path).map_err(|e|format!("project open: {:?}",e.kind()))?;
    let mut bytes=Vec::new();file.take(64*1024*1024+1).read_to_end(&mut bytes).map_err(|e|format!("project read: {:?}",e.kind()))?;
    if bytes.len()>64*1024*1024 {return Err("project exceeds 64 MiB read budget".into());}Ok(bytes)
}
#[cfg(test)] mod tests {
    use super::*;
    use std::{fs,time::{SystemTime,UNIX_EPOCH}};
    #[test] fn failed_selection_preserves_previous_and_leaves_file_unchanged() {
        let path=std::env::temp_dir().join(format!("yappy-select-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        let bytes=include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json");
        fs::write(&path,bytes).unwrap();let mut s=PreviewSource::default();
        let mut other:serde_json::Value=serde_json::from_slice(bytes).unwrap();other["name"]=serde_json::json!("other");
        let other=serde_json::to_vec(&other).unwrap();fs::write(&path,&other).unwrap();assert!(!s.load(&path).unwrap());
        let old=s.current().unwrap();assert_eq!(fs::read(&path).unwrap(),other);
        fs::write(&path,b"{invalid").unwrap();assert!(s.load(&path).is_err());
        assert!(Rc::ptr_eq(&old,&s.current().unwrap()));assert_eq!(fs::read(&path).unwrap(),b"{invalid");
        s.clear();assert!(s.current().is_none());fs::write(&path,bytes).unwrap();assert!(s.load(&path).unwrap());assert!(s.current().is_none());fs::remove_file(path).unwrap();
    }
}
