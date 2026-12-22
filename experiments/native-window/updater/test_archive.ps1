$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$text=Get-Content -LiteralPath 'experiments/native-window/updater/update.ps1' -Raw -Encoding UTF8
$match=[regex]::Match($text,'(?m)^try\s*\{\s*\r?\n\s*\[Net\.ServicePointManager\]')
if (!$match.Success) { throw 'Cannot isolate updater archive functions' }
. ([scriptblock]::Create($text.Substring($text.IndexOf('function Fail'),$match.Index-$text.IndexOf('function Fail'))))
$root=Join-Path $env:RUNNER_TEMP ('archive-validation-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($root) | Out-Null
$required=@('ui-surface.exe','native-test-manager.exe','START-NATIVE-DX12.bat','SDL2.dll','SDL2_ttf.dll','wgpu_native.dll')
function Make-Zip([string]$path,[string[]]$entries,[string]$linked='') {
    $z=[IO.Compression.ZipFile]::Open($path,[IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach($name in $entries) {
            $entry=$z.CreateEntry($name)
            if ($name -eq $linked) { $entry.ExternalAttributes=-1577058304 } # Unix symlink mode 0120000
            if (!$name.EndsWith('/')) {
                $stream=$entry.Open()
                try { $stream.WriteByte(65) } finally { $stream.Dispose() }
            }
        }
    } finally { $z.Dispose() }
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
    $bad=@('../escape','x/../../escape','x\..\escape','/root','C:/absolute','file:stream','bad./name','a//b','NUL.txt','sub/COM1','sub/<bad>','sub/.','sub/..','.archive-sha256','file' + [char]1)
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
