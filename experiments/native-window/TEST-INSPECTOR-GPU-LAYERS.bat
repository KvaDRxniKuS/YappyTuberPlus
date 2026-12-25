@echo off
setlocal
cd /d "%~dp0"
set "NATIVE_WGPU_BACKEND=dx12"
echo Offscreen inspector layer diagnostics (DX12). No project is opened.
echo The second test intentionally injects one scoped validation error.
echo.
"%~dp0test-text-layers-gpu.exe"
if errorlevel 1 goto failed
"%~dp0test-gpu-scope-transaction.exe"
if errorlevel 1 goto failed
echo.
echo Inspector layer diagnostics: OK
set "RESULT=0"
goto done
:failed
set "RESULT=1"
echo.
echo Inspector layer diagnostics: FAILED
echo Please share all output.
:done
echo Diagnostic exit code: %RESULT%
pause
exit /b %RESULT%
