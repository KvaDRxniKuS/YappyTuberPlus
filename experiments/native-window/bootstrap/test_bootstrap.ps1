$ErrorActionPreference='Stop'
$dir=Join-Path $env:RUNNER_TEMP 'bootstrap test with spaces'
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item experiments/native-window/bootstrap/*.bat $dir/
# Stub update: verify the root received by the local script and propagate status.
@'
if ($env:YAPPY_NATIVE_UPDATER_ROOT -ne "$env:BOOT_TEST_ROOT\") { exit 4 }
[IO.File]::WriteAllText((Join-Path $env:BOOT_TEST_ROOT 'update-marker'), 'ok')
exit 0
'@ | Set-Content -Encoding ASCII "$dir/update.ps1"
$env:BOOT_TEST_ROOT=$dir
& cmd.exe /d /c "call `"$dir/UPDATE.bat`" < NUL"
if ($LASTEXITCODE -ne 0 -or !(Test-Path "$dir/update-marker")) {throw 'bootstrap update wrapper failed'}
& cmd.exe /d /c "call `"$dir/START-MANAGER.bat`" < NUL"
if ($LASTEXITCODE -eq 0) {throw 'missing version was accepted'}
$tag='native-test-e287965b-123-1'
$store=Join-Path $dir '.yappytuber-native-test';$version=Join-Path $store "versions/$tag"
New-Item -ItemType Directory -Force $version | Out-Null
[IO.File]::WriteAllText("$store/current.txt",$tag)
@'
use std::{env,fs,process};
fn main(){if env::args().nth(1).as_deref()!=Some("run"){process::exit(7)};fs::write(env::var_os("BOOT_TEST_ROOT").unwrap().into_string().unwrap()+"/manager-marker",env::current_dir().unwrap().to_string_lossy().as_bytes()).unwrap();}
'@ | Set-Content -Encoding ASCII "$dir/stub.rs"
& rustc --edition=2021 --target x86_64-pc-windows-msvc "$dir/stub.rs" -o "$version/native-test-manager.exe"
if ($LASTEXITCODE -ne 0) {throw 'manager stub compile failed'}
& cmd.exe /d /c "call `"$dir/START-MANAGER.bat`" < NUL"
if ($LASTEXITCODE -ne 0 -or [IO.File]::ReadAllText("$dir/manager-marker") -ne $version) {throw 'wrong manager or working directory'}
[IO.File]::WriteAllText("$store/current.txt",'../bad')
& cmd.exe /d /c "call `"$dir/START-MANAGER.bat`" < NUL"
if ($LASTEXITCODE -eq 0) {throw 'invalid version was accepted'}
