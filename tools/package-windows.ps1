param(
    [Parameter(Mandatory)] [string] $App,
    [Parameter(Mandatory)] [string] $MakeNsis,
    [Parameter(Mandatory)] [string] $Output,
    [ValidateSet('release', 'fast')] [string] $BuildProfile = 'release'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$appExe = Get-Item -LiteralPath $App
$compiler = (Get-Item -LiteralPath $MakeNsis).FullName
$nsisLicense = Join-Path (Split-Path $compiler -Parent) 'COPYING'
$version = ([regex]::Match((Get-Content -Raw (Join-Path $root 'Cargo.toml')), '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+)"')).Groups[1].Value
if (!$version -or $appExe.VersionInfo.FileVersion -ne $version) { throw 'Unexpected executable version' }
$pe = [IO.BinaryReader]::new($appExe.OpenRead())
try {
    $pe.BaseStream.Position = 0x3c
    $pe.BaseStream.Position = $pe.ReadInt32()
    if ($pe.ReadUInt32() -ne 0x4550 -or $pe.ReadUInt16() -ne 0x8664) { throw 'Expected an x64 PE executable' }
} finally {
    $pe.Dispose()
}

$status = git -C $root status --porcelain
if ($LASTEXITCODE -ne 0 -or $status) { throw 'Package from a committed checkout' }
$sourceCommit = git -C $root rev-parse HEAD
if ($LASTEXITCODE -ne 0) { throw 'Could not read source commit' }
$out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
if (Test-Path -LiteralPath $out) { throw 'Use a new output directory' }
New-Item -ItemType Directory -Path $out | Out-Null
$stem = "markdown-rust-win-x64-$version"
$setup = Join-Path $out "$stem-setup.exe"
$portable = Join-Path $out "$stem-portable.exe"

$licenseFolder = Join-Path $out 'license-material'
$licenseArchive = Join-Path $out 'THIRD_PARTY_LICENSES.zip'
& node (Join-Path $PSScriptRoot 'package-licenses.mjs') $licenseFolder
if ($LASTEXITCODE -ne 0) { throw 'Could not collect third-party license material' }
# Cargo registry archives can have timestamps from before the ZIP format's 1980 limit.
Get-ChildItem -LiteralPath $licenseFolder -Recurse -File | ForEach-Object {
    $_.LastWriteTime = [DateTime]::new(2000, 1, 1)
}
Compress-Archive -Path (Join-Path $licenseFolder '*') -DestinationPath $licenseArchive
if (!(Test-Path -LiteralPath $licenseArchive -PathType Leaf)) { throw 'License archive was not created' }
Copy-Item -LiteralPath $appExe.FullName -Destination $portable
& $compiler /WX /V3 "/DVERSION=$version" "/DOUTPUT=$setup" "/DROOT=$root" "/DAPP_EXE=$portable" "/DNSIS_LICENSE=$nsisLicense" "/DLICENSES=$licenseArchive" (Join-Path $root 'installer/setup.nsi')
if ($LASTEXITCODE -ne 0) { throw 'NSIS compilation failed' }
if ((Get-Item -LiteralPath $setup).VersionInfo.FileVersion -ne $version) { throw 'Setup version mismatch' }

$bundle = Join-Path $out 'portable'
New-Item -ItemType Directory -Path $bundle | Out-Null
Copy-Item -LiteralPath $portable -Destination (Join-Path $bundle 'MarkdownRust.exe')
Copy-Item -LiteralPath $licenseArchive -Destination $bundle
@('LICENSE', 'THIRD_PARTY_NOTICES.md', 'THIRD_PARTY_CRATES.txt') | ForEach-Object {
    Copy-Item -LiteralPath (Join-Path $root $_) -Destination $bundle
}
Compress-Archive -LiteralPath ((Get-ChildItem -LiteralPath $bundle).FullName) -DestinationPath (Join-Path $out "$stem-portable.zip")
@("Version $version", "Source commit $sourceCommit", "Cargo profile $BuildProfile") |
    Set-Content -LiteralPath (Join-Path $out 'BUILD.txt') -Encoding ASCII
& node (Join-Path $PSScriptRoot 'release-manifest.mjs') prepare $out $version (Join-Path $root 'docs/RELEASE-NOTES.md')
if ($LASTEXITCODE -ne 0) { throw 'Manifest preparation failed' }
Get-ChildItem -LiteralPath $out -File | Sort-Object Name | ForEach-Object {
    $digest = (Get-FileHash -LiteralPath $_.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$digest  $($_.Name)"
} | Set-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt') -Encoding ASCII
Get-Content -LiteralPath (Join-Path $out 'SHA256SUMS.txt')
