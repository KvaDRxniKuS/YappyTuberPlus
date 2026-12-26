@echo off
setlocal
set "YAPPY_BOOTSTRAP_ROOT=%~dp0"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -Command "try { $root=$env:YAPPY_BOOTSTRAP_ROOT; $store=Join-Path $root '.yappytuber-native-test'; $pointer=Join-Path $store 'current.txt'; if (!(Test-Path -LiteralPath $pointer -PathType Leaf)) { throw 'No installed version. Run UPDATE.bat first.' }; $tag=[IO.File]::ReadAllText($pointer); if ($tag -cnotmatch '^native-test-e287965b-[0-9]{1,20}-[0-9]{1,20}\z') { throw 'Invalid installed version pointer.' }; $dir=Join-Path (Join-Path $store 'versions') $tag; $manager=Join-Path $dir 'native-test-manager.exe'; if (!(Test-Path -LiteralPath $manager -PathType Leaf)) { throw 'Manager not found. Run UPDATE.bat again.' }; Push-Location -LiteralPath $dir; try { & $manager run; $code=$LASTEXITCODE } finally { Pop-Location }; exit $code } catch { [Console]::Error.WriteLine($_.Exception.Message); exit 1 }"
set "RESULT=%ERRORLEVEL%"
if not "%RESULT%"=="0" pause
exit /b %RESULT%
