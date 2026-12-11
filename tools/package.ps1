# Makes the folder of a release: the launcher and the files that go with it.
#
# The folder is the same on every system, so RecompLauncher, a player
# and the archive of the release all find the same files.
param(
    [string]$Version = "",
    [string]$OutDir = "dist"
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Version) {
    $Version = (Select-String -Path 'Cargo.toml' -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
}
$platform = if ($env:OS -eq 'Windows_NT') { 'Windows-x64' } else { 'Linux-x64' }
$name = "the-settlers-3-recomp-$Version-$platform"
$folder = Join-Path $OutDir $name
$exe = if ($env:OS -eq 'Windows_NT') { 's3-launcher.exe' } else { 's3-launcher' }
$built = Join-Path $root "target/release/$exe"

if (-not (Test-Path $built)) {
    throw "the launcher is not built: $built"
}

New-Item -ItemType Directory -Force -Path $folder | Out-Null
Copy-Item $built $folder
foreach ($file in 'recomplauncher.json', 'README.md', 'LICENSE', 'CREDITS.md', 'PRIVACY.md', 'LEGAL.md') {
    Copy-Item (Join-Path $root $file) $folder
}

if ($env:OS -eq 'Windows_NT') {
    $archive = Join-Path $OutDir "$name.zip"
    Remove-Item $archive -ErrorAction SilentlyContinue
    Compress-Archive -Path $folder -DestinationPath $archive
} else {
    $archive = Join-Path $OutDir "$name.tar.gz"
    Remove-Item $archive -ErrorAction SilentlyContinue
    tar -czf $archive -C $OutDir $name
}

Write-Output $folder
Write-Output $archive
