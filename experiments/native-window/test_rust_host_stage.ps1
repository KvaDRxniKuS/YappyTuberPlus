# Rust payload -> real SDL host lifecycle -> fake GPU; no display/GPU.
$compileOutput=& cl.exe /nologo /std:c11 /O2 /DSDL_MAIN_HANDLED /DHOST_STAGE_RUST_TEST "/I$($sdl.DirectoryName)" "/I$($ttf.DirectoryName)" "/I$($wgpu.DirectoryName)" /c experiments/native-window/test_host_project_stage.c /Foout/rust_host_stage.obj 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Rust SDL C compile::'+$compileOutput.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'Rust/SDL fake host compile failed'}
Copy-Item (Join-Path $sdlLib.DirectoryName 'SDL2.dll') out/SDL2.dll -Force
Copy-Item (Join-Path $ttfLib.DirectoryName 'SDL2_ttf.dll') out/SDL2_ttf.dll -Force
$serdeFile=Get-ChildItem $env:CARGO_TARGET_DIR -Filter 'libserde_json-*.rlib' -Recurse -ErrorAction SilentlyContinue | Where-Object {$_.FullName -match '[\\/]x86_64-pc-windows-msvc[\\/]release[\\/]'} | Select-Object -First 1
if (!$serdeFile) {
  $files=(Get-ChildItem $env:CARGO_TARGET_DIR -Recurse -Filter '*serde_json*' -ErrorAction SilentlyContinue | Select-Object -First 15 -ExpandProperty FullName) -join ','
  throw "Missing serde_json rlib; target=$env:CARGO_TARGET_DIR; matches=$files"
}
$serde=$serdeFile.FullName
$dependencyDirs=@(Get-ChildItem $env:CARGO_TARGET_DIR -Recurse -Directory | Where-Object {($_.Name -eq 'deps' -or $_.Name -eq 'out') -and $_.FullName -match '[\\/]release[\\/]'} | ForEach-Object { '-L'; "dependency=$($_.FullName)" })
$rigLib=Get-ChildItem $env:CARGO_TARGET_DIR -Filter 'libnative_window_rig_demo.rlib' -Recurse | Where-Object {$_.FullName -match '[\\/]x86_64-pc-windows-msvc[\\/]release[\\/]'} | Select-Object -First 1
if (!$rigLib) {throw 'Missing rig demo rlib'}
$linkOutput=& rustc --edition=2021 --target x86_64-pc-windows-msvc --test experiments/native-window/test_rust_host_stage.rs --extern "native_window_rig_demo=$($rigLib.FullName)" --extern "serde_json=$serde" @dependencyDirs -C "link-arg=$pwd/out/rust_host_stage.obj" -C "link-arg=$($sdlLib.FullName)" -C "link-arg=$($ttfLib.FullName)" -l comdlg32 -l user32 -o out/rust-host-stage-test.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Rust SDL link::'+$linkOutput.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'Rust/SDL test link failed'}
$rustHostOutput=& out/rust-host-stage-test.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Rust/SDL test::'+$rustHostOutput.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'Rust/SDL host stage test failed'}

# Compiled only: opening real windows and selecting a GPU require user hardware.
$gpuDiagnostic=& rustc --edition=2021 --target x86_64-pc-windows-msvc -C opt-level=3 experiments/native-window/test_rust_gpu_stage.rs --extern "native_window_rig_demo=$($rigLib.FullName)" --extern "serde_json=$serde" @dependencyDirs -L "native=$pwd/out" -l static=native_host -l comdlg32 -l user32 -C "link-arg=$($sdlLib.FullName)" -C "link-arg=$($ttfLib.FullName)" -C "link-arg=$($wgpuLib.FullName)" -o out/test-rust-gpu-stage.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Rust real GPU diagnostic::'+$gpuDiagnostic.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'Rust GPU diagnostic compilation failed'}
