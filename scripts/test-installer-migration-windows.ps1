# Upgrade test for the Windows installer: JSON Formatter v0.2.1 -> SyntaxDesk (ADR 0016,
# packaging/nsis/README.md). It INSTALLS AND REMOVES SOFTWARE for the current user and edits
# the user's PATH and uninstall registry entries, so it refuses to run outside a disposable
# GitHub Actions runner unless -DisposableMachine is given (use that only on a throwaway VM).
#
#   scripts/test-installer-migration-windows.ps1 -Installer <SyntaxDesk setup.exe> -Legacy <v0.2.1 setup.exe>
#
# -Legacy must be the published jsonfmt-0.2.1-win-x64-setup.exe; its SHA-256 is pinned below.
#
# Scenarios: fresh install (files, Installed apps entry, shortcuts with and without /NS, PATH,
# start-up without writing preferences); upgrade (old app removed only after the new one is
# complete, user files, settings and an unrelated installation kept, PATH and shortcuts moved);
# old installation in an unexpected folder, with unexpected details or without its uninstaller
# (left alone); old uninstaller failing and an incomplete new install (old app kept, new install
# usable, a later run finishes the upgrade); uninstall (settings kept); reinstall.
param(
    [Parameter(Mandatory = $true)][string]$Installer,
    [Parameter(Mandatory = $true)][string]$Legacy,
    [switch]$DisposableMachine
)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true" -and -not $DisposableMachine) {
    throw "This test installs and removes software for the current user. Run it on a disposable runner or VM only (-DisposableMachine)."
}

$LegacySha256 = "9821966134db026e879b9a7374f6090f9266e3d8f2b8b677f4d2285101fdb85f" # v0.2.1, from its signed SHA256SUMS
$legacyDir = Join-Path $env:LOCALAPPDATA "JSON Formatter"
$newDir = Join-Path $env:LOCALAPPDATA "SyntaxDesk"
$legacyKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\JSON Formatter"
$newKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\SyntaxDesk"
$legacyLocationKey = "HKCU:\Software\Zuhaib Sohail\JSON Formatter"
$startMenu = [Environment]::GetFolderPath("Programs")
$settings = Join-Path $env:APPDATA "SyntaxDesk\settings.toml"
. (Join-Path $PSScriptRoot "installer-smoke-lib.ps1") # Invoke-InNewShell

function Fail($msg) { [Console]::Error.WriteLine("MIGRATION TEST FAIL: $msg"); exit 1 }
function Check($ok, $msg) { if (-not $ok) { Fail $msg } }

function Get-UserPathEntries {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey("Environment")
    $raw = [string]$k.GetValue("Path", "", [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames)
    @($raw -split ";" | Where-Object { $_ } | ForEach-Object { $_.TrimEnd('\') })
}
function Count-PathEntries($dir) { @(Get-UserPathEntries | Where-Object { $_ -eq $dir }).Count }

function Run-Setup($exe, [string[]]$arguments = @("/S")) {
    $p = Start-Process -FilePath $exe -ArgumentList $arguments -Wait -PassThru
    Check ($p.ExitCode -eq 0) "$exe $arguments exited with $($p.ExitCode)"
}
# NSIS uninstallers copy themselves to %TEMP% and return at once; _?= keeps them in place and
# makes Start-Process wait for the real result.
function Run-Uninstaller($dir) {
    $p = Start-Process -FilePath (Join-Path $dir "uninstall.exe") -ArgumentList "/S", "_?=$dir" -Wait -PassThru
    Remove-Item -LiteralPath (Join-Path $dir "uninstall.exe") -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $dir -ErrorAction SilentlyContinue # empty folders only
    $p.ExitCode
}
# The folder is always given: without /D the v0.2.1 installer reuses the folder of its last
# installation (kept in $legacyLocationKey, which its uninstaller does not remove), so a test
# after the custom-folder scenario would otherwise install into that folder again.
function Install-Legacy([string]$dir = $legacyDir) {
    Run-Setup $Legacy @("/S", "/D=$dir")
    Check (Test-Path $legacyKey) "the v0.2.1 installer did not register itself"
    Check (Test-Path (Join-Path $dir "jsonfmt-gui.exe")) "the v0.2.1 installer did not install into $dir"
}
function Reset-Machine {
    if (Test-Path (Join-Path $newDir "uninstall.exe")) { [void](Run-Uninstaller $newDir) }
    if (Test-Path (Join-Path $legacyDir "uninstall.exe")) { [void](Run-Uninstaller $legacyDir) }
    Check (-not (Test-Path $newKey) -and -not (Test-Path $legacyKey)) "could not reset to a clean state"
}
function Shortcut-Target($lnk) { (New-Object -ComObject WScript.Shell).CreateShortcut($lnk).TargetPath }
function Check-NewInstall($context) {
    foreach ($exe in "jsonfmt.exe", "jsonfmt-gui.exe", "uninstall.exe") {
        Check (Test-Path (Join-Path $newDir $exe)) "${context}: $exe not installed in $newDir"
    }
    $k = Get-ItemProperty $newKey
    Check ($k.DisplayName -eq "SyntaxDesk") "${context}: Installed apps entry is not named SyntaxDesk"
    Check ($k.Publisher -eq "Zuhaib Sohail") "${context}: unexpected publisher '$($k.Publisher)'"
    Check ($k.DisplayIcon -eq "`"$newDir\jsonfmt-gui.exe`"") "${context}: DisplayIcon is '$($k.DisplayIcon)'"
    Check ($k.UninstallString -eq "`"$newDir\uninstall.exe`"") "${context}: UninstallString is '$($k.UninstallString)'"
    $lnk = Join-Path $startMenu "SyntaxDesk\SyntaxDesk.lnk"
    Check (Test-Path $lnk) "${context}: no SyntaxDesk Start menu shortcut"
    Check ((Shortcut-Target $lnk) -eq (Join-Path $newDir "jsonfmt-gui.exe")) "${context}: the Start menu shortcut points to '$(Shortcut-Target $lnk)'"
    Check ((Count-PathEntries $newDir) -eq 1) "${context}: expected exactly one SyntaxDesk PATH entry"
}
function Resolved-Jsonfmt {
    $out = Join-Path $env:TEMP "jsonfmt-resolved.txt"
    [void](Invoke-InNewShell -FreshPath "(Get-Command jsonfmt -ErrorAction SilentlyContinue).Source | Set-Content -LiteralPath '$out'")
    (Get-Content -LiteralPath $out -ErrorAction SilentlyContinue | Select-Object -First 1)
}

"== inputs"
$hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $Legacy).Hash.ToLowerInvariant()
Check ($hash -eq $LegacySha256) "-Legacy is not the published v0.2.1 setup (SHA-256 $hash)"
Check (-not (Test-Path $legacyKey) -and -not (Test-Path $newKey)) "the runner already has JSON Formatter or SyntaxDesk installed"

"== fresh install"
$desktopLnk = Join-Path ([Environment]::GetFolderPath("Desktop")) "SyntaxDesk.lnk"
Run-Setup $Installer
Check-NewInstall "fresh install"
Check (Test-Path $desktopLnk) "a silent install without /NS created no desktop shortcut"
Check ((Shortcut-Target $desktopLnk) -eq (Join-Path $newDir "jsonfmt-gui.exe")) "the desktop shortcut points to '$(Shortcut-Target $desktopLnk)'"
Check ((Resolved-Jsonfmt) -eq (Join-Path $newDir "jsonfmt.exe")) "a new terminal does not run the installed jsonfmt"
try { Get-StartApps -Name SyntaxDesk | Format-Table -AutoSize | Out-String | Write-Output } catch { "Get-StartApps unavailable: $_" } # AppUserModelID as Windows sees it (evidence only)
Check (-not (Test-Path (Split-Path $settings))) "the runner already has SyntaxDesk preferences"
$gui = Start-Process -FilePath (Join-Path $newDir "jsonfmt-gui.exe") -PassThru
for ($i = 0; $i -lt 60 -and $gui.MainWindowHandle -eq 0 -and -not $gui.HasExited; $i++) { Start-Sleep -Milliseconds 500; $gui.Refresh() }
Check (-not $gui.HasExited) "the installed GUI exited at start-up with code $($gui.ExitCode)"
"window: '$($gui.MainWindowTitle)'"
[void]$gui.CloseMainWindow()
if (-not $gui.WaitForExit(10000)) { Stop-Process -Id $gui.Id -Force }
Check (-not (Test-Path $settings)) "starting and closing the app with default settings wrote a preferences file"
Check ((Run-Uninstaller $newDir) -eq 0) "uninstall after the fresh install failed"
Check (-not (Test-Path $desktopLnk)) "the uninstaller left the desktop shortcut"
Check (-not (Test-Path (Join-Path $startMenu "SyntaxDesk\SyntaxDesk.lnk"))) "the uninstaller left the Start menu shortcut"
Check (-not (Test-Path $newKey)) "the uninstaller left the Installed apps entry"

"== /NS: no shortcuts"
Run-Setup $Installer @("/S", "/NS")
Check (-not (Test-Path $desktopLnk)) "/NS still created a desktop shortcut"
Reset-Machine

"== upgrade from JSON Formatter v0.2.1"
# An unrelated per-user installation with a similar layout must not be touched.
$otherDir = Join-Path $env:LOCALAPPDATA "Unrelated Test App"
$otherKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Unrelated Test App"
New-Item -ItemType Directory -Force $otherDir | Out-Null
Set-Content -LiteralPath (Join-Path $otherDir "uninstall.exe") -Value "not a program"
New-Item -Force $otherKey | Out-Null
Set-ItemProperty $otherKey -Name DisplayName -Value "Unrelated Test App"
Set-ItemProperty $otherKey -Name UninstallString -Value "`"$otherDir\uninstall.exe`""
Install-Legacy
Check ((Count-PathEntries $legacyDir) -eq 1) "v0.2.1 did not add its PATH entry"
Set-Content -LiteralPath (Join-Path $legacyDir "my-notes.txt") -Value "user file" # not ours: must survive
New-Item -ItemType Directory -Force (Split-Path $settings) | Out-Null
Set-Content -LiteralPath $settings -Value "version = 1`ntheme = `"dark`""
$settingsBefore = Get-FileHash -LiteralPath $settings
Run-Setup $Installer
Check-NewInstall "after the upgrade"
Check (-not (Test-Path $legacyKey)) "the JSON Formatter Installed apps entry was not removed"
Check (-not (Test-Path $legacyLocationKey)) "the JSON Formatter install-location key was not removed"
foreach ($exe in "jsonfmt.exe", "jsonfmt-gui.exe", "uninstall.exe", "LICENSE", "THIRD-PARTY-NOTICES.html") {
    Check (-not (Test-Path (Join-Path $legacyDir $exe))) "JSON Formatter file $exe was left behind"
}
Check (Test-Path (Join-Path $legacyDir "my-notes.txt")) "a file the installer does not own was deleted"
Check ((Count-PathEntries $legacyDir) -eq 0) "the JSON Formatter PATH entry was not removed"
Check ((Count-PathEntries $newDir) -eq 1) "expected exactly one SyntaxDesk PATH entry"
$resolved = Resolved-Jsonfmt
Check ($resolved -eq (Join-Path $newDir "jsonfmt.exe")) "a new terminal runs jsonfmt from '$resolved'"
Check (Test-Path (Join-Path $startMenu "SyntaxDesk\SyntaxDesk.lnk")) "no SyntaxDesk Start menu shortcut"
Check (-not (Test-Path (Join-Path $startMenu "JSON Formatter\JSON Formatter.lnk"))) "the JSON Formatter Start menu shortcut was left behind"
Check ((Get-FileHash -LiteralPath $settings).Hash -eq $settingsBefore.Hash) "the settings file changed"
Check ((Test-Path $otherKey) -and (Test-Path (Join-Path $otherDir "uninstall.exe"))) "an unrelated installation was changed"
Remove-Item -LiteralPath $otherKey; Remove-Item -LiteralPath (Join-Path $otherDir "uninstall.exe"); Remove-Item -LiteralPath $otherDir
Remove-Item -LiteralPath (Join-Path $legacyDir "my-notes.txt"); Remove-Item -LiteralPath $legacyDir

"== reinstall over SyntaxDesk"
Run-Setup $Installer
Check ((Count-PathEntries $newDir) -eq 1) "PATH entry duplicated after reinstall"

"== uninstall SyntaxDesk keeps the settings"
Check ((Run-Uninstaller $newDir) -eq 0) "the SyntaxDesk uninstaller failed"
Check (-not (Test-Path (Join-Path $newDir "jsonfmt.exe"))) "jsonfmt.exe still present after uninstall"
Check ((Count-PathEntries $newDir) -eq 0) "the SyntaxDesk PATH entry was not removed"
Check ((Get-FileHash -LiteralPath $settings).Hash -eq $settingsBefore.Hash) "uninstall changed or removed the settings"

"== old installation in another folder is left alone"
$custom = Join-Path $env:TEMP "JSON Formatter custom"
Install-Legacy $custom
Run-Setup $Installer
Check (Test-Path (Join-Path $custom "jsonfmt-gui.exe")) "an installation in an unexpected folder was removed"
Check (Test-Path $legacyKey) "the Installed apps entry of an unexpected installation was removed"
Check (Test-Path (Join-Path $newDir "jsonfmt-gui.exe")) "SyntaxDesk was not installed"
[void](Run-Uninstaller $newDir); [void](Run-Uninstaller $custom)

"== old installation with unexpected details is left alone"
Install-Legacy
Set-ItemProperty $legacyKey -Name Publisher -Value "Someone Else"
Run-Setup $Installer
Check (Test-Path (Join-Path $legacyDir "jsonfmt-gui.exe")) "an installation with an unexpected publisher was removed"
Check (Test-Path (Join-Path $newDir "jsonfmt-gui.exe")) "SyntaxDesk was not installed"
Set-ItemProperty $legacyKey -Name Publisher -Value "Zuhaib Sohail"
Reset-Machine

"== old installation without its uninstaller is left alone"
Install-Legacy
Rename-Item -LiteralPath (Join-Path $legacyDir "uninstall.exe") -NewName "uninstall.exe.hidden"
Run-Setup $Installer
Check (Test-Path (Join-Path $legacyDir "jsonfmt-gui.exe")) "an installation without its uninstaller was removed"
Check (Test-Path $legacyKey) "the Installed apps entry of an installation without its uninstaller was removed"
Check-NewInstall "next to an installation without its uninstaller"
Rename-Item -LiteralPath (Join-Path $legacyDir "uninstall.exe.hidden") -NewName "uninstall.exe"
Reset-Machine

"== incomplete new install: the old installation is kept, a later run finishes"
Install-Legacy
# A file SyntaxDesk must replace is open: a silent NSIS install skips it, still exits 0 and only
# sets its error flag (packaging/nsis/README.md). The upgrade must then keep the old installation.
New-Item -ItemType Directory -Force $newDir | Out-Null
Set-Content -LiteralPath (Join-Path $newDir "jsonfmt.exe") -Value "placeholder"
$lock = [System.IO.File]::Open((Join-Path $newDir "jsonfmt.exe"), "Open", "Read", "None")
try { Run-Setup $Installer } finally { $lock.Dispose() }
Check (Test-Path $legacyKey) "the old installation's entry was removed after an incomplete install"
foreach ($exe in "jsonfmt.exe", "jsonfmt-gui.exe", "uninstall.exe") {
    Check (Test-Path (Join-Path $legacyDir $exe)) "old file $exe was removed after an incomplete install"
}
Check ((Count-PathEntries $legacyDir) -eq 1) "the old PATH entry was removed after an incomplete install"
Check (Test-Path (Join-Path $newDir "jsonfmt-gui.exe")) "the new GUI is missing after an incomplete install"
Run-Setup $Installer # the file is no longer open: this run completes and migrates
Check-NewInstall "after finishing an incomplete upgrade"
Check (-not (Test-Path $legacyKey)) "a complete second run did not remove the old installation"
Check ((Count-PathEntries $legacyDir) -eq 0) "a complete second run left the old PATH entry"
Check ((Resolved-Jsonfmt) -eq (Join-Path $newDir "jsonfmt.exe")) "after finishing the upgrade a new terminal runs '$(Resolved-Jsonfmt)'"
Remove-Item -LiteralPath $legacyDir -ErrorAction SilentlyContinue
Reset-Machine

"== old uninstaller fails: SyntaxDesk stays installed"
Install-Legacy
$lock = [System.IO.File]::Open((Join-Path $legacyDir "jsonfmt.exe"), "Open", "Read", "None")
try { Run-Setup $Installer } finally { $lock.Dispose() }
Check (Test-Path (Join-Path $newDir "jsonfmt-gui.exe")) "SyntaxDesk was removed after the old uninstaller failed"
Check (Test-Path $newKey) "SyntaxDesk's Installed apps entry is missing after the old uninstaller failed"
Check ((Count-PathEntries $newDir) -eq 1) "SyntaxDesk's PATH entry is missing after the old uninstaller failed"
Check (Test-Path (Join-Path $legacyDir "jsonfmt.exe")) "the locked file disappeared; the failure was not simulated"
# Clean up what the half-finished old uninstall left (test machine only).
Remove-Item -LiteralPath (Join-Path $legacyDir "jsonfmt.exe")
if (Test-Path (Join-Path $legacyDir "uninstall.exe")) { [void](Run-Uninstaller $legacyDir) }
Remove-Item -LiteralPath $legacyDir -Recurse -ErrorAction SilentlyContinue
Reset-Machine
Remove-Item -LiteralPath $settings

"Installer migration test passed."
exit 0
