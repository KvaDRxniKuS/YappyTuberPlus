@echo off
setlocal
set "NATIVE_WGPU_BACKEND=dx12"
set "NATIVE_UI_FONT=%WINDIR%\Fonts\arial.ttf"
set "NATIVE_INSPECTOR_EXPERIMENT=1"
cd /d "%~dp0"
echo EXPERIMENTAL inspector. Edits are in memory only and are NOT saved.
echo The original project files and WebView application are not modified.
echo.
"%~dp0ui-surface.exe"
set "RESULT=%ERRORLEVEL%"
if not "%RESULT%"=="0" pause
exit /b %RESULT%
