//! Transactional selection for the deliberately limited read-only preview.
use crate::fixture_preview::{self,FixtureGeometry};
use std::{path::Path,rc::Rc};
#[derive(Default)]
pub struct PreviewSource {project:Option<Rc<FixtureGeometry>>}
impl PreviewSource {
    pub fn current(&self)->Option<Rc<FixtureGeometry>> {self.project.clone()}
    pub fn load(&mut self,path:&Path)->Result<(),String> {
        let next=fixture_preview::from_file(path)?;
        self.project=Some(Rc::new(next));Ok(())
    }
    pub fn replace(&mut self,geometry:FixtureGeometry) {self.project=Some(Rc::new(geometry));}
    pub fn clear(&mut self) {self.project=None;}
}
#[cfg(test)] mod tests {
    use super::*;
    use std::{fs,time::{SystemTime,UNIX_EPOCH}};
    #[test] fn failed_selection_preserves_previous_and_leaves_file_unchanged() {
        let path=std::env::temp_dir().join(format!("yappy-select-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        let bytes=include_bytes!("../../../../benchmarks/mesh-stress-100x100.yappy.json");
        fs::write(&path,bytes).unwrap();let mut s=PreviewSource::default();s.load(&path).unwrap();
        let old=s.current().unwrap();assert_eq!(fs::read(&path).unwrap(),bytes);
        fs::write(&path,b"{invalid").unwrap();assert!(s.load(&path).is_err());
        assert!(Rc::ptr_eq(&old,&s.current().unwrap()));assert_eq!(fs::read(&path).unwrap(),b"{invalid");
        s.clear();assert!(s.current().is_none());fs::remove_file(path).unwrap();
    }
}
