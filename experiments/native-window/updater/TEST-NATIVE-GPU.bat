@echo off
setlocal
set "YAPPY_DIAG_ROOT=%~dp0"
echo Running native GPU staging diagnostic...
echo.
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$ErrorActionPreference='Stop'; try { $root=$env:YAPPY_DIAG_ROOT; $current=Join-Path $root '.yappytuber-native-test\current.txt'; if (Test-Path -LiteralPath $current -PathType Leaf) { $tag=[IO.File]::ReadAllText($current).Trim(); if ($tag -cnotmatch '^native-test-e287965b-[0-9]{1,20}-[0-9]{1,20}$') { throw 'Invalid installed version in current.txt' }; $dir=Join-Path (Join-Path $root '.yappytuber-native-test\versions') $tag } else { $dir=$root }; $exe=Join-Path $dir 'test-rust-gpu-stage.exe'; if (-not (Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Diagnostic executable not found. Run UPDATE-NATIVE-TEST.bat first, then try again.' }; Push-Location -LiteralPath $dir; try { & $exe; $result=$LASTEXITCODE } finally { Pop-Location }; exit $result } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }"
set "RESULT=%ERRORLEVEL%"
echo.
echo Diagnostic exit code: %RESULT%
echo Please share all output if the test fails.
pause
exit /b %RESULT%
