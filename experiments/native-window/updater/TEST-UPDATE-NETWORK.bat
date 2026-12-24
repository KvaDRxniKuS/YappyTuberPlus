@echo off
setlocal
echo Checking updater network access (no project files are opened)...
echo.
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -NonInteractive -Command "$ErrorActionPreference='Stop'; [Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12; $headers=@{'User-Agent'='YappyTuberPlus-native-test-updater';'Accept'='application/vnd.github+json'}; function Probe($name,$url) { try { $r=Invoke-WebRequest -UseBasicParsing -Uri $url -Headers $headers; Write-Host ($name + ': HTTP ' + [int]$r.StatusCode); $h=$r.Headers } catch { $response=$_.Exception.Response; if ($null -eq $response) { Write-Host ($name + ': connection error - ' + $_.Exception.Message); return }; Write-Host ($name + ': HTTP ' + [int]$response.StatusCode); $h=$response.Headers }; foreach ($key in @('X-RateLimit-Limit','X-RateLimit-Remaining','X-RateLimit-Reset','Retry-After')) { $v=$h[$key]; if ($v) { Write-Host ('  ' + $key + ': ' + $v) } } }; Probe 'GitHub API branch' 'https://api.github.com/repos/KvaDRxniKuS/YappyTuberPlus/branches/arena/e287965b-yappytuberplus'; Probe 'Build manifest' 'https://github.com/KvaDRxniKuS/YappyTuberPlus/raw/a98c0acc9d67cc6b02cca727e256f2c904ff012b/native-test-build/manifest-full.json'"
echo.
echo Please share the output above. No files were changed.
pause
