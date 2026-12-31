//! Overwrite save for an opened project (the native Save and autosave path).
//! The source is replaced only while it still matches the bytes read at open.
//! New bytes go to a staging file next to it, are read back, and are checked
//! against the source again just before the rename. Save As stays a copy
//! (`draft_copy_create`). Not connected to the UI yet. A short window between
//! the last check and the rename remains, as in the copy path.
use std::{fs,io::{self,Write},path::{Path,PathBuf}};

#[derive(Debug,PartialEq)]
pub enum SaveError {SourceChanged,StageExists,Read(io::ErrorKind),Write(io::ErrorKind),Verification,Publish(io::ErrorKind)}

/// Staging file next to the source: `<name>.partial`. Never reused.
pub fn stage_path(source:&Path)->PathBuf {
    let mut name=source.file_name().map(|n|n.to_os_string()).unwrap_or_default();
    name.push(".partial");
    source.with_file_name(name)
}

fn matches_bytes(path:&Path,expected:&[u8])->Result<bool,SaveError> {
    let current=fs::read(path).map_err(|e|SaveError::Read(e.kind()))?;
    Ok(current==expected)
}

/// Replace `source` with `bytes`, but only if it still equals `opened`.
pub fn save_over_source(source:&Path,opened:&[u8],bytes:&[u8])->Result<(),SaveError> {
    save_over_source_with(source,opened,bytes,||{})
}

fn save_over_source_with<H:FnOnce()>(source:&Path,opened:&[u8],bytes:&[u8],before_publish:H)->Result<(),SaveError> {
    if !matches_bytes(source,opened)? {return Err(SaveError::SourceChanged);}
    let stage=stage_path(source);
    let mut file=fs::OpenOptions::new().write(true).create_new(true).open(&stage).map_err(|e|{
        if e.kind()==io::ErrorKind::AlreadyExists {SaveError::StageExists} else {SaveError::Write(e.kind())}
    })?;
    let written=file.write_all(bytes).and_then(|_|file.sync_all());
    drop(file);
    if let Err(e)=written {let _=fs::remove_file(&stage);return Err(SaveError::Write(e.kind()));}
    match matches_bytes(&stage,bytes) {
        Ok(true)=>{},
        _=>{let _=fs::remove_file(&stage);return Err(SaveError::Verification);},
    }
    before_publish();
    match matches_bytes(source,opened) {
        Ok(true)=>{},
        Ok(false)=>{let _=fs::remove_file(&stage);return Err(SaveError::SourceChanged);},
        Err(e)=>{let _=fs::remove_file(&stage);return Err(e);},
    }
    if let Err(e)=fs::rename(&stage,source) {let _=fs::remove_file(&stage);return Err(SaveError::Publish(e.kind()));}
    if !matches_bytes(source,bytes)? {return Err(SaveError::Verification);}
    Ok(())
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
    #[test] fn overwrites_when_source_still_matches_opened_bytes(){
        let root=dir();let source=root.join("p.yappy.json");fs::write(&source,b"old").unwrap();
        save_over_source(&source,b"old",b"new").unwrap();
        assert_eq!(fs::read(&source).unwrap(),b"new");assert!(!stage_path(&source).exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test] fn refuses_when_source_changed_since_open(){
        let root=dir();let source=root.join("p.yappy.json");fs::write(&source,b"changed").unwrap();
        assert_eq!(save_over_source(&source,b"old",b"new"),Err(SaveError::SourceChanged));
        assert_eq!(fs::read(&source).unwrap(),b"changed");assert!(!stage_path(&source).exists());
        fs::remove_dir_all(root).unwrap();
    }
    #[test] fn existing_stage_is_never_overwritten(){
        let root=dir();let source=root.join("p.yappy.json");fs::write(&source,b"old").unwrap();
        let stage=stage_path(&source);fs::write(&stage,b"other").unwrap();
        assert_eq!(save_over_source(&source,b"old",b"new"),Err(SaveError::StageExists));
        assert_eq!(fs::read(&source).unwrap(),b"old");assert_eq!(fs::read(&stage).unwrap(),b"other");
        fs::remove_dir_all(root).unwrap();
    }
    #[test] fn source_changed_during_staging_keeps_the_other_write_and_removes_stage(){
        let root=dir();let source=root.join("p.yappy.json");fs::write(&source,b"old").unwrap();
        let other=source.clone();
        let result=save_over_source_with(&source,b"old",b"new",move||{fs::write(&other,b"someone else").unwrap();});
        assert_eq!(result,Err(SaveError::SourceChanged));
        assert_eq!(fs::read(&source).unwrap(),b"someone else");assert!(!stage_path(&source).exists());
        fs::remove_dir_all(root).unwrap();
    }
}
