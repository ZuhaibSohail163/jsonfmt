# Installed-branding evidence for the Windows installer (ADR 0016, packaging/nsis/README.md).
# It INSTALLS AND UNINSTALLS SyntaxDesk for the current user, opens Explorer, Settings and
# Control Panel and sends key presses (Windows key, Alt+Tab) to the whole desktop, so it refuses
# to run outside a disposable GitHub Actions runner unless -DisposableMachine is given (use that
# only on a throwaway VM, never on a machine someone works on).
#
#   powershell -File scripts/capture-installed-branding-windows.ps1 -Installer <setup.exe> -OutDir <folder>
#
# Writes screenshots (full desktop) and the icons Windows extracts for the installed files and
# shortcuts. They are evidence for a person to look at, not an automated pass/fail check:
# "verified visually" needs someone to review them. A hosted runner is Windows Server, whose
# Start menu, taskbar and Settings differ from Windows 11, and pinning to the taskbar cannot be
# automated (Windows offers no supported API for it): see docs/MANUAL_QA.md for those checks.
# Needs Windows PowerShell 5.1 (System.Drawing).
param(
    [Parameter(Mandatory = $true)][string]$Installer,
    [Parameter(Mandatory = $true)][string]$OutDir,
    [switch]$DisposableMachine
)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true" -and -not $DisposableMachine) {
    throw "This script installs software and sends key presses to the desktop. Run it on a disposable runner or VM only (-DisposableMachine)."
}
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Keys {
  [DllImport("user32.dll")] static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
  public static void Down(byte vk) { keybd_event(vk, 0, 0, UIntPtr.Zero); }
  public static void Up(byte vk) { keybd_event(vk, 0, 2, UIntPtr.Zero); }
}
'@
$Installer = (Resolve-Path $Installer).Path
New-Item -ItemType Directory -Force $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$newDir = Join-Path $env:LOCALAPPDATA "SyntaxDesk"
$startMenuLnk = Join-Path ([Environment]::GetFolderPath("Programs")) "SyntaxDesk\SyntaxDesk.lnk"
$desktopLnk = Join-Path ([Environment]::GetFolderPath("Desktop")) "SyntaxDesk.lnk"
$notes = New-Object System.Collections.Generic.List[string]

function Shot($name) {
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    try { $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size); $bmp.Save((Join-Path $OutDir "$name.png")); $notes.Add("$name.png: captured") }
    catch { $notes.Add("${name}: no screenshot ($($_.Exception.Message))") }
    finally { $g.Dispose(); $bmp.Dispose() }
}
function Save-Icon($path, $name) {
    try {
        $icon = [System.Drawing.Icon]::ExtractAssociatedIcon($path)
        $bmp = $icon.ToBitmap(); $bmp.Save((Join-Path $OutDir "icon-$name.png")); $bmp.Dispose(); $icon.Dispose()
        $notes.Add("icon-${name}.png: icon Windows associates with $path")
    } catch { $notes.Add("icon-${name}: not extracted ($($_.Exception.Message))") }
}
function Wait-Window($process, $seconds = 20) {
    for ($i = 0; $i -lt $seconds * 4 -and $process.MainWindowHandle -eq 0 -and -not $process.HasExited; $i++) {
        Start-Sleep -Milliseconds 250; $process.Refresh()
    }
    Start-Sleep -Seconds 2 # let it paint
}
function Stop-Own($process) { if ($process -and -not $process.HasExited) { Stop-Process -Id $process.Id -Force } }
function Press($keys) { foreach ($k in $keys) { [Keys]::Down($k) }; Start-Sleep -Milliseconds 100; [array]::Reverse($keys); foreach ($k in $keys) { [Keys]::Up($k) } }

"== installer"
Save-Icon $Installer "setup"
$setup = Start-Process -FilePath $Installer -PassThru # interactive: shows the first page
Wait-Window $setup
Shot "01-installer-first-page"
Stop-Own $setup # nothing is installed until the user clicks Install

"== silent install"
$p = Start-Process -FilePath $Installer -ArgumentList "/S" -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "silent install exited with $($p.ExitCode)" }
Save-Icon (Join-Path $newDir "jsonfmt-gui.exe") "jsonfmt-gui"
Save-Icon (Join-Path $newDir "uninstall.exe") "uninstall"
Save-Icon $startMenuLnk "start-menu-shortcut"
Save-Icon $desktopLnk "desktop-shortcut"

"== desktop with the shortcut"
(New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep -Seconds 2
Shot "02-desktop-shortcut"

"== launched from the Start menu shortcut: title bar and taskbar"
$before = @(Get-Process jsonfmt-gui -ErrorAction SilentlyContinue | ForEach-Object Id)
Start-Process -FilePath $startMenuLnk
Start-Sleep -Seconds 1
$gui = Get-Process jsonfmt-gui -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Id } | Select-Object -First 1
if ($gui) { Wait-Window $gui; $notes.Add("window title: '$($gui.MainWindowTitle)'") } else { $notes.Add("the Start menu shortcut started no jsonfmt-gui process") }
Shot "03-running-title-bar-and-taskbar"

"== Alt+Tab"
[Keys]::Down(0x12); Start-Sleep -Milliseconds 150; [Keys]::Down(0x09); [Keys]::Up(0x09); Start-Sleep -Seconds 1
Shot "04-alt-tab"
[Keys]::Up(0x12); Start-Sleep -Milliseconds 500

"== Start menu"
Press @(0x5B); Start-Sleep -Seconds 2
Shot "05-start-menu"
Press @(0x1B); Start-Sleep -Milliseconds 500
Stop-Own $gui

"== File Explorer"
$explorerBefore = @((New-Object -ComObject Shell.Application).Windows() | ForEach-Object { $_.HWND })
Start-Process explorer.exe -ArgumentList "`"$newDir`""
Start-Sleep -Seconds 4
Shot "06-explorer-install-folder"
(New-Object -ComObject Shell.Application).Windows() | Where-Object { $explorerBefore -notcontains $_.HWND } | ForEach-Object { $_.Quit() }

"== Installed apps and Programs and Features"
$settings = Start-Process "ms-settings:appsfeatures" -PassThru -ErrorAction SilentlyContinue
Start-Sleep -Seconds 6
Shot "07-settings-installed-apps"
Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
$cpl = Start-Process control.exe -ArgumentList "appwiz.cpl" -PassThru
Start-Sleep -Seconds 5
Shot "08-programs-and-features"
(New-Object -ComObject Shell.Application).Windows() | Where-Object { $explorerBefore -notcontains $_.HWND } | ForEach-Object { $_.Quit() }

"== uninstaller"
$un = Start-Process -FilePath (Join-Path $newDir "uninstall.exe") -PassThru # interactive: first page only
Wait-Window $un
Shot "09-uninstaller-first-page"
Stop-Own $un
Get-Process Un_A, Au_ -ErrorAction SilentlyContinue | Stop-Process -Force # the copy NSIS runs from %TEMP%
$p = Start-Process -FilePath (Join-Path $newDir "uninstall.exe") -ArgumentList "/S", "_?=$newDir" -Wait -PassThru
$notes.Add("silent uninstall exit code: $($p.ExitCode)")

$notes | Set-Content -LiteralPath (Join-Path $OutDir "README.txt")
$notes
