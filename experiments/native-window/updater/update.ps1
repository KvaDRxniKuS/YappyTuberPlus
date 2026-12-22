$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$repo = 'KvaDRxniKuS/YappyTuberPlus'
$prefix = 'native-test-e287965b-'
$zipName = 'YappyTuberPlus-native-windows-test.zip'
$hashName = 'SHA256SUMS.txt'
$root = [IO.Path]::GetFullPath($env:YAPPY_NATIVE_UPDATER_ROOT)
$homeDir = Join-Path $root '.yappytuber-native-test'
$ownerName = '.yappytuber-native-test-owner'
$ownerText = 'YappyTuberPlus native prototype updater v1'
$stage = $null
function Fail([string]$message) { throw $message }
function Ensure-NotReparse([string]$path) {
    if (Test-Path -LiteralPath $path) {
        $item = Get-Item -LiteralPath $path -Force
        if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) { Fail "Refusing linked updater directory: $path" }
    }
}
function Install-Archive([string]$archive,[string]$destination) {
    if (-not [Reflection.Assembly]::LoadWithPartialName('System.IO.Compression.FileSystem')) { Fail 'Windows ZIP support is unavailable.' }
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        if ($zip.Entries.Count -gt 300) { Fail 'Too many files in archive.' }
        $seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        $total = [long]0
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName.Replace('\','/')
            if ($name.EndsWith('/')) { continue }
            if (-not $seen.Add($name)) { Fail "Duplicate archive entry: $name" }
            $valid = ($name -match '^(?i:ui-surface\.exe|native-test-manager\.exe|UPDATE-NATIVE-TEST\.bat|START-NATIVE-TEST\.bat|README\.txt|compare_metrics\.py|[a-z0-9_.-]+\.dll)$') -or
                     ($name -match '^(?i:licenses)/(sdl|ttf|wgpu)/[a-zA-Z0-9_.-]+$')
            if (!$valid -or $name.Contains('..')) { Fail "Unexpected archive entry: $name" }
            if ($entry.Length -gt 67108864) { Fail 'Archive member is too large.' }
            $total += $entry.Length
            if ($total -gt 201326592) { Fail 'Archive contents are too large.' }
        }
        foreach ($required in @('ui-surface.exe','native-test-manager.exe','SDL2.dll','SDL2_ttf.dll','wgpu_native.dll')) {
            if (-not $seen.Contains($required)) { Fail "Missing required archive entry: $required" }
        }
        foreach ($entry in $zip.Entries) {
            $name=$entry.FullName.Replace('\','/')
            if ($name.EndsWith('/')) { continue }
            $target=Join-Path $destination $name
            $parent=[IO.Path]::GetDirectoryName($target)
            [IO.Directory]::CreateDirectory($parent) | Out-Null
            $source=$entry.Open()
            try {
                $output=[IO.File]::Open($target,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
                try {
                    $buffer=New-Object byte[] 65536
                    [long]$written=0
                    while (($n=$source.Read($buffer,0,$buffer.Length)) -gt 0) {
                        $written += $n
                        if ($written -gt $entry.Length -or $written -gt 67108864) { Fail 'Archive member exceeded its declared length.' }
                        $output.Write($buffer,0,$n)
                    }
                    if ($written -ne $entry.Length) { Fail 'Archive member length mismatch.' }
                } finally { $output.Dispose() }
            } finally { $source.Dispose() }
            if ($name -match '(?i)\.(exe|dll|bat|py)$') {
                # Preserve the Internet-zone origin. Never suppress SmartScreen/AV.
                Set-Content -LiteralPath $target -Stream 'Zone.Identifier' -Value "[ZoneTransfer]`r`nZoneId=3" -Encoding ASCII
            }
        }
    } finally { $zip.Dispose() }
}
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $headers=@{'User-Agent'='YappyTuberPlus-native-test-updater';'Accept'='application/vnd.github+json'}
    Write-Host 'Checking the experimental test releases on GitHub...'
    $releases=Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/releases?per_page=100" -Headers $headers
    $candidates=@($releases | Where-Object { $_.prerelease -and !$_.draft -and $_.tag_name -match ('^'+[regex]::Escape($prefix)+'[0-9]+-[0-9]+$') } | Sort-Object published_at -Descending)
    if (!$candidates.Count) { Fail 'No published prototype test release found.' }
    $release=$candidates[0];$tag=[string]$release.tag_name
    $zipAsset=@($release.assets | Where-Object { $_.name -ceq $zipName })
    $hashAsset=@($release.assets | Where-Object { $_.name -ceq $hashName })
    if ($zipAsset.Count -ne 1 -or $hashAsset.Count -ne 1) { Fail 'Release is incomplete or has duplicate assets.' }
    $expectedBase="https://github.com/$repo/releases/download/$tag/"
    if ($zipAsset[0].browser_download_url -cne ($expectedBase+$zipName) -or $hashAsset[0].browser_download_url -cne ($expectedBase+$hashName)) { Fail 'Unexpected release asset URL.' }
    if ([long]$zipAsset[0].size -le 0 -or [long]$zipAsset[0].size -gt 67108864 -or [long]$hashAsset[0].size -gt 1024) { Fail 'Unexpected download size.' }
    Ensure-NotReparse $homeDir
    if (Test-Path -LiteralPath $homeDir) {
        $marker=Join-Path $homeDir $ownerName
        if (!(Test-Path -LiteralPath $marker -PathType Leaf) -or [IO.File]::ReadAllText($marker) -cne $ownerText) { Fail 'Updater directory exists without its ownership marker; nothing was changed.' }
    } else {
        [IO.Directory]::CreateDirectory($homeDir) | Out-Null
        $marker=Join-Path $homeDir $ownerName
        $markerStream=[IO.File]::Open($marker,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
        try { $markerBytes=[Text.Encoding]::UTF8.GetBytes($ownerText);$markerStream.Write($markerBytes,0,$markerBytes.Length) } finally { $markerStream.Dispose() }
    }
    $versions=Join-Path $homeDir 'versions';Ensure-NotReparse $versions
    [IO.Directory]::CreateDirectory($versions) | Out-Null
    $stage=Join-Path $homeDir ('stage-'+[guid]::NewGuid().ToString('N'))
    [IO.Directory]::CreateDirectory($stage) | Out-Null
    $archive=Join-Path $stage $zipName;$hashFile=Join-Path $stage $hashName
    Write-Host "Downloading $tag ..."
    Invoke-WebRequest -Uri $hashAsset[0].browser_download_url -Headers $headers -OutFile $hashFile
    if ((Get-Item -LiteralPath $hashFile).Length -gt 1024) { Fail 'Hash manifest too large.' }
    $hashText=[IO.File]::ReadAllText($hashFile).Trim()
    if ($hashText -cnotmatch '^([a-f0-9]{64})  YappyTuberPlus-native-windows-test\.zip$') { Fail 'Invalid hash manifest.' }
    $expected=$Matches[1]
    Invoke-WebRequest -Uri $zipAsset[0].browser_download_url -Headers $headers -OutFile $archive
    if ((Get-Item -LiteralPath $archive).Length -ne [long]$zipAsset[0].size) { Fail 'Downloaded archive size mismatch.' }
    $hasher=[Security.Cryptography.SHA256]::Create()
    $stream=[IO.File]::OpenRead($archive)
    try { $digest=$hasher.ComputeHash($stream) } finally { $stream.Dispose();$hasher.Dispose() }
    $actual=([BitConverter]::ToString($digest)).Replace('-','').ToLowerInvariant()
    if ($actual -cne $expected) { Fail 'Archive integrity check failed.' }
    $newDir=Join-Path $versions $tag
    Ensure-NotReparse $newDir
    if (Test-Path -LiteralPath $newDir) {
        $installedHash=Join-Path $newDir '.archive-sha256'
        if (!(Test-Path -LiteralPath $installedHash -PathType Leaf) -or [IO.File]::ReadAllText($installedHash) -cne $actual) { Fail 'Version directory already exists but is not this verified package.' }
        foreach ($required in @('ui-surface.exe','SDL2.dll','SDL2_ttf.dll','wgpu_native.dll')) { if (!(Test-Path -LiteralPath (Join-Path $newDir $required) -PathType Leaf)) { Fail "Existing version is incomplete: $required" } }
    } else {
        $unpacked=Join-Path $stage 'package';[IO.Directory]::CreateDirectory($unpacked) | Out-Null
        Install-Archive $archive $unpacked
        [IO.File]::WriteAllText((Join-Path $unpacked '.archive-sha256'),$actual)
        [IO.Directory]::Move($unpacked,$newDir)
    }
    $pointer=Join-Path $homeDir 'current.txt';Ensure-NotReparse $pointer
    $tempPointer=Join-Path $stage 'current.txt'
    [IO.File]::WriteAllText($tempPointer,$tag,[Text.Encoding]::ASCII)
    if (Test-Path -LiteralPath $pointer) { [IO.File]::Replace($tempPointer,$pointer,(Join-Path $stage 'previous-pointer.txt')) } else { [IO.File]::Move($tempPointer,$pointer) }
    Write-Host "Installed: $tag"
    Write-Host 'Existing projects, CSV files and previous prototype versions were not modified.'
    Write-Host 'This is unsigned experimental software. Hash verification is not a malware scan.'
    Write-Host 'Use START-NATIVE-TEST.bat. Do not bypass antivirus or SmartScreen warnings.'
    exit 0
} catch {
    Write-Host ("Update failed: " + $_.Exception.Message)
    Write-Host 'The previously selected version and your files were not replaced.'
    exit 1
} finally {
    if ($stage -and (Test-Path -LiteralPath $stage)) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
}
