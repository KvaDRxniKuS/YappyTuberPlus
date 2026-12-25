# Exercise the wrapper without a GPU; stub executables record order/backend.
$ErrorActionPreference='Stop'
$dir=Join-Path $env:RUNNER_TEMP 'inspector layers wrapper test'
New-Item -ItemType Directory -Force $dir | Out-Null
$src=@'
use std::{env,fs::OpenOptions,io::Write,process};
fn main(){
 let name=env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().into_owned();
 if env::var("NATIVE_WGPU_BACKEND").as_deref()!=Ok("dx12"){process::exit(5)}
 let mut f=OpenOptions::new().create(true).append(true).open(env::var_os("LAYER_TEST_LOG").unwrap()).unwrap();
 writeln!(f,"{name}").unwrap();
 if env::var("LAYER_TEST_FAIL").ok().as_deref()==Some(name.as_str()){process::exit(8)}
}
'@
[IO.File]::WriteAllText("$dir/stub.rs",$src)
& rustc --edition=2021 --target x86_64-pc-windows-msvc "$dir/stub.rs" -o "$dir/test-text-layers-gpu.exe"
if ($LASTEXITCODE -ne 0) {throw 'inspector wrapper stub compile failed'}
Copy-Item "$dir/test-text-layers-gpu.exe" "$dir/test-gpu-scope-transaction.exe"
Copy-Item experiments/native-window/TEST-INSPECTOR-GPU-LAYERS.bat "$dir/test.bat"
$oldLog=$env:LAYER_TEST_LOG;$oldFail=$env:LAYER_TEST_FAIL;$oldBackend=$env:NATIVE_WGPU_BACKEND
try {
 $env:LAYER_TEST_LOG="$dir/result.txt";$env:NATIVE_WGPU_BACKEND='sentinel';$env:LAYER_TEST_FAIL='';Remove-Item $env:LAYER_TEST_LOG -ErrorAction SilentlyContinue
 & cmd.exe /d /c "call `"$dir/test.bat`" < NUL"
 if ($LASTEXITCODE -ne 0 -or $env:NATIVE_WGPU_BACKEND -ne 'sentinel') {throw 'inspector wrapper success or environment failed'}
 $lines=@(Get-Content $env:LAYER_TEST_LOG);if ($lines.Count -ne 2 -or $lines[0] -ne 'test-text-layers-gpu' -or $lines[1] -ne 'test-gpu-scope-transaction') {throw 'inspector wrapper order failed'}
 Remove-Item $env:LAYER_TEST_LOG;$env:LAYER_TEST_FAIL='test-text-layers-gpu'
 & cmd.exe /d /c "call `"$dir/test.bat`" < NUL"
 if ($LASTEXITCODE -eq 0) {throw 'inspector wrapper masked failure'}
 $lines=@(Get-Content $env:LAYER_TEST_LOG);if ($lines.Count -ne 1 -or $lines[0] -ne 'test-text-layers-gpu') {throw 'inspector wrapper did not stop on failure'}
} finally {$env:LAYER_TEST_LOG=$oldLog;$env:LAYER_TEST_FAIL=$oldFail;$env:NATIVE_WGPU_BACKEND=$oldBackend}
