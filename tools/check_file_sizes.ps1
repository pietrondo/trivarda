$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$limit = 600
$files = @()
foreach ($dir in @('crates', 'tools')) {
    $path = Join-Path $root $dir
    if (-not (Test-Path $path)) { continue }
    $files += Get-ChildItem -Path $path -Recurse -File -Include *.rs, *.ps1, *.py |
        Where-Object { $_.FullName -notmatch '\\target\\' }
}
$tooLong = foreach ($file in $files) {
    $lines = (Get-Content -LiteralPath $file.FullName | Measure-Object -Line).Lines
    if ($lines -gt $limit) {
        [PSCustomObject]@{ Lines = $lines; File = $file.FullName.Replace("$root\", '') }
    }
}
if ($tooLong) {
    $tooLong | Sort-Object Lines -Descending | Format-Table -AutoSize | Out-String | Write-Output
    Write-Error "$($tooLong.Count) file(s) over $limit lines."
    exit 1
}
Write-Output "OK: $($files.Count) source files, all at most $limit lines."
