@echo off
setlocal
set "NATIVE_WGPU_BACKEND=dx12"
cd /d "%~dp0"
"%~dp0ui-surface.exe"
if errorlevel 1 pause
