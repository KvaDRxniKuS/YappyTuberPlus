@echo off
cd /d "%~dp0"
echo Standalone FIFO PARALLEL diagnostic, 4 windows. Close any window to stop.
present-probe.exe --parallel 4
if errorlevel 1 pause
