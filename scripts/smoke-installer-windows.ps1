# Clean-machine installer smoke test for Windows (Tasks 1047, 1048, 1087).
# Runs in the release workflow on a fresh GitHub runner. It MODIFIES the
# current user's PATH and installs software, so only run it locally on a
# disposable VM:  scripts/smoke-installer-windows.ps1 -Installer <setup.exe>
#
# Checks: silent install; a *new* shell (PATH rebuilt from the registry, as a
# newly opened terminal would) resolves `jsonfmt` and passes the CLI smoke
# test; the GUI starts; reinstall (upgrade path) does not duplicate the PATH
# entry; uninstall removes files and the PATH entry.
param([Parameter(Mandatory = $true)][string]$Installer)
$ErrorActionPreference = "Continue"
function Fail($msg) { [Console]::Error.WriteLine("INSTALLER SMOKE FAIL: $msg"); exit 1 }

$installDir = Join-Path $env:LOCALAPPDATA "JSON Formatter"
$scripts = $PSScriptRoot

function Get-UserPathEntries {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("Environment")
    $raw = [string]$k.GetValue("Path", "", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    @($raw -split ";" | Where-Object { $_ })
}

function Invoke-InNewShell([string]$command) {
    # A new terminal gets PATH from the registry, not from this process.
    $wrapped = "`$env:Path = [Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User'); $command"
    powershell.exe -NoProfile -ExecutionPolicy Bypass -Command $wrapped
    return $LASTEXITCODE
}

function Install-Once {
    $p = Start-Process -FilePath $Installer -ArgumentList "/S" -Wait -PassThru
    if ($p.ExitCode -ne 0) { Fail "installer exit code $($p.ExitCode)" }
}

"== install"
Install-Once
foreach ($exe in "jsonfmt.exe", "jsonfmt-gui.exe") {
    if (-not (Test-Path (Join-Path $installDir $exe))) { Fail "$exe not installed in $installDir" }
}
$entries = Get-UserPathEntries | Where-Object { $_.TrimEnd('\') -eq $installDir }
if ($entries.Count -ne 1) { Fail "expected exactly one PATH entry for $installDir, found $($entries.Count)" }

"== CLI from a new terminal"
$code = Invoke-InNewShell "& '$scripts\smoke-cli.ps1'"
if ($code -ne 0) { Fail "CLI smoke test via PATH failed ($code)" }

"== GUI launch"
$gui = Start-Process -FilePath (Join-Path $installDir "jsonfmt-gui.exe") -PassThru
Start-Sleep -Seconds 8
if ($gui.HasExited) { Fail "GUI exited early with code $($gui.ExitCode)" }
Stop-Process -Id $gui.Id -Force

"== reinstall (upgrade path)"
Install-Once
$entries = Get-UserPathEntries | Where-Object { $_.TrimEnd('\') -eq $installDir }
if ($entries.Count -ne 1) { Fail "PATH entry duplicated after reinstall ($($entries.Count))" }
$code = Invoke-InNewShell "jsonfmt --version"
if ($code -ne 0) { Fail "jsonfmt missing after reinstall" }

"== uninstall"
$un = Start-Process -FilePath (Join-Path $installDir "uninstall.exe") -ArgumentList "/S" -Wait -PassThru
# The NSIS uninstaller copies itself to %TEMP% and returns early; wait for removal.
for ($i = 0; $i -lt 30 -and (Test-Path (Join-Path $installDir "jsonfmt.exe")); $i++) { Start-Sleep -Seconds 1 }
if (Test-Path (Join-Path $installDir "jsonfmt.exe")) { Fail "jsonfmt.exe still present after uninstall" }
if (Get-UserPathEntries | Where-Object { $_.TrimEnd('\') -eq $installDir }) { Fail "PATH entry not removed" }
$code = Invoke-InNewShell "if (Get-Command jsonfmt -ErrorAction SilentlyContinue) { exit 1 } else { exit 0 }"
if ($code -ne 0) { Fail "jsonfmt still resolvable after uninstall" }

"Installer smoke test passed."
