$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$repo = 'KvaDRxniKuS/YappyTuberPlus'
$prefix = 'native-test-e287965b-'
$zipName = 'YappyTuberPlus-native-windows-full.zip'
$hashName = 'SHA256SUMS.txt'
$root = [IO.Path]::GetFullPath($env:YAPPY_NATIVE_UPDATER_ROOT)
$homeDir = Join-Path $root '.yappytuber-native-test'
$ownerName = '.yappytuber-native-test-owner'
$ownerText = 'YappyTuberPlus native prototype updater v1'
$stage = $null
function Fail([string]$message) { throw $message }
# Report only the phase and non-sensitive HTTP metadata; a 403 can have
# several causes and must not automatically be presented as a rate limit.
function Describe-UpdateError([string]$phase,$record) {
    $description="Update failed during ${phase}: " + $record.Exception.Message
    $response=$record.Exception.Response
    if ($null -ne $response) {
        $status=$null
        try { $status=[int]$response.StatusCode } catch {}
        if ($null -ne $status -and $status -ge 100 -and $status -le 599) { $description += " (HTTP $status)" }
        foreach ($name in @('X-RateLimit-Remaining','X-RateLimit-Reset','Retry-After')) {
            try { $value=[string]$response.Headers[$name] } catch { $value='' }
            if ($value -cmatch '^[0-9]{1,20}$') { $description += "; ${name}=$value" }
        }
    }
    return $description
}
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
        $files = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
        $total = [long]0
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName.Replace('\','/')
            $isDir = $name.EndsWith('/')
            $clean = if ($isDir) { $name.Substring(0,$name.Length-1) } else { $name }
            if (!$clean -or $clean.Length -gt 240 -or $clean.StartsWith('/')) { Fail "Invalid archive path: $name" }
            foreach ($part in $clean.Split('/')) {
                # Windows strips trailing dots/spaces and recognizes DOS device
                # names even with an extension; reject aliases and ADS syntax.
                if (!$part -or $part -eq '.' -or $part -eq '..' -or $part.Length -gt 255 -or
                    $part -match '[<>:"|?*\x00-\x1f]' -or $part -match '[. ]$' -or
                    $part -match '^(?i:CON|PRN|AUX|NUL|COM[1-9¹²³]|LPT[1-9¹²³])(?:\..*)?$') { Fail "Invalid archive path: $name" }
            }
            if ($clean -ieq '.archive-sha256' -or $clean -ilike '.archive-sha256/*') { Fail "Reserved archive path: $name" }
            if (-not $seen.Add($clean)) { Fail "Duplicate archive entry: $name" }
            # ZIP Unix symlinks and Windows reparse points are never installed.
            $attrs = [uint32]([int64]$entry.ExternalAttributes -band 0xffffffffL)
            if (($attrs -band 0x400) -ne 0 -or (($attrs -shr 16) -band 0xf000) -eq 0xa000) { Fail "Linked archive entry: $name" }
            if ($isDir) { continue }
            [void]$files.Add($clean)
            if ($entry.Length -gt 67108864) { Fail 'Archive member is too large.' }
            $total += $entry.Length
            if ($total -gt 201326592) { Fail 'Archive contents are too large.' }
        }
        foreach ($required in @('ui-surface.exe','native-test-manager.exe','START-NATIVE-DX12.bat','SDL2.dll','SDL2_ttf.dll','wgpu_native.dll')) {
            if (-not $files.Contains($required)) { Fail "Missing required archive entry: $required" }
        }
        foreach ($entry in $zip.Entries) {
            $name=$entry.FullName.Replace('\','/')
            if ($name.EndsWith('/')) { [IO.Directory]::CreateDirectory((Join-Path $destination $name)) | Out-Null; continue }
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
            # Preserve the Internet-zone origin for all file types.
            Set-Content -LiteralPath $target -Stream 'Zone.Identifier' -Value "[ZoneTransfer]`r`nZoneId=3" -Encoding ASCII
        }
    } finally { $zip.Dispose() }
}
$phase='initialization'
try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    $headers=@{'User-Agent'='YappyTuberPlus-native-test-updater';'Accept'='application/vnd.github+json'}
    Write-Host 'Checking the experimental test build in the repository...'
    $branch='arena/e287965b-yappytuberplus'
    $phase='checking repository branch'
    $branchInfo=Invoke-RestMethod -Uri "https://api.github.com/repos/$repo/branches/$branch" -Headers $headers
    $commit=[string]$branchInfo.commit.sha
    if ($commit -cnotmatch '^[a-f0-9]{40}$') { Fail 'Invalid repository commit identifier.' }
    # Resolve the branch once: manifest and archive must come from the same commit.
    $base="https://github.com/$repo/raw/$commit/native-test-build"
    $phase='loading build manifest'
    $manifest=Invoke-RestMethod -Uri "$base/manifest-full.json" -Headers $headers
    $tag=[string]$manifest.version
    if ($tag -cnotmatch ('^'+[regex]::Escape($prefix)+'[0-9]+-[0-9]+$')) { Fail 'Invalid build version.' }
    $expected=[string]$manifest.sha256
    if ($expected -cnotmatch '^[a-f0-9]{64}$') { Fail 'Invalid archive hash.' }
    $size=[long]$manifest.size
    if ($size -le 0 -or $size -gt 67108864) { Fail 'Unexpected archive size.' }
    $phase='preparing isolated staging directory'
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
    $archive=Join-Path $stage $zipName
    Write-Host "Downloading $tag ..."
    $phase='downloading package'
    Invoke-WebRequest -Uri "$base/$zipName" -Headers $headers -OutFile $archive
    $phase='verifying package'
    if ((Get-Item -LiteralPath $archive).Length -ne $size) { Fail 'Downloaded archive size mismatch.' }
    $hasher=[Security.Cryptography.SHA256]::Create()
    $stream=[IO.File]::OpenRead($archive)
    try { $digest=$hasher.ComputeHash($stream) } finally { $stream.Dispose();$hasher.Dispose() }
    $actual=([BitConverter]::ToString($digest)).Replace('-','').ToLowerInvariant()
    if ($actual -cne $expected) { Fail 'Archive integrity check failed.' }
    $phase='installing package'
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
    $phase='selecting installed version'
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
    Write-Host (Describe-UpdateError $phase $_)
    Write-Host 'The previously selected version and your files were not replaced.'
    exit 1
} finally {
    if ($stage -and (Test-Path -LiteralPath $stage)) { Remove-Item -LiteralPath $stage -Recurse -Force -ErrorAction SilentlyContinue }
}
