# Scans the repository for secrets.
#
# betterleaks is the scanner of the project, gitleaks is the second pair of
# eyes. Neither binary is in the repository: they are installed on the
# machine.
#   https://github.com/betterleaks/betterleaks
#   https://github.com/gitleaks/gitleaks
param(
    [string]$Source = (Split-Path -Parent $PSScriptRoot)
)

$scanners = @(
    @{ Name = 'betterleaks'; Path = (Join-Path $env:USERPROFILE '.local\bin\betterleaks.exe') },
    @{ Name = 'gitleaks'; Path = (Join-Path $env:USERPROFILE '.local\bin\gitleaks.exe') }
)

$found = $false
foreach ($scanner in $scanners) {
    $binary = $scanner.Path
    if (-not (Test-Path $binary)) {
        $command = Get-Command $scanner.Name -ErrorAction SilentlyContinue
        if ($null -eq $command) {
            Write-Output "$($scanner.Name) is not installed: it is skipped"
            continue
        }
        $binary = $command.Source
    }
    Write-Output "Scanning $Source with $($scanner.Name)"
    & $binary detect --source $Source --redact --no-banner
    if ($LASTEXITCODE -ne 0) {
        $found = $true
        Write-Output "$($scanner.Name) found something."
    }
}

if ($found) {
    throw 'Secrets were found. They are never committed: fix the files that are named.'
}
Write-Output 'No secrets found.'
