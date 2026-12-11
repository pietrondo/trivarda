# Scans the repository for secrets with gitleaks.
#
# The binary is not in the repository: it is installed on the machine.
#   https://github.com/gitleaks/gitleaks/releases
param(
    [string]$Source = (Split-Path -Parent $PSScriptRoot)
)

$gitleaks = Join-Path $env:USERPROFILE '.local\bin\gitleaks.exe'
if (-not (Test-Path $gitleaks)) {
    $gitleaks = 'gitleaks'
}

Write-Output "Scanning $Source for secrets"
& $gitleaks detect --source $Source --redact --no-banner
if ($LASTEXITCODE -ne 0) {
    throw "gitleaks found secrets. Nothing of them is committed: fix the files it names."
}
Write-Output "No secrets found."
