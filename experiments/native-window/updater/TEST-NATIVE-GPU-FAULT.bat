@echo off
setlocal
set "YAPPY_SCOPE_ROOT=%~dp0"
echo Running the isolated GPU fault-monitor diagnostic using DX12.
echo Two GPU validation errors are intentionally injected in isolated processes. No project is opened.
echo.
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; try { $root=$env:YAPPY_SCOPE_ROOT; $current=Join-Path $root '.yappytuber-native-test\current.txt'; if (Test-Path -LiteralPath $current -PathType Leaf) { $tag=[IO.File]::ReadAllText($current).Trim(); if ($tag -cnotmatch '^native-test-e287965b-[0-9]{1,20}-[0-9]{1,20}$') { throw 'Invalid installed version in current.txt.' }; $dir=Join-Path (Join-Path $root '.yappytuber-native-test\versions') $tag } else { $dir=$root }; $exe=Join-Path $dir 'test-gpu-fault-transaction.exe'; if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Diagnostic not found in the current version. Run UPDATE-NATIVE-TEST.bat first.' }; $env:NATIVE_WGPU_BACKEND='dx12'; Write-Host ('Diagnostic: '+$exe); Push-Location -LiteralPath $dir; try { & $exe; $result=$LASTEXITCODE } finally { Pop-Location }; exit $result } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }"
set "RESULT=%ERRORLEVEL%"
echo.
echo Diagnostic exit code: %RESULT%
echo Expected: Four-window observed GPU fault stops commit, staging, uploads and draw: OK
echo Please share the full output.
pause
exit /b %RESULT%
