# Test actual BATs with a stub; no GPU or installed project is touched.
param([switch]$Fault)
$bat=if($Fault){'TEST-NATIVE-GPU-FAULT.bat'}else{'TEST-NATIVE-GPU-SCOPE.bat'}
$exe=if($Fault){'test-gpu-fault-transaction.exe'}else{'test-gpu-scope-transaction.exe'}
$ErrorActionPreference='Stop'
$dir=Join-Path $env:RUNNER_TEMP 'native scope bat test'
$tag='native-test-e287965b-12345-1000001'
$version=Join-Path (Join-Path $dir '.yappytuber-native-test/versions') $tag
New-Item -ItemType Directory -Force $version | Out-Null
Copy-Item "experiments/native-window/updater/$bat" $dir/
$stub='fn main(){use std::{env,fs,process};if env::var("NATIVE_WGPU_BACKEND").as_deref()!=Ok("dx12"){process::exit(3)}fs::write(env::var_os("YAPPY_SCOPE_BAT_MARKER").unwrap(),b"ok").unwrap();process::exit(7)}'
[IO.File]::WriteAllText("$dir/stub.rs",$stub)
rustc --edition=2021 --target x86_64-pc-windows-msvc "$dir/stub.rs" -o "$version/$exe"
if ($LASTEXITCODE -ne 0) {throw 'scope diagnostic stub did not compile'}
[IO.File]::WriteAllText("$dir/.yappytuber-native-test/current.txt",$tag,[Text.Encoding]::ASCII)
$env:YAPPY_SCOPE_BAT_MARKER="$dir/result.txt"
$env:NATIVE_WGPU_BACKEND='sentinel'
try {
    & cmd.exe /d /c "call `"$dir/$bat`" < NUL"
    if ($LASTEXITCODE -ne 7 -or !(Test-Path "$dir/result.txt") -or [IO.File]::ReadAllText("$dir/result.txt") -ne 'ok' -or $env:NATIVE_WGPU_BACKEND -ne 'sentinel') {throw 'scope BAT root launch failed'}
    Remove-Item "$dir/result.txt"
    Copy-Item "$dir/$bat" $version/
    & cmd.exe /d /c "call `"$version/$bat`" < NUL"
    if ($LASTEXITCODE -ne 7 -or !(Test-Path "$dir/result.txt")) {throw 'scope BAT local launch failed'}
    Remove-Item "$dir/result.txt"
    [IO.File]::WriteAllText("$dir/.yappytuber-native-test/current.txt",'../bad',[Text.Encoding]::ASCII)
    & cmd.exe /d /c "call `"$dir/$bat`" < NUL"
    if ($LASTEXITCODE -eq 0 -or (Test-Path "$dir/result.txt")) {throw 'scope BAT accepted invalid version'}
} finally {Remove-Item Env:YAPPY_SCOPE_BAT_MARKER -ErrorAction SilentlyContinue}
