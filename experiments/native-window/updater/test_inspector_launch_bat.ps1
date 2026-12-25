# Validate isolated opt-in and exit status without launching the real UI.
$ErrorActionPreference='Stop'
$dir=Join-Path $env:RUNNER_TEMP 'inspector launch wrapper test'
New-Item -ItemType Directory -Force $dir | Out-Null
$stub=@'
use std::{env,fs,process};
fn main(){
 let font=std::path::PathBuf::from(env::var_os("WINDIR").unwrap()).join("Fonts").join("arial.ttf");
 if env::var("NATIVE_INSPECTOR_EXPERIMENT").as_deref()!=Ok("1")||env::var("NATIVE_WGPU_BACKEND").as_deref()!=Ok("dx12")||env::var_os("NATIVE_UI_FONT").map(std::path::PathBuf::from).as_ref()!=Some(&font){process::exit(7)}
 fs::write(env::var_os("INSPECTOR_LAUNCH_MARKER").unwrap(),b"ok").unwrap();
 if env::var("INSPECTOR_LAUNCH_FAIL").as_deref()==Ok("1"){process::exit(9)}
}
'@
[IO.File]::WriteAllText("$dir/stub.rs",$stub)
& rustc --edition=2021 --target x86_64-pc-windows-msvc "$dir/stub.rs" -o "$dir/ui-surface.exe"
if ($LASTEXITCODE -ne 0){throw 'inspector launcher stub compile failed'}
Copy-Item experiments/native-window/updater/START-INSPECTOR-EXPERIMENT.bat "$dir/start.bat"
$oldMarker=$env:INSPECTOR_LAUNCH_MARKER;$oldFail=$env:INSPECTOR_LAUNCH_FAIL;$oldMode=$env:NATIVE_INSPECTOR_EXPERIMENT;$oldBackend=$env:NATIVE_WGPU_BACKEND;$oldFont=$env:NATIVE_UI_FONT
try {
 $env:INSPECTOR_LAUNCH_MARKER="$dir/result.txt";$env:INSPECTOR_LAUNCH_FAIL='';$env:NATIVE_INSPECTOR_EXPERIMENT='sentinel';$env:NATIVE_WGPU_BACKEND='sentinel';$env:NATIVE_UI_FONT='sentinel'
 Remove-Item $env:INSPECTOR_LAUNCH_MARKER -ErrorAction SilentlyContinue
 & cmd.exe /d /c "call `"$dir/start.bat`" < NUL"
 if ($LASTEXITCODE -ne 0 -or !(Test-Path $env:INSPECTOR_LAUNCH_MARKER) -or [IO.File]::ReadAllText($env:INSPECTOR_LAUNCH_MARKER) -ne 'ok' -or $env:NATIVE_INSPECTOR_EXPERIMENT -ne 'sentinel' -or $env:NATIVE_WGPU_BACKEND -ne 'sentinel' -or $env:NATIVE_UI_FONT -ne 'sentinel'){throw 'inspector launcher isolation failed'}
 $env:INSPECTOR_LAUNCH_FAIL='1'; & cmd.exe /d /c "call `"$dir/start.bat`" < NUL"
 if ($LASTEXITCODE -ne 9){throw 'inspector launcher masked failure'}
} finally {$env:INSPECTOR_LAUNCH_MARKER=$oldMarker;$env:INSPECTOR_LAUNCH_FAIL=$oldFail;$env:NATIVE_INSPECTOR_EXPERIMENT=$oldMode;$env:NATIVE_WGPU_BACKEND=$oldBackend;$env:NATIVE_UI_FONT=$oldFont}
