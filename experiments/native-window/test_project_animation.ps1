# Compile the real application module against the SDL dummy host and fake GPU.
# This executable is CI-only and never ships as the interactive application.
$ErrorActionPreference='Stop'
$output=& rustc --edition=2021 --target x86_64-pc-windows-msvc --test --cfg surface --cfg project_animation_test -A dead_code experiments/native-window/main.rs --extern "native_ui_core=$pwd/out/libnative_ui_core.rlib" --extern "native_window_rig_demo=$($rigLib.FullName)" --extern "serde_json=$serde" @dependencyDirs -C "link-arg=$pwd/out/rust_host_stage.obj" -C "link-arg=$($sdlLib.FullName)" -C "link-arg=$($ttfLib.FullName)" -l comdlg32 -l user32 -o out/project-animation-test.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Application editor test compile::'+$output.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'application editor test compile failed'}
$output=& out/project-animation-test.exe --test-threads=1 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {
  $start=$output.LastIndexOf('failures:');if ($start -ge 0) {$detail=$output.Substring($start)} else {$detail=$output.Substring([Math]::Max(0,$output.Length-3000))}
  if ($detail.Length -gt 3000) {$detail=$detail.Substring(0,3000)}
  Write-Output ('::error title=Application editor test::'+$detail.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'application editor test failed'
}
# Build only: real windows/GPU are exercised manually, never on hosted CI.
$output=& rustc --edition=2021 --target x86_64-pc-windows-msvc --test --cfg surface --cfg project_animation_real_gpu_test -A dead_code experiments/native-window/main.rs --extern "native_ui_core=$pwd/out/libnative_ui_core.rlib" --extern "native_window_rig_demo=$($rigLib.FullName)" --extern "serde_json=$serde" @dependencyDirs -L "native=$pwd/out" -l static=native_host -l comdlg32 -l user32 -C "link-arg=$($sdlLib.FullName)" -C "link-arg=$($ttfLib.FullName)" -C "link-arg=$($wgpuLib.FullName)" -o out/test-project-animation-gpu.exe 2>&1 | Out-String
if ($LASTEXITCODE -ne 0) {Write-Output ('::error title=Application GPU diagnostic compile::'+$output.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'application GPU diagnostic compile failed'}
# Test harness listing does not execute tests or initialize a GPU. Ensure the
# wrapper's exact filter cannot silently select zero tests after a rename.
$testNames=@('test_project_animation_gpu::actual_application_edit_undo_redo_on_four_real_gpu_windows','test_project_animation_gpu::loaded_child_binding_removal_undo_redo_on_four_real_gpu_windows')
$wgpuDll=Get-ChildItem "$env:RUNNER_TEMP/wgpu" -Filter 'wgpu_native.dll' -Recurse | Select-Object -First 1
if (!$wgpuDll) {throw 'Missing wgpu runtime for diagnostic test list'}
Copy-Item $wgpuDll.FullName out/wgpu_native.dll -Force
foreach ($testName in $testNames) {
  $list=& out/test-project-animation-gpu.exe --exact $testName --list 2>&1 | Out-String
  if ($LASTEXITCODE -ne 0 -or $list -notmatch ([regex]::Escape("${testName}: test"))) {Write-Output ('::error title=Diagnostic list::'+$list.Replace('%','%25').Replace("`r",'%0D').Replace("`n",'%0A'));throw 'application GPU diagnostic exact test missing'}
}

# Exercise the separate SDL software field path without a real desktop.
. experiments/native-window/test_software_ui.ps1
