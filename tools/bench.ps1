# Runs a script of the test bench with a single command.
#
#   powershell -ExecutionPolicy Bypass -File tools/bench.ps1 boot
#
# Builds the launcher when it is missing, lets the bench build the
# translated game when it is missing and leaves the summary and the
# screenshots under target\bench\out\<script>. No window opens: the game
# draws on a surface in memory and its process runs without a console.

param(
    [Parameter(Position = 0, Mandatory = $true)][string]$Script,
    [string]$Game = "",
    [string]$Out = "",
    [string]$Data = "",
    [switch]$Rebuild,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
if (-not $Data) { $Data = Join-Path $root 'target\bench\data' }
$Data = [System.IO.Path]::GetFullPath($Data)
New-Item -ItemType Directory -Force -Path $Data | Out-Null
$env:RECOMPLAUNCHER_DATA = $Data

$candidate = $Script
if (-not (Test-Path -LiteralPath $candidate)) {
    $candidate = Join-Path $root "tools\bench\$Script"
    if (-not [System.IO.Path]::GetExtension($candidate)) { $candidate += '.txt' }
}
if (-not (Test-Path -LiteralPath $candidate)) { throw "script not found: $Script" }
$scriptPath = [System.IO.Path]::GetFullPath((Resolve-Path -LiteralPath $candidate).Path)

if (-not $Out) {
    $stem = [System.IO.Path]::GetFileNameWithoutExtension($scriptPath)
    $Out = Join-Path $root "target\bench\out\$stem"
}
$Out = [System.IO.Path]::GetFullPath($Out)
New-Item -ItemType Directory -Force -Path $Out | Out-Null

$launcher = Join-Path $root 'target\release\s3-launcher.exe'
if (-not $SkipBuild) {
    # The launcher carries the runtime inside it: a change of the
    # runtime is built into it, or the bench measures the runtime of
    # before.
    Push-Location $root
    try {
        & cargo build --release -p s3-launcher
        if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
    } finally {
        Pop-Location
    }
}
if (-not (Test-Path -LiteralPath $launcher)) { throw "s3-launcher is not built: $launcher" }

$arguments = @('bench', $scriptPath, "--out=$Out")
if ($Game) { $arguments += "--game=$Game" }
if ($Rebuild) { $arguments += '--rebuild' }
& $launcher @arguments
exit $LASTEXITCODE
