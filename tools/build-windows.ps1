param(
    [string] $Bash = 'C:\Program Files\Git\bin\bash.exe',
    [ValidateSet('release', 'fast')] [string] $BuildProfile = 'release',
    [ValidateRange(1, 128)] [int] $Jobs = [Environment]::ProcessorCount
)

$ErrorActionPreference = 'Stop'
$bashExe = (Get-Command -Name $Bash -CommandType Application).Source
$root = Split-Path $PSScriptRoot -Parent
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
$remaps = @($root, $root.Replace('\', '/'), "\\?\$root") | ForEach-Object {
    "--remap-path-prefix=$_=markdown-rust"
}
$env:CARGO_ENCODED_RUSTFLAGS = ($remaps + @('-C', 'link-arg=/PDBALTPATH:%_PDB%', '-C', 'target-feature=+crt-static')) -join [char]31
try {
    # Windows PowerShell can turn redirected native stderr (including Cargo progress) into errors.
    $ErrorActionPreference = 'Continue'
    & $bashExe (Join-Path $root 'cargo.sh') build --target x86_64-pc-windows-msvc --profile $BuildProfile --locked --jobs $Jobs
    $ErrorActionPreference = 'Stop'
    if ($LASTEXITCODE -ne 0) { throw 'Windows build failed' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
}
