@echo off
setlocal
set "YAPPY_NATIVE_UPDATER_ROOT=%~dp0"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -Command "try { & ([ScriptBlock]::Create([IO.File]::ReadAllText([IO.Path]::Combine($env:YAPPY_NATIVE_UPDATER_ROOT,'update.ps1')))); exit $LASTEXITCODE } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }"
set "RESULT=%ERRORLEVEL%"
echo.
pause
exit /b %RESULT%
