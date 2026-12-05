# Helpers for scripts/smoke-installer-windows.ps1, dot-sourced by it and by
# scripts/test-installer-smoke-lib.ps1. Defining these functions changes nothing on
# the machine.

# Runs $Command in a new Windows PowerShell process and returns its exit code as a
# single [int].
#
# PowerShell returns everything a function writes to its output stream, so a
# native command's standard output must never reach it: before this was fixed,
# "powershell.exe ...; return $LASTEXITCODE" returned @(<child output>, 0) when
# the child printed anything, and "$code -ne 0" on that array is true. The child's
# output is sent to the host instead (still visible in the log), and a missing
# exit code counts as a failure.
#
# -FreshPath gives the child the PATH a newly opened terminal would get: Machine +
# User from the registry, not this process's PATH. It only affects the child.
function Invoke-InNewShell {
    param(
        [Parameter(Mandatory = $true)][string]$Command,
        [switch]$FreshPath
    )
    $script = $Command
    if ($FreshPath) {
        $script = "`$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User'); $Command"
    }
    $global:LASTEXITCODE = $null
    & powershell.exe -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command $script | Out-Host
    $code = $global:LASTEXITCODE
    if ($null -eq $code) { return [int]1 }
    return [int]$code
}
