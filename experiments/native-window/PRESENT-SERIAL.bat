@echo off
cd /d "%~dp0"
echo Standalone FIFO SERIAL diagnostic, 4 windows. Close any window to stop.
present-probe.exe --serial 4
if errorlevel 1 pause
