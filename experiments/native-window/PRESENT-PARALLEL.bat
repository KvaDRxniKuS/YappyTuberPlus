@echo off
cd /d "%~dp0"
"%~dp0native-test-manager.exe" probe-parallel
if errorlevel 1 pause
