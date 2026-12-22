//! Minimal Windows bootstrap for the isolated test build. No dependencies.
//! Update logic is a local PowerShell command, not a downloaded script. This
//! executable never changes PowerShell policy, antivirus or SmartScreen settings.
use std::{env,ffi::{OsStr,OsString,c_void},fs,os::windows::ffi::OsStrExt,path::{Path,PathBuf},process::{Command,ExitCode}};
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
fn start(root:&Path)->Result<(),String>{
    let updater=root.join(".yappytuber-native-test");let pointer=updater.join("current.txt");
    let program=if pointer.exists(){
        let meta=fs::symlink_metadata(&pointer).map_err(|e|e.to_string())?;
        if meta.len()>128 || meta.file_type().is_symlink(){return Err("Invalid version pointer".into());}
        let tag=fs::read_to_string(&pointer).map_err(|e|e.to_string())?;
        if !valid_tag(&tag){return Err("Invalid version identifier".into());}
        updater.join("versions").join(tag).join("ui-surface.exe")
    } else {root.join("ui-surface.exe")};
    if !program.is_file(){return Err("No prototype found. Run UPDATE-NATIVE-TEST.bat.".into());}
    if let Some(win)=env::var_os("WINDIR"){env::set_var("NATIVE_UI_FONT",PathBuf::from(win).join("Fonts").join("arial.ttf"));}
    let parent=program.parent().ok_or("Invalid program directory")?;
    let open=wide(OsStr::new("open"));let path=wide(program.as_os_str());let dir=wide(parent.as_os_str());
    // ShellExecute allows Windows to apply its normal security checks to the
    // Internet-marked executable. Never disable or bypass those checks.
    let result=unsafe{ShellExecuteW(std::ptr::null_mut(),open.as_ptr(),path.as_ptr(),std::ptr::null(),dir.as_ptr(),1)};
    if result<=32 {return Err(format!("Windows could not open the prototype (code {result})"));}Ok(())
}
fn update(root:PathBuf)->Result<(),String>{
    let status=Command::new("powershell.exe")
        .args(["-NoLogo","-NoProfile","-NonInteractive","-Command",include_str!("update.ps1")])
        .env("YAPPY_NATIVE_UPDATER_ROOT",root).status().map_err(|e|format!("Cannot start Windows PowerShell: {e}"))?;
    if status.success(){Ok(())}else{Err(format!("Update failed: {status}"))}
}
fn main()->ExitCode {
    let args:Vec<OsString>=env::args_os().skip(1).collect();
    let result=root().and_then(|root|match args.as_slice(){
        [action] if action=="update"=>update(root),
        [action] if action=="run"=>start(&root),
        _=>Err("Use UPDATE-NATIVE-TEST.bat or START-NATIVE-TEST.bat.".into()),
    });
    match result{Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("{e}");ExitCode::from(1)}}
}
#[cfg(test)] mod tests{
    use super::*;
    #[test] fn only_expected_release_tags_are_accepted(){
        assert!(valid_tag("native-test-e287965b-12345-1"));
        for s in ["native-test-e287965b-123-1\n","../native-test-e287965b-1-1","native-test-e287965b-1-1\\evil","native-test-e287965b-1-1-2","native-test-e287965b--1","native-test-e287965b-1-1 & calc"] {assert!(!valid_tag(s),"{s}");}
    }
}
