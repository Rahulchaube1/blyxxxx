[CmdletBinding()]
param([string] $Channel)
$ErrorActionPreference = 'Stop'
$project = 'https://github.com/Rahulchaube1/blyxxxx'
$tag = $env:BLYX_INSTALL_TAG
if (-not $tag) {
    $releaseUrl = & curl.exe -q --proto '=https' --proto-redir '=https' --fail --silent --show-error --location --retry 2 --output NUL --write-out '%{url_effective}' "$project/releases/latest"
    if ($LASTEXITCODE -ne 0 -or -not $releaseUrl.StartsWith("$project/releases/tag/", [StringComparison]::Ordinal)) {
        throw 'Could not resolve the latest public Blyx release. Set BLYX_INSTALL_TAG to a specific version to retry.'
    }
    $tag = ([uri]$releaseUrl).Segments[-1]
}
if ($tag -notmatch '^v[0-9]+\.[0-9]+\.[0-9]+$') { throw "Invalid hosted release tag: $tag" }
if ([System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') { throw 'The Windows package requires x64.' }
$target = 'x86_64-pc-windows-msvc'
$base = "$project/releases/download/$tag"
$temp = Join-Path ([System.IO.Path]::GetTempPath()) ("blyxup-install-" + [guid]::NewGuid())
[System.IO.Directory]::CreateDirectory($temp) | Out-Null
function Get-Digest([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    $sha = [Security.Cryptography.SHA256]::Create()
    try { return ([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-', '') }
    finally { $sha.Dispose(); $stream.Dispose() }
}
function Get-VerifiedFile([string]$Name, [string]$OutFile) {
    $hits = @($sums | Where-Object { $_ -match ('^[a-fA-F0-9]{64}\s+\*?' + [regex]::Escape($Name) + '$') })
    if ($hits.Count -ne 1) { throw "The release $tag has no unique checksum for $Name." }
    Invoke-WebRequest -UseBasicParsing -Uri "$base/$Name" -OutFile $OutFile
    $hash = Get-Digest $OutFile
    if ($hash -ne $hits[0].Substring(0, 64)) { throw "SHA-256 mismatch for $Name" }
}
try {
    $sumFile = Join-Path $temp 'SHA256SUMS'
    Invoke-WebRequest -UseBasicParsing -Uri "$base/SHA256SUMS" -OutFile $sumFile
    $sums = [IO.File]::ReadAllLines($sumFile)
    $manager = "blyxup-$target.exe"
    if ($sums -match ([regex]::Escape($manager) + '$')) {
        $exe = Join-Path $temp 'blyxup.exe'
        Get-VerifiedFile $manager $exe
        if (-not $Channel) { $Channel = $tag }
        & $exe install $Channel
        if ($LASTEXITCODE -ne 0) { throw "blyxup exited $LASTEXITCODE" }
    } else {
        if ($Channel -and $Channel -ne 'stable' -and $Channel -ne $tag) {
            throw "$tag predates blyxup. This installer can install its hosted compiler."
        }
        $archive = Join-Path $temp 'download.zip'
        Get-VerifiedFile "blyx-$tag-$target.zip" $archive
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [IO.Compression.ZipFile]::OpenRead($archive)
        $exe = Join-Path $temp 'blyxc.exe'
        try {
            $entry = $zip.GetEntry('blyxc.exe')
            if (-not $entry) { throw 'Compiler missing from archive' }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $exe)
        } finally { $zip.Dispose() }
        if ((& $exe --version) -ne "blyxc $($tag.Substring(1))" -or $LASTEXITCODE -ne 0) { throw 'Unexpected compiler version' }
        $homeDir = if ($env:BLYXUP_HOME) { $env:BLYXUP_HOME } else { Join-Path $env:USERPROFILE '.blyx' }
        $dest = Join-Path $homeDir "legacy/$tag/$target"
        [IO.Directory]::CreateDirectory($dest) | Out-Null
        $destination = Join-Path $dest 'blyxc.exe'
        if ([IO.File]::Exists($destination)) {
            if ((Get-Digest $destination) -ne (Get-Digest $exe)) { throw "$destination already contains a different file" }
        } else {
            $stage = Join-Path $dest ('.blyxc-' + [guid]::NewGuid())
            try { [IO.File]::Copy($exe, $stage); [IO.File]::Move($stage, $destination) }
            finally { if ([IO.File]::Exists($stage)) { [IO.File]::Delete($stage) } }
        }
        Write-Output "Installed Blyx $tag. Add $dest to PATH. This release predates blyxup and Nest bundling."
    }
} finally {
    foreach ($name in 'SHA256SUMS','download.zip','blyxup.exe','blyxc.exe') {
        $file = Join-Path $temp $name
        if ([IO.File]::Exists($file)) { [IO.File]::Delete($file) }
    }
    [IO.Directory]::Delete($temp)
}
