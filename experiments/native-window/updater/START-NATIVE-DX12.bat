@echo off
setlocal
set "NATIVE_WGPU_BACKEND=dx12"
cd /d "%~dp0"
"%~dp0native-test-manager.exe" run
if errorlevel 1 pause
