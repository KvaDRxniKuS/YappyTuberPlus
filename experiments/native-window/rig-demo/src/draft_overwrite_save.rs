//! Overwrite save for an opened project (the native Save path).
//! The source is replaced only while `still_opened` accepts its current bytes,
//! so a file changed after opening is never replaced. New bytes go to a staging
//! file next to it (`<name>.partial`, never reused), are read back and checked,
//! and the source is checked again just before the rename. Any failure removes
//! the stage and leaves the source as it was. Save As stays a copy
//! (`draft_copy_create`). A short window between the last check and the rename
//! remains, as in the copy path.
use std::{fs,io::{self,Write},path::{Path,PathBuf}};

#[derive(Debug,PartialEq)]
/// `Unverified`: the rename happened but the re-read differs; the old content is gone.
pub enum SaveError {SourceChanged,StageExists,Read(io::ErrorKind),Write(io::ErrorKind),Verification,Publish(io::ErrorKind),Unverified}

/// Staging file next to the source: `<name>.partial`.
pub fn stage_path(source:&Path)->PathBuf {
    let mut name=source.file_name().map(|n|n.to_os_string()).unwrap_or_default();
    name.push(".partial");
    source.with_file_name(name)
}

fn source_is_opened<F:Fn(&[u8])->bool>(source:&Path,still_opened:&F)->Result<bool,SaveError> {
    let current=fs::read(source).map_err(|e|SaveError::Read(e.kind()))?;
    Ok(still_opened(&current))
}

/// Replace `source` with `bytes`, but only if `still_opened` accepts its
/// current contents (for example: the JSON still equals the opened project).
pub fn save_over_source<F:Fn(&[u8])->bool>(source:&Path,still_opened:F,bytes:&[u8])->Result<(),SaveError> {
    save_over_source_with(source,still_opened,bytes,||{})
}

fn save_over_source_with<F:Fn(&[u8])->bool,H:FnOnce()>(source:&Path,still_opened:F,bytes:&[u8],before_publish:H)->Result<(),SaveError> {
    if !source_is_opened(source,&still_opened)? {return Err(SaveError::SourceChanged);}
    let stage=stage_path(source);
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&stage).map_err(|e|{
        if e.kind()==io::ErrorKind::AlreadyExists {SaveError::StageExists} else {SaveError::Write(e.kind())}
    })?;
    let written=file.write_all(bytes).and_then(|_|file.sync_all());
    drop(file);
    if let Err(e)=written {let _=fs::remove_file(&stage);return Err(SaveError::Write(e.kind()));}
    match fs::read(&stage) {
        Ok(back) if back==bytes=>{},
        _=>{let _=fs::remove_file(&stage);return Err(SaveError::Verification);},
    }
    before_publish();
    match source_is_opened(source,&still_opened) {
        Ok(true)=>{},
        Ok(false)=>{let _=fs::remove_file(&stage);return Err(SaveError::SourceChanged);},
        Err(e)=>{let _=fs::remove_file(&stage);return Err(e);},
    }
    if let Err(e)=fs::rename(&stage,source) {let _=fs::remove_file(&stage);return Err(SaveError::Publish(e.kind()));}
    match fs::read(source) {
        Ok(back) if back==bytes=>Ok(()),
        _=>Err(SaveError::Unverified),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64,Ordering};
    static NEXT:AtomicU64=AtomicU64::new(0);
    fn dir()->PathBuf {
        let d=std::env::temp_dir().join(format!("yappy-overwrite-save-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&d).unwrap();
        d
    }
    #[test] fn overwrites_when_source_is_still_opened(){
        let root=dir();let source=root.join("p.yappy.json");fs::write(&source,b"old").unwrap();
        let opened:&[u8]=b"old";
        save_over_source(&source,|b|b==opened,b"new").unwrap();
        assert_eq!(fs::read(&source).unwrap(),b"new");assert!(!stage_path(&source).exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test] fn refuses_when_source_changed_since_open(){
        let root=dir();let source=root.join("p.yappy.json");fs::write(&source,b"changed").unwrap();
        let opened:&[u8]=b"old";
        assert_eq!(save_over_source(&source,|b|b==opened,b"new"),Err(SaveError::SourceChanged));
        assert_eq!(fs::read(&source).unwrap(),b"changed");assert!(!stage_path(&source).exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test] fn existing_stage_is_never_overwritten(){
        let root=dir();let source=root.join("p.yappy.json");fs::write(&source,b"old").unwrap();
        let stage=stage_path(&source);fs::write(&stage,b"other").unwrap();
        let opened:&[u8]=b"old";
        assert_eq!(save_over_source(&source,|b|b==opened,b"new"),Err(SaveError::StageExists));
        assert_eq!(fs::read(&source).unwrap(),b"old");assert_eq!(fs::read(&stage).unwrap(),b"other");
        fs::remove_dir_all(root).unwrap();
    }
    #[test] fn source_changed_during_staging_keeps_the_other_write_and_removes_stage(){
        let root=dir();let source=root.join("p.yappy.json");fs::write(&source,b"old").unwrap();
        let other=source.clone();let opened:&[u8]=b"old";
        let result=save_over_source_with(&source,|b|b==opened,b"new",move||{fs::write(&other,b"someone else").unwrap();});
        assert_eq!(result,Err(SaveError::SourceChanged));
        assert_eq!(fs::read(&source).unwrap(),b"someone else");assert!(!stage_path(&source).exists());
        fs::remove_dir_all(root).unwrap();
    }
}
