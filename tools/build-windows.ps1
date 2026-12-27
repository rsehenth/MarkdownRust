param(
    [string] $Bash = 'C:\Program Files\Git\bin\bash.exe',
    [ValidateSet('release', 'fast')] [string] $BuildProfile = 'release',
    [ValidateRange(1, 128)] [int] $Jobs = [Environment]::ProcessorCount
)

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
$remaps = @($root, $root.Replace('\', '/'), "\\?\$root") | ForEach-Object {
    "--remap-path-prefix=$_=markdown-rust"
}
$env:CARGO_ENCODED_RUSTFLAGS = ($remaps + @('-C', 'link-arg=/PDBALTPATH:%_PDB%', '-C', 'target-feature=+crt-static')) -join [char]31
try {
    & $Bash (Join-Path $root 'cargo.sh') build --target x86_64-pc-windows-msvc --profile $BuildProfile --locked --jobs $Jobs
    if ($LASTEXITCODE -ne 0) { throw 'Windows build failed' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
}
