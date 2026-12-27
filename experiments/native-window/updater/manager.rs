//! Minimal Windows bootstrap for the isolated test build. No dependencies.
//! Update logic is a local PowerShell command, not a downloaded script. This
//! executable never changes PowerShell policy, antivirus or SmartScreen settings.
use std::{env,ffi::{OsStr,OsString,c_void},fs,os::windows::ffi::OsStrExt,path::{Path,PathBuf},process::{Command,ExitCode}};
mod launcher;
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
    if directory.join("updater-protocol-4.txt").is_file() && manager.is_file() && fs::canonicalize(&manager).ok()!=fs::canonicalize(&this).ok() {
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
fn update(root:PathBuf)->Result<(),String>{
    let status=Command::new("powershell.exe")
        .args(["-NoLogo","-NoProfile","-NonInteractive","-Command",include_str!("update.ps1")])
        .env("YAPPY_NATIVE_UPDATER_ROOT",&root).status().map_err(|e|format!("Cannot start Windows PowerShell: {e}"))?;
    if !status.success(){return Err(format!("Update failed: {status}"));}
    match launcher::ensure_dx12_launcher(&root) {
        Ok(true)=>println!("Created START-NATIVE-DX12.bat next to the updater."),
        Ok(false)=>println!("START-NATIVE-DX12.bat already exists; left unchanged."),
        Err(e)=>eprintln!("Warning: could not create START-NATIVE-DX12.bat: {e}"),
    }
    match selected_dir(&root) {
        Ok(version) if version!=root => if let Err(e)=launcher::ensure_version_launcher(&version) {eprintln!("Warning: could not install version-local DX12 launcher: {e}");},
        Ok(_) => {},
        Err(e) => eprintln!("Warning: could not locate installed version: {e}"),
    }
    Ok(())
}
#[derive(Debug,PartialEq,Eq)]
enum MenuChoice { Auto, Dx12, Inspector, ProbeSerial, ProbeParallel, GpuStage, GpuScope, GpuFault, StaticGpu, Exit }
fn menu_choice(input:&str)->Option<MenuChoice>{
    Some(match input.trim(){"1"=>MenuChoice::Auto,"2"=>MenuChoice::Dx12,"3"=>MenuChoice::Inspector,
        "4"=>MenuChoice::ProbeSerial,"5"=>MenuChoice::ProbeParallel,"6"=>MenuChoice::GpuStage,
        "7"=>MenuChoice::GpuScope,"8"=>MenuChoice::GpuFault,"9"=>MenuChoice::StaticGpu,"0"=>MenuChoice::Exit,_=>return None})
}
fn launch_ui(root:&Path,dx12:bool,inspector:bool)->Result<(),String>{
    // Keep menu choices independent: experimental inspector must not leak into
    // a subsequent ordinary launch, even if inherited from the environment.
    let backend=env::var_os("NATIVE_WGPU_BACKEND");let experiment=env::var_os("NATIVE_INSPECTOR_EXPERIMENT");
    if dx12 {env::set_var("NATIVE_WGPU_BACKEND","dx12");} else {env::remove_var("NATIVE_WGPU_BACKEND");}
    if inspector {env::set_var("NATIVE_INSPECTOR_EXPERIMENT","1");} else {env::remove_var("NATIVE_INSPECTOR_EXPERIMENT");}
    let result=start(root,None);
    match backend {Some(v)=>env::set_var("NATIVE_WGPU_BACKEND",v),None=>env::remove_var("NATIVE_WGPU_BACKEND")};
    match experiment {Some(v)=>env::set_var("NATIVE_INSPECTOR_EXPERIMENT",v),None=>env::remove_var("NATIVE_INSPECTOR_EXPERIMENT")};
    result
}
fn diagnostic(root:&Path,name:&str,dx12:bool)->Result<(),String>{
    let dir=selected_dir(root)?;let program=dir.join(name);
    if !program.is_file(){return Err(format!("Diagnostic not found: {name}. Run UPDATE.bat."));}
    let mut command=Command::new(program);command.current_dir(&dir);
    if dx12 {command.env("NATIVE_WGPU_BACKEND","dx12");}
    let status=command.status().map_err(|e|format!("Could not start diagnostic: {e}"))?;
    println!("Diagnostic exit status: {status}");
    if status.success(){Ok(())}else{Err("Diagnostic failed; share the output above.".into())}
}
fn menu(root:&Path)->Result<(),String>{
    use std::io::{self,Write};
    loop {
        println!("\nYappyTuberPlus native test manager\nVersion folder: {}",selected_dir(root)?.display());
        println!("1. Application (automatic GPU backend)\n2. Application (DX12)\n3. Experimental inspector (DX12; optional legacy-compatible copy: Ctrl+Shift+S)\n4. Present probe: serial\n5. Present probe: parallel\n6. GPU staging diagnostic\n7. GPU scope diagnostic (injects a validation error)\n8. GPU fault diagnostic (injects validation errors)\n9. Static project GPU diagnostic\n0. Exit");
        print!("Choose a mode: ");io::stdout().flush().map_err(|e|e.to_string())?;
        let mut input=String::new();if io::stdin().read_line(&mut input).map_err(|e|e.to_string())?==0{return Ok(());}
        let Some(choice)=menu_choice(&input) else {println!("Invalid choice.");continue};
        let result=match choice {
            MenuChoice::Exit=>return Ok(()),
            MenuChoice::Auto=>launch_ui(root,false,false), MenuChoice::Dx12=>launch_ui(root,true,false),
            MenuChoice::Inspector=>launch_ui(root,true,true),
            MenuChoice::ProbeSerial=>start(root,Some("--serial 4")),MenuChoice::ProbeParallel=>start(root,Some("--parallel 4")),
            MenuChoice::GpuStage=>diagnostic(root,"test-rust-gpu-stage.exe",false),
            MenuChoice::GpuScope=>diagnostic(root,"test-gpu-scope-transaction.exe",true),
            MenuChoice::GpuFault=>diagnostic(root,"test-gpu-fault-transaction.exe",true),
            MenuChoice::StaticGpu=>diagnostic(root,"test-static-project-gpu.exe",true),
        };
        if let Err(e)=result {eprintln!("{e}");}
    }
}
fn main()->ExitCode {
    let args:Vec<OsString>=env::args_os().skip(1).collect();
    let result=root().and_then(|root|match args.as_slice(){
        []=>menu(&root),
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
    #[test] fn menu_choices_are_explicit_and_reject_unrecognized_input(){
        assert_eq!(menu_choice("2\r\n"),Some(MenuChoice::Dx12));assert_eq!(menu_choice("3"),Some(MenuChoice::Inspector));
        assert_eq!(menu_choice("0"),Some(MenuChoice::Exit));assert_eq!(menu_choice("10"),None);assert_eq!(menu_choice(""),None);
    }
    #[test] fn only_expected_release_tags_are_accepted(){
        assert!(valid_tag("native-test-e287965b-12345-1"));
        for s in ["native-test-e287965b-123-1\n","../native-test-e287965b-1-1","native-test-e287965b-1-1\\evil","native-test-e287965b-1-1-2","native-test-e287965b--1","native-test-e287965b-1-1 & calc"] {assert!(!valid_tag(s),"{s}");}
    }
}
