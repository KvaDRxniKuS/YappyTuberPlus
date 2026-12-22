@echo off
setlocal
cd /d "%~dp0"
"%~dp0native-test-manager.exe" update
set "RESULT=%ERRORLEVEL%"
echo.
pause
exit /b %RESULT%
