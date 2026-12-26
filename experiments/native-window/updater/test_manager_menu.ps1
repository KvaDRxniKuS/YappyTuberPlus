$ErrorActionPreference='Stop'
$dir=Join-Path $env:RUNNER_TEMP 'version menu test'
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item out/package/native-test-manager.exe $dir/
@'
use std::{env,fs,process};
fn main(){if env::var("NATIVE_WGPU_BACKEND").as_deref()!=Ok("dx12"){process::exit(8)} fs::write(env::var_os("MENU_TEST_MARKER").unwrap(),b"scope").unwrap();}
'@ | Set-Content -Encoding ASCII "$dir/stub.rs"
& rustc --edition=2021 --target x86_64-pc-windows-msvc "$dir/stub.rs" -o "$dir/test-gpu-scope-transaction.exe"
if ($LASTEXITCODE -ne 0) {throw 'menu diagnostic stub compile failed'}
$old=$env:MENU_TEST_MARKER
try {
 $env:MENU_TEST_MARKER=Join-Path $dir 'result.txt';Remove-Item $env:MENU_TEST_MARKER -ErrorAction SilentlyContinue
 $output=@('invalid','7','0') | & "$dir/native-test-manager.exe" 2>&1 | Out-String
 if ($LASTEXITCODE -ne 0 -or $output -notmatch 'Invalid choice' -or $output -notmatch 'Experimental inspector' -or $output -notmatch 'Diagnostic exit status' -or !(Test-Path $env:MENU_TEST_MARKER) -or [IO.File]::ReadAllText($env:MENU_TEST_MARKER) -ne 'scope') {throw "manager menu routing failed: $output"}
} finally { $env:MENU_TEST_MARKER=$old }
