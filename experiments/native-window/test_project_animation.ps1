# Compile the real application module against the SDL dummy host and fake GPU.
# This executable is CI-only and never ships as the interactive application.
$ErrorActionPreference='Stop'
$output=& rustc --edition=2021 --target x86_64-pc-windows-msvc --test --cfg surface --cfg project_animation_test -A dead_code experiments/native-window/main.rs --extern "native_ui_core=$pwd/out/libnative_ui_core.rlib" --extern "native_window_rig_demo=$($rigLib.FullName)" --extern "serde_json=$serde" @dependencyDirs -C "link-arg=$pwd/out/rust_host_stage.obj" -C "link-arg=$($sdlLib.FullName)" -C "link-arg=$($ttfLib.FullName)" -l comdlg32 -l user32 -o out/project-animation-test.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Application editor test compile::'+$output.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'application editor test compile failed'}
$output=& out/project-animation-test.exe --test-threads=1 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Application editor test::'+$output.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'application editor test failed'}
