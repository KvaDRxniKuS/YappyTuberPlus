# Rust payload -> real SDL host lifecycle -> fake GPU; no display/GPU.
$compileOutput=& cl.exe /nologo /std:c11 /O2 /DSDL_MAIN_HANDLED /DHOST_STAGE_RUST_TEST "/I$($sdl.DirectoryName)" "/I$($ttf.DirectoryName)" /c experiments/native-window/test_host_project_stage.c /Foout/rust_host_stage.obj 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Rust SDL C compile::'+$compileOutput.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'Rust/SDL fake host compile failed'}
Copy-Item (Join-Path $sdlLib.DirectoryName 'SDL2.dll') out/SDL2.dll -Force
Copy-Item (Join-Path $ttfLib.DirectoryName 'SDL2_ttf.dll') out/SDL2_ttf.dll -Force
$candidateDir="$env:CARGO_TARGET_DIR/x86_64-pc-windows-msvc/release/deps"
if (!(Test-Path $candidateDir)) {
  $metadata=cargo metadata --manifest-path experiments/native-window/rig-demo/Cargo.toml --format-version 1 --no-deps | ConvertFrom-Json
  $list=(Get-ChildItem out -Force | Select-Object -ExpandProperty Name) -join ','
  $recursive=(Get-ChildItem out -Filter libnative_window_rig_demo.rlib -Recurse -ErrorAction SilentlyContinue | Select-Object -ExpandProperty FullName) -join ','
  throw "cargo target=$env:CARGO_TARGET_DIR; metadata=$($metadata.target_directory); out=$list; libraries=$recursive"
}
$serde=(Get-ChildItem $candidateDir -Filter 'libserde_json-*.rlib' | Select-Object -First 1).FullName
if (!$serde) {throw 'Missing serde_json rlib for Rust/SDL test'}
$linkOutput=& rustc --edition=2021 --target x86_64-pc-windows-msvc --test experiments/native-window/test_rust_host_stage.rs --extern "native_window_rig_demo=$env:CARGO_TARGET_DIR/x86_64-pc-windows-msvc/release/libnative_window_rig_demo.rlib" --extern "serde_json=$serde" -L "dependency=$env:CARGO_TARGET_DIR/x86_64-pc-windows-msvc/release/deps" -C "link-arg=$pwd/out/rust_host_stage.obj" -C "link-arg=$($sdlLib.FullName)" -C "link-arg=$($ttfLib.FullName)" -l comdlg32 -l user32 -o out/rust-host-stage-test.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Rust SDL link::'+$linkOutput.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'Rust/SDL test link failed'}
$rustHostOutput=& out/rust-host-stage-test.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Rust/SDL test::'+$rustHostOutput.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'Rust/SDL host stage test failed'}
