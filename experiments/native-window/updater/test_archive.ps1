$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$text=Get-Content -LiteralPath 'experiments/native-window/updater/update.ps1' -Raw -Encoding UTF8
$match=[regex]::Match($text,'(?m)^try\s*\{\s*\r?\n\s*\[Net\.ServicePointManager\]')
if (!$match.Success) { throw 'Cannot isolate updater archive functions' }
. ([scriptblock]::Create($text.Substring($text.IndexOf('function Fail'),$match.Index-$text.IndexOf('function Fail'))))
# Git smart-HTTP branch resolution is bounded and pins manifest/archive to one
# commit. Packet parser tests are deterministic and do not contact GitHub.
function Packet([string]$line) { $bytes=[Text.Encoding]::ASCII.GetBytes($line);return ('{0:x4}' -f ($bytes.Length+4))+$line }
$sha='0123456789abcdef0123456789abcdef01234567';$branch='arena/e287965b-yappytuberplus'
$service=Packet "# service=git-upload-pack`n";$ref=Packet "$sha refs/heads/$branch`n"
$advert=[Text.Encoding]::ASCII.GetBytes($service+'0000'+$ref+'0000')
if ((Resolve-GitBranchAdvertisement $advert $branch) -cne $sha) {throw 'Git branch advertisement did not resolve'}
foreach ($bad in @(
    [Text.Encoding]::ASCII.GetBytes($service+'0000'+$ref+$ref+'0000'),
    [Text.Encoding]::ASCII.GetBytes($service+'0000'+$ref.Substring(0,$ref.Length-1)),
    [Text.Encoding]::ASCII.GetBytes($service+'0000'+'zzzz'),
    [Text.Encoding]::ASCII.GetBytes($service+'0000'+(Packet "$sha refs/heads/another-branch`n")+'0000')
)) {
    $rejected=$false;try { $null=Resolve-GitBranchAdvertisement $bad $branch } catch {$rejected=$true}
    if (!$rejected) {throw 'Accepted invalid Git ref advertisement'}
}
# Verify useful, non-sensitive diagnostics without making network requests.
$record=[pscustomobject]@{Exception=[pscustomobject]@{Message='Forbidden';Response=[pscustomobject]@{StatusCode=403;Headers=@{'X-RateLimit-Remaining'='0';'X-RateLimit-Reset'='12345';'Retry-After'='30'}}}}
$reported=Describe-UpdateError 'checking repository branch' $record
if ($reported -notmatch 'checking repository branch' -or $reported -notmatch 'HTTP 403' -or $reported -notmatch 'X-RateLimit-Remaining=0' -or $reported -notmatch 'Retry-After=30') {throw "Unexpected update error report: $reported"}
$record.Exception.Response.Headers['Retry-After']='untrusted header value';$reported=Describe-UpdateError 'loading build manifest' $record
if ($reported -match 'untrusted header value' -or $reported -notmatch 'loading build manifest') {throw 'Untrusted response header appeared in error output'}
$record.Exception.Response=$null;$reported=Describe-UpdateError 'downloading package' $record
if ($reported -notmatch 'downloading package' -or $reported -match 'HTTP 403') {throw 'Connection error was misreported as HTTP'}
$root=Join-Path $env:RUNNER_TEMP ('archive-validation-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($root) | Out-Null
$required=@('ui-surface.exe','native-test-manager.exe','START-NATIVE-DX12.bat','SDL2.dll','SDL2_ttf.dll','wgpu_native.dll')
function Make-Zip([string]$path,[string[]]$entries,[string]$linked='') {
    $env:YAPPY_TEST_ZIP=$path
    $env:YAPPY_TEST_ENTRIES=ConvertTo-Json -InputObject @($entries) -Compress
    $env:YAPPY_TEST_LINKED=$linked
    python experiments/native-window/updater/test_make_zip.py
    if ($LASTEXITCODE -ne 0) { throw 'Could not create test ZIP' }

}
try {
    $valid=Join-Path $root 'valid.zip';$dest=Join-Path $root 'valid'
    Make-Zip $valid ($required+@('components/new-helper.exe','nested/data.json','empty/'))
    [IO.Directory]::CreateDirectory($dest) | Out-Null
    Install-Archive $valid $dest
    foreach($path in @('components/new-helper.exe','nested/data.json','empty')) {
        if (!(Test-Path -LiteralPath (Join-Path $dest $path))) { throw "Valid entry missing: $path" }
    }
    if ((Get-Content -LiteralPath (Join-Path $dest 'nested/data.json') -Stream Zone.Identifier -Raw) -notmatch 'ZoneId=3') { throw 'Internet origin missing' }
    $bad=@('../escape','x/../../escape','x\..\escape','/root','C:/absolute','file:stream','bad./name','a//b','NUL.txt','sub/COM1','sub/<bad>','sub/.','sub/..','.archive-sha256')
    $index=0
    foreach($name in $bad) {
        $zip=Join-Path $root "bad-$index.zip";$out=Join-Path $root "bad-$index"
        Make-Zip $zip ($required+@($name));[IO.Directory]::CreateDirectory($out) | Out-Null
        $rejected=$false;try { Install-Archive $zip $out } catch { $rejected=$true }
        if (!$rejected) { throw "Accepted unsafe path: $name" }
        if (@(Get-ChildItem -LiteralPath $out -Force).Count) { throw 'Validation extracted before rejection' }
        $index++
    }
    foreach($entries in @(@('nested/X','nested/x'),@('link'))) {
        $zip=Join-Path $root "bad-$index.zip";$out=Join-Path $root "bad-$index"
        Make-Zip $zip ($required+$entries) $(if ($entries.Count -eq 1) {'link'} else {''})
        [IO.Directory]::CreateDirectory($out) | Out-Null
        $rejected=$false;try { Install-Archive $zip $out } catch { $rejected=$true }
        if (!$rejected) { throw 'Accepted duplicate or symlink entry' }
        $index++
    }
    Write-Host 'Archive validation tests passed.'
} finally { Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue }
