# Local quality gate: the same four checks CI runs (Task 1116).
# Usage: pwsh scripts/check.ps1   (or: powershell -ExecutionPolicy Bypass -File scripts/check.ps1)
# Stops at the first failing step and exits with that step's status.
$ErrorActionPreference = "Continue"
Set-Location (Join-Path $PSScriptRoot "..")

$steps = @(
    @("fmt", "--all", "--", "--check"),
    @("clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"),
    @("test", "--workspace", "--locked"),
    @("build", "--workspace", "--locked")
)
foreach ($step in $steps) {
    $display = "cargo " + ($step -join " ")
    Write-Host "==> $display"
    & cargo @step
    if ($LASTEXITCODE -ne 0) {
        [Console]::Error.WriteLine("FAILED: $display")
        exit $LASTEXITCODE
    }
}
Write-Host "All checks passed."
