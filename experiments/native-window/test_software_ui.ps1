# The ordinary text field has a separate SDL software renderer. Run
# its real dummy-window smoke test as well as the fake-GPU path.
$softwareCompile=& cl.exe /nologo /utf-8 /std:c11 /O2 "/I$($sdl.DirectoryName)" "/I$($ttf.DirectoryName)" /c experiments/native-window/sdl_host.c /Foout/sdl_software.obj 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=SDL software compile::'+$softwareCompile.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'SDL software host failed'}
$softwareLink=& rustc --target x86_64-pc-windows-msvc --edition=2021 -A dead_code -C opt-level=3 experiments/native-window/main.rs --extern "native_ui_core=$pwd/out/libnative_ui_core.rlib" --extern "native_window_rig_demo=$env:CARGO_TARGET_DIR/x86_64-pc-windows-msvc/release/libnative_window_rig_demo.rlib" @dependencyDirs -C "link-arg=$pwd/out/sdl_software.obj" -C "link-arg=$($sdlLib.FullName)" -C "link-arg=$($ttfLib.FullName)" -o out/ui-software-smoke.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=SDL software link::'+$softwareLink.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'SDL software link failed'}
$env:SDL_VIDEODRIVER='dummy';$env:NATIVE_UI_FONT="$env:WINDIR/Fonts/arial.ttf"
$softwareTest=& out/ui-software-smoke.exe --smoke 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=SDL software smoke::'+$softwareTest.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'SDL software smoke failed'}
Remove-Item Env:SDL_VIDEODRIVER,Env:NATIVE_UI_FONT -ErrorAction SilentlyContinue
