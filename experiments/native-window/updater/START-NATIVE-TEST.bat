@echo off
setlocal
cd /d "%~dp0"
"%~dp0native-test-manager.exe" run
if errorlevel 1 pause
