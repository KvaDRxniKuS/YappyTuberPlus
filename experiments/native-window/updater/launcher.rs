//! Create the optional DX12 launcher without changing an existing user file.
use std::{env,fs,io::{self,Read,Write},os::windows::fs::MetadataExt,path::{Path,PathBuf}};
/// Create only a missing launcher; never change a pre-existing file/link.
/// The bytes are compiled into the selected manager, not downloaded separately.
pub(crate) fn ensure_dx12_launcher(root:&Path)->io::Result<bool>{
    write_launcher(root,include_bytes!("START-NATIVE-DX12.bat"))
}
/// Version-local launcher starts the executable in this exact directory.
pub(crate) fn ensure_version_launcher(version:&Path)->io::Result<bool>{
    write_launcher(version,include_bytes!("START-LOCAL-DX12.bat"))
}
fn write_launcher(root:&Path,bytes:&[u8])->io::Result<bool>{
    let path=root.join("START-NATIVE-DX12.bat");
    let mut file=match fs::OpenOptions::new().write(true).create_new(true).open(&path){
        Ok(file)=>file,
        Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>return Ok(false),
        Err(e)=>return Err(e),
    };
    file.write_all(bytes)?;
    file.flush()?;drop(file);
    // Preserve an Internet origin indication, as with installed batch files.
    // Some filesystems do not support alternate streams: report, do not bypass
    // security software or treat this as an antivirus verdict.
    let mut stream=path.as_os_str().to_os_string();stream.push(":Zone.Identifier");
    if let Err(e)=(||->io::Result<()>{
        let mut file=fs::OpenOptions::new().write(true).create_new(true).open(PathBuf::from(stream))?;
        file.write_all(b"[ZoneTransfer]\r\nZoneId=3\r\n")?;file.flush()
    })(){eprintln!("Warning: could not mark DX12 launcher Internet-zone origin: {e}");}
    Ok(true)
}

#[derive(Debug,PartialEq,Eq)]
pub(crate) enum Migration {Created,AlreadyPresent,NotManaged}
fn ordinary(path:&Path,directory:bool)->io::Result<bool>{
    let m=fs::symlink_metadata(path)?;
    Ok(!m.file_type().is_symlink() && m.file_attributes()&0x400==0 && if directory {m.is_dir()} else {m.is_file()})
}
fn read_small(path:&Path,limit:u64)->io::Result<Option<String>>{
    if !ordinary(path,false)? {return Ok(None);}
    let mut bytes=Vec::new();fs::File::open(path)?.take(limit+1).read_to_end(&mut bytes)?;
    if bytes.len() as u64>limit {return Ok(None);}
    Ok(String::from_utf8(bytes).ok())
}
fn valid_tag(s:&str)->bool {
    let Some(rest)=s.strip_prefix("native-test-e287965b-") else{return false;};
    let mut parts=rest.split('-');let valid=|p:&str|!p.is_empty() && p.len()<=20 && p.bytes().all(|b|b.is_ascii_digit());
    matches!((parts.next(),parts.next(),parts.next()),(Some(a),Some(b),None) if valid(a)&&valid(b))
}
/// Only an executable inside the selected, marked updater installation may
/// create the launcher. Inspection/CLI calls do not invoke this function.
pub(crate) fn migrate_for_program(exe:&Path)->io::Result<Migration>{
    if exe.file_name().and_then(|s|s.to_str()).is_none_or(|s|!s.eq_ignore_ascii_case("ui-surface.exe")) {return Ok(Migration::NotManaged);}
    let Some(version)=exe.parent() else{return Ok(Migration::NotManaged)};
    let Some(tag)=version.file_name().and_then(|s|s.to_str()) else{return Ok(Migration::NotManaged)};
    if !valid_tag(tag) {return Ok(Migration::NotManaged);}
    let Some(versions)=version.parent() else{return Ok(Migration::NotManaged)};
    let Some(home)=versions.parent() else{return Ok(Migration::NotManaged)};
    let Some(root)=home.parent() else{return Ok(Migration::NotManaged)};
    if versions.file_name().is_none_or(|s|s!="versions") || home.file_name().is_none_or(|s|s!=".yappytuber-native-test") {return Ok(Migration::NotManaged);}
    for path in [root,home,versions,version] {if !ordinary(path,true)? {return Ok(Migration::NotManaged);}}
    if !ordinary(exe,false)? {return Ok(Migration::NotManaged);}
    if read_small(&home.join(".yappytuber-native-test-owner"),128)?.as_deref()!=Some("YappyTuberPlus native prototype updater v1") ||
       read_small(&home.join("current.txt"),128)?.as_deref()!=Some(tag) {return Ok(Migration::NotManaged);}
    let local_created=ensure_version_launcher(version)?;
    Ok(if local_created {Migration::Created}else{Migration::AlreadyPresent})
}
pub(crate) fn migrate_current_program()->io::Result<Migration>{migrate_for_program(&env::current_exe()?)}
#[cfg(test)] mod tests {
    use super::*;
    use std::time::{SystemTime,UNIX_EPOCH};
    fn root()->PathBuf {
        use std::sync::atomic::{AtomicU64,Ordering};
        static NEXT:AtomicU64=AtomicU64::new(0);
        for _ in 0..100 {
            let n=NEXT.fetch_add(1,Ordering::Relaxed);
            let dir=env::temp_dir().join(format!("yappy-launcher-test-{}-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),n));
            match fs::create_dir(&dir) {Ok(())=>return dir,Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,Err(e)=>panic!("test directory: {e}")}
        }
        panic!("could not create unique test directory")
    }
    #[test] fn launcher_is_created_once_and_never_overwrites_user_file(){
        let dir=root();let file=dir.join("START-NATIVE-DX12.bat");
        assert!(ensure_dx12_launcher(&dir).unwrap());
        assert_eq!(fs::read(&file).unwrap(),include_bytes!("START-NATIVE-DX12.bat"));
        fs::write(&file,b"user data").unwrap();
        assert!(!ensure_dx12_launcher(&dir).unwrap());assert_eq!(fs::read(&file).unwrap(),b"user data");
        fs::remove_file(file).unwrap();fs::remove_dir(dir).unwrap();
    }
    #[test] fn migration_only_runs_for_selected_marked_installation(){
        let dir=root();let home=dir.join(".yappytuber-native-test");
        let tag="native-test-e287965b-123-1";let version=home.join("versions").join(tag);
        fs::create_dir_all(&version).unwrap();let exe=version.join("ui-surface.exe");fs::write(&exe,b"test").unwrap();
        assert_eq!(migrate_for_program(&dir.join("other.exe")).unwrap(),Migration::NotManaged);
        fs::write(home.join(".yappytuber-native-test-owner"),"not owner").unwrap();fs::write(home.join("current.txt"),tag).unwrap();
        assert_eq!(migrate_for_program(&exe).unwrap(),Migration::NotManaged);
        fs::write(home.join(".yappytuber-native-test-owner"),"YappyTuberPlus native prototype updater v1").unwrap();
        fs::write(home.join("current.txt"),"native-test-e287965b-456-1").unwrap();
        assert_eq!(migrate_for_program(&exe).unwrap(),Migration::NotManaged);
        fs::write(home.join("current.txt"),tag).unwrap();assert_eq!(migrate_for_program(&exe).unwrap(),Migration::Created);
        assert_eq!(migrate_for_program(&exe).unwrap(),Migration::AlreadyPresent);
        fs::remove_dir_all(dir).unwrap();
    }
}
