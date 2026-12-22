//! Minimal Windows bootstrap for the isolated test build. No dependencies.
//! Update logic is a local PowerShell command, not a downloaded script. This
//! executable never changes PowerShell policy, antivirus or SmartScreen settings.
use std::{env,ffi::{OsStr,OsString,c_void},fs,io::{self,Write},os::windows::ffi::OsStrExt,path::{Path,PathBuf},process::{Command,ExitCode}};
const PREFIX:&str="native-test-e287965b-";
#[link(name="shell32")]
unsafe extern "system" {fn ShellExecuteW(window:*mut c_void,operation:*const u16,file:*const u16,parameters:*const u16,directory:*const u16,show:i32)->isize;}
fn wide(s:&OsStr)->Vec<u16>{s.encode_wide().chain(std::iter::once(0)).collect()}
fn root()->Result<PathBuf,String>{env::current_exe().ok().and_then(|p|p.parent().map(Path::to_path_buf)).ok_or("Cannot locate updater directory".into())}
fn valid_tag(s:&str)->bool {
    let Some(rest)=s.strip_prefix(PREFIX) else{return false;};
    let mut parts=rest.split('-');
    let valid=|p:&str|!p.is_empty() && p.len()<=20 && p.bytes().all(|b|b.is_ascii_digit());
    matches!((parts.next(),parts.next(),parts.next()),(Some(a),Some(b),None) if valid(a)&&valid(b))
}
fn selected_dir(root:&Path)->Result<PathBuf,String>{
    let updater=root.join(".yappytuber-native-test");let pointer=updater.join("current.txt");
    if !pointer.exists(){return Ok(root.to_path_buf());}
    let meta=fs::symlink_metadata(&pointer).map_err(|e|e.to_string())?;
    if meta.len()>128 || meta.file_type().is_symlink(){return Err("Invalid version pointer".into());}
    let tag=fs::read_to_string(&pointer).map_err(|e|e.to_string())?;
    if !valid_tag(&tag){return Err("Invalid version identifier".into());}
    Ok(updater.join("versions").join(tag))
}
fn start(root:&Path,probe:Option<&str>)->Result<(),String>{
    let program=selected_dir(root)?.join(if probe.is_some(){"present-probe.exe"}else{"ui-surface.exe"});
    if !program.is_file(){return Err("Program not found. Run UPDATE-NATIVE-TEST.bat.".into());}
    if let Some(win)=env::var_os("WINDIR"){env::set_var("NATIVE_UI_FONT",PathBuf::from(win).join("Fonts").join("arial.ttf"));}
    let parent=program.parent().ok_or("Invalid program directory")?;
    let open=wide(OsStr::new("open"));let path=wide(program.as_os_str());let dir=wide(parent.as_os_str());
    let params=probe.map(|p|wide(OsStr::new(p)));
    // Do not bypass Windows security checks on downloaded executables.
    let result=unsafe{ShellExecuteW(std::ptr::null_mut(),open.as_ptr(),path.as_ptr(),params.as_ref().map_or(std::ptr::null(),|p|p.as_ptr()),dir.as_ptr(),1)};
    if result<=32 {return Err(format!("Windows could not open the program (code {result})"));}Ok(())
}
fn update_latest(root:PathBuf)->Result<(),String>{
    let directory=selected_dir(&root)?;
    let manager=directory.join("native-test-manager.exe");
    let this=env::current_exe().map_err(|e|e.to_string())?;
    if directory.join("updater-protocol-2.txt").is_file() && manager.is_file() && fs::canonicalize(&manager).ok()!=fs::canonicalize(&this).ok() {
        let status=Command::new(manager).arg("update-delegated").env("YAPPY_NATIVE_DELEGATE_ROOT",&root).status().map_err(|e|e.to_string())?;
        return if status.success(){Ok(())}else{Err(format!("Update failed: {status}"))};
    }
    update(root)
}
fn delegated_update()->Result<(),String>{
    let root=PathBuf::from(env::var_os("YAPPY_NATIVE_DELEGATE_ROOT").ok_or("Missing update root")?);
    let expected=selected_dir(&root)?.join("native-test-manager.exe");
    let this=env::current_exe().map_err(|e|e.to_string())?;
    if fs::canonicalize(expected).ok()!=fs::canonicalize(this).ok(){return Err("Invalid update delegation".into());}
    update(root)
}
/// Create only a missing launcher; never change a pre-existing file/link.
/// The bytes are compiled into the selected manager, not downloaded separately.
fn ensure_dx12_launcher(root:&Path)->io::Result<bool>{
    let path=root.join("START-NATIVE-DX12.bat");
    let mut file=match fs::OpenOptions::new().write(true).create_new(true).open(&path){
        Ok(file)=>file,
        Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>return Ok(false),
        Err(e)=>return Err(e),
    };
    file.write_all(include_bytes!("START-NATIVE-DX12.bat"))?;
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
fn update(root:PathBuf)->Result<(),String>{
    let status=Command::new("powershell.exe")
        .args(["-NoLogo","-NoProfile","-NonInteractive","-Command",include_str!("update.ps1")])
        .env("YAPPY_NATIVE_UPDATER_ROOT",&root).status().map_err(|e|format!("Cannot start Windows PowerShell: {e}"))?;
    if !status.success(){return Err(format!("Update failed: {status}"));}
    match ensure_dx12_launcher(&root) {
        Ok(true)=>println!("Created START-NATIVE-DX12.bat next to the updater."),
        Ok(false)=>println!("START-NATIVE-DX12.bat already exists; left unchanged."),
        Err(e)=>eprintln!("Warning: could not create START-NATIVE-DX12.bat: {e}"),
    }
    Ok(())
}
fn main()->ExitCode {
    let args:Vec<OsString>=env::args_os().skip(1).collect();
    let result=root().and_then(|root|match args.as_slice(){
        [action] if action=="update"=>update_latest(root),
        [action] if action=="update-delegated"=>delegated_update(),
        [action] if action=="run"=>start(&root,None),
        [action] if action=="probe-serial"=>start(&root,Some("--serial 4")),
        [action] if action=="probe-parallel"=>start(&root,Some("--parallel 4")),
        _=>Err("Use UPDATE-NATIVE-TEST.bat or START-NATIVE-TEST.bat.".into()),
    });
    match result{Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("{e}");ExitCode::from(1)}}
}
#[cfg(test)] mod tests{
    use super::*;
    #[test] fn dx12_launcher_is_created_once_and_never_overwrites_user_file(){
        use std::time::{SystemTime,UNIX_EPOCH};
        let dir=env::temp_dir().join(format!("yappy-launcher-test-{}-{}",std::process::id(),SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&dir).unwrap();let file=dir.join("START-NATIVE-DX12.bat");
        assert!(ensure_dx12_launcher(&dir).unwrap());
        assert_eq!(fs::read(&file).unwrap(),include_bytes!("START-NATIVE-DX12.bat"));
        fs::write(&file,b"user data").unwrap();
        assert!(!ensure_dx12_launcher(&dir).unwrap());
        assert_eq!(fs::read(&file).unwrap(),b"user data");
        fs::remove_file(file).unwrap();fs::remove_dir(dir).unwrap();
    }
    #[test] fn only_expected_release_tags_are_accepted(){
        assert!(valid_tag("native-test-e287965b-12345-1"));
        for s in ["native-test-e287965b-123-1\n","../native-test-e287965b-1-1","native-test-e287965b-1-1\\evil","native-test-e287965b-1-1-2","native-test-e287965b--1","native-test-e287965b-1-1 & calc"] {assert!(!valid_tag(s),"{s}");}
    }
}
