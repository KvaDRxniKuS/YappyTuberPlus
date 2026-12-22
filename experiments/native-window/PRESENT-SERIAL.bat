@echo off
cd /d "%~dp0"
"%~dp0native-test-manager.exe" probe-serial
if errorlevel 1 pause
