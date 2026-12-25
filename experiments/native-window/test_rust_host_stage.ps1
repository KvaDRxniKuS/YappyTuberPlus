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

# Separate opt-in monitor/injection build: never linked into the application.
$faultHost=& cl.exe /nologo /utf-8 /std:c11 /O2 /DHOST_WGPU /DNATIVE_GPU_FAULT_INJECTION "/I$($sdl.DirectoryName)" "/I$($ttf.DirectoryName)" /c experiments/native-window/sdl_host.c /Foout/sdl_host_fault.obj 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Fault host compile::'+$faultHost.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'fault host compilation failed'}
$faultSurface=& cl.exe /nologo /utf-8 /std:c11 /O2 /DWGPU_SURFACE_LIBRARY /DNATIVE_GPU_FAULT_MONITOR /DNATIVE_GPU_FAULT_INJECTION "/I$($sdl.DirectoryName)" "/I$($wgpu.DirectoryName)" /c experiments/native-window/wgpu_surface.c /Foout/wgpu_surface_fault.obj 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Fault surface compile::'+$faultSurface.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'fault surface compilation failed'}
& lib.exe /nologo /OUT:out/native_host_fault.lib out/sdl_host_fault.obj out/wgpu_surface_fault.obj
if ($LASTEXITCODE -ne 0) {throw 'fault diagnostic library failed'}
$faultDiagnostic=& rustc --edition=2021 --target x86_64-pc-windows-msvc -C opt-level=3 experiments/native-window/test_rust_gpu_fault.rs --extern "native_window_rig_demo=$($rigLib.FullName)" --extern "serde_json=$serde" @dependencyDirs -L "native=$pwd/out" -l static=native_host_fault -l comdlg32 -l user32 -C "link-arg=$($sdlLib.FullName)" -C "link-arg=$($ttfLib.FullName)" -C "link-arg=$($wgpuLib.FullName)" -o out/test-gpu-fault-transaction.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Rust fault diagnostic::'+$faultDiagnostic.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'Rust fault diagnostic compilation failed'}
