# Installed-branding evidence for the Windows installer (ADR 0016, packaging/nsis/README.md).
# It INSTALLS AND UNINSTALLS SyntaxDesk for the current user, opens Explorer, Settings and
# Control Panel and sends key presses (Windows key, Alt+Tab, Enter) to the whole desktop, so it
# refuses to run outside a disposable GitHub Actions runner unless -DisposableMachine is given
# (use that only on a throwaway VM, never on a machine someone works on).
#
#   powershell -File scripts/capture-installed-branding-windows.ps1 -Installer <setup.exe> -OutDir <folder>
#
# Writes screenshots (full desktop), the icons Windows extracts for the installed files and
# shortcuts, and README.txt: one line per section with its result. The screenshots are evidence
# for a person to look at: "verified visually" needs someone to review them. A hosted runner is
# Windows Server, whose Start menu, taskbar and Settings differ from Windows 11, and pinning to
# the taskbar cannot be automated (Windows offers no supported API for it): see
# docs/MANUAL_QA.md for those checks.
#
# Every section runs on its own, with bounded waits, so one unavailable feature does not stop
# the others. A section ends as
#   captured     the screenshot was taken and its precondition held (e.g. the window appeared)
#   unsupported  this Windows edition lacks the feature (e.g. no Settings app on Server); this
#                is reported, not counted as a SyntaxDesk defect
#   failed       anything else
# The script exits 1 when an ESSENTIAL section did not end as captured (installer, desktop
# shortcut, running app with its title bar, File Explorer showing the executable; the Start
# menu counts as essential where the runner has one), after README.txt is written.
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
$desktop = [Environment]::GetFolderPath("Desktop")
$startMenuLnk = Join-Path ([Environment]::GetFolderPath("Programs")) "SyntaxDesk\SyntaxDesk.lnk"
$desktopLnk = Join-Path $desktop "SyntaxDesk.lnk"
$notes = New-Object System.Collections.Generic.List[string]
$results = New-Object System.Collections.Generic.List[object]
$notes.Add("Windows edition: $(if ((Get-CimInstance Win32_OperatingSystem).ProductType -ne 1) { 'Server (no Windows 11 desktop shell features)' } else { 'client' })")

function Shot($name) {
    $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $bmp = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    try { $g.CopyFromScreen($b.Left, $b.Top, 0, 0, $bmp.Size); $bmp.Save((Join-Path $OutDir "$name.png")) }
    finally { $g.Dispose(); $bmp.Dispose() }
}
function Save-Icon($path, $name) {
    try {
        $icon = [System.Drawing.Icon]::ExtractAssociatedIcon($path)
        $bmp = $icon.ToBitmap(); $bmp.Save((Join-Path $OutDir "icon-$name.png")); $bmp.Dispose(); $icon.Dispose()
        $notes.Add("icon-${name}.png: icon Windows associates with $path")
    } catch { $notes.Add("icon-${name}: not extracted ($($_.Exception.Message))") }
}
# Waits (bounded) until $process shows a window; returns whether it did.
function Wait-Window($process, $seconds = 20) {
    for ($i = 0; $i -lt $seconds * 4 -and $process.MainWindowHandle -eq 0 -and -not $process.HasExited; $i++) {
        Start-Sleep -Milliseconds 250; $process.Refresh()
    }
    $shown = $process.MainWindowHandle -ne 0
    if ($shown) { Start-Sleep -Seconds 2 } # let it paint
    $shown
}
function Stop-Own($process) { if ($process -and -not $process.HasExited) { Stop-Process -Id $process.Id -Force } }
function Press($keys) { foreach ($k in $keys) { [Keys]::Down($k) }; Start-Sleep -Milliseconds 100; [array]::Reverse($keys); foreach ($k in $keys) { [Keys]::Up($k) } }
function New-ShellWindows { @((New-Object -ComObject Shell.Application).Windows()) }
function Close-NewShellWindows($before) {
    New-ShellWindows | Where-Object { $before -notcontains $_.HWND } | ForEach-Object { try { $_.Quit() } catch { } }
}
function Unsupported($why) { throw (New-Object System.NotSupportedException $why) }

# Runs one section. $body returns a detail string; it throws to fail, or calls Unsupported.
function Invoke-Section($name, [bool]$essential, [scriptblock]$body) {
    "== $name"
    $status = "captured"; $detail = ""
    try { $detail = [string](& $body) }
    catch [System.NotSupportedException] { $status = "unsupported"; $detail = $_.Exception.Message }
    catch { $status = "failed"; $detail = $_.Exception.Message }
    $results.Add([pscustomobject]@{ Section = $name; Status = $status; Essential = $essential; Detail = $detail })
    "   $status$(if ($detail) { ": $detail" })"
}

function Write-Summary {
    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("SyntaxDesk installed-branding evidence ($(Get-Date -Format s))")
    $lines.Add("Windows: $((Get-CimInstance Win32_OperatingSystem).Caption) $([Environment]::OSVersion.Version)")
    $lines.Add("")
    $lines.Add("Sections (captured / unsupported on this Windows edition / failed; * = essential):")
    foreach ($r in $results) {
        $lines.Add(("  {0,-11} {1}{2}{3}" -f $r.Status, $r.Section, $(if ($r.Essential) { " *" } else { "" }), $(if ($r.Detail) { " - $($r.Detail)" } else { "" })))
    }
    $lines.Add("")
    $lines.Add("Notes:")
    foreach ($n in $notes) { $lines.Add("  $n") }
    $lines.Add("")
    $lines.Add("Not covered here (see docs/MANUAL_QA.md): taskbar pinning and grouping, Windows 11 Settings > Installed apps on a desktop edition, high-DPI rendering. Screenshots are unverified until a person reviews them.")
    $lines | Set-Content -LiteralPath (Join-Path $OutDir "README.txt")
    $lines
    if ($env:GITHUB_STEP_SUMMARY) {
        $md = @("### Installed-branding evidence", "", "| Section | Essential | Result | Detail |", "|---|---|---|---|")
        foreach ($r in $results) { $md += "| $($r.Section) | $(if ($r.Essential) { 'yes' } else { '' }) | $($r.Status) | $($r.Detail -replace '\|', '/') |" }
        $md | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY
    }
}

$gui = $null
try {
    # What was already on the desktop before this script, so leftovers from earlier steps (e.g.
    # the migration test) are told apart from what this installation created.
    foreach ($lnk in Get-ChildItem -LiteralPath $desktop, ([Environment]::GetFolderPath("CommonDesktopDirectory")) -Filter *.lnk -ErrorAction SilentlyContinue) {
        $target = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk.FullName).TargetPath
        $notes.Add("on the desktop before installing: $($lnk.Name) -> '$target' (target exists: $(Test-Path -LiteralPath $target))")
    }

    Invoke-Section "installer: welcome page (sidebar image)" $true {
        Save-Icon $Installer "setup"
        $script:setup = Start-Process -FilePath $Installer -PassThru # interactive; nothing is installed until Install is clicked
        if (-not (Wait-Window $script:setup)) { throw "the installer window did not appear within 20 s" }
        Shot "01-installer-welcome-page"
        "window: '$($script:setup.MainWindowTitle)'"
    }
    Invoke-Section "installer: next page (header image)" $false {
        if (-not $script:setup -or $script:setup.HasExited) { throw "the installer is not running" }
        if (-not (New-Object -ComObject WScript.Shell).AppActivate($script:setup.Id)) { throw "could not bring the installer to the front" }
        Start-Sleep -Milliseconds 500; Press @(0x0D); Start-Sleep -Seconds 2 # Enter = Next (the install-location page)
        Shot "01b-installer-next-page"
    }
    Stop-Own $script:setup

    "== silent install"
    $p = Start-Process -FilePath $Installer -ArgumentList "/S" -Wait -PassThru
    if ($p.ExitCode -ne 0) { throw "silent install exited with $($p.ExitCode)" } # nothing below is meaningful then
    Save-Icon (Join-Path $newDir "jsonfmt-gui.exe") "jsonfmt-gui"
    Save-Icon (Join-Path $newDir "uninstall.exe") "uninstall"
    Save-Icon $startMenuLnk "start-menu-shortcut"
    Save-Icon $desktopLnk "desktop-shortcut"

    Invoke-Section "desktop shortcut" $true {
        if (-not (Test-Path -LiteralPath $desktopLnk)) { throw "no SyntaxDesk.lnk on the desktop" }
        (New-Object -ComObject Shell.Application).MinimizeAll(); Start-Sleep -Seconds 2
        Shot "02-desktop-shortcut"
    }
    Invoke-Section "running app: title bar and taskbar (started from the Start menu shortcut)" $true {
        $before = @(Get-Process jsonfmt-gui -ErrorAction SilentlyContinue | ForEach-Object Id)
        Start-Process -FilePath $startMenuLnk
        for ($i = 0; $i -lt 40 -and -not $script:gui; $i++) {
            Start-Sleep -Milliseconds 250
            $script:gui = Get-Process jsonfmt-gui -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Id } | Select-Object -First 1
        }
        if (-not $script:gui) { throw "the Start menu shortcut started no jsonfmt-gui process within 10 s" }
        if (-not (Wait-Window $script:gui)) { throw "jsonfmt-gui showed no window within 20 s" }
        Shot "03-running-title-bar-and-taskbar"
        "window title: '$($script:gui.MainWindowTitle)'"
    }
    Invoke-Section "Alt+Tab" $false {
        if (-not $script:gui) { throw "the app is not running" }
        [Keys]::Down(0x12); Start-Sleep -Milliseconds 150; [Keys]::Down(0x09); [Keys]::Up(0x09); Start-Sleep -Seconds 1
        try { Shot "04-alt-tab" } finally { [Keys]::Up(0x12); Start-Sleep -Milliseconds 500 }
    }
    Invoke-Section "Start menu" $true {
        if (-not (Get-Process StartMenuExperienceHost -ErrorAction SilentlyContinue)) { Unsupported "this Windows edition has no Start menu host process" }
        Press @(0x5B); Start-Sleep -Seconds 2
        try { Shot "05-start-menu" } finally { Press @(0x1B); Start-Sleep -Milliseconds 500 }
    }
    Stop-Own $script:gui

    Invoke-Section "File Explorer: install folder with the executable's icon" $true {
        $before = @(New-ShellWindows | ForEach-Object { $_.HWND })
        Start-Process explorer.exe -ArgumentList "`"$newDir`""
        # Bounded wait until the new window shows the folder's files (not "Working on it...").
        $window = $null; $count = 0
        for ($i = 0; $i -lt 60; $i++) {
            Start-Sleep -Milliseconds 500
            $window = New-ShellWindows | Where-Object { $before -notcontains $_.HWND } | Select-Object -First 1
            if ($window) {
                try { if (-not $window.Busy -and $window.ReadyState -eq 4) { $count = $window.Document.Folder.Items().Count } } catch { $count = 0 }
                if ($count -gt 0) { break }
            }
        }
        if ($count -eq 0) { Close-NewShellWindows $before; throw "Explorer did not list the install folder within 30 s" }
        try { $window.Document.CurrentViewMode = 1; $window.Document.IconSize = 96 } catch { } # large icons, where supported
        try { $window.Document.SelectItem($window.Document.Folder.ParseName("jsonfmt-gui.exe"), 1 + 4 + 8) } catch { }
        Start-Sleep -Seconds 2
        try { Shot "06-explorer-install-folder" } finally { Close-NewShellWindows $before }
        "$count items listed"
    }
    Invoke-Section "Settings > Installed apps" $false {
        if (-not (Test-Path "Registry::HKEY_CLASSES_ROOT\ms-settings")) { Unsupported "no handler for ms-settings: on this Windows edition" }
        try { Start-Process "ms-settings:appsfeatures" } catch { Unsupported "ms-settings:appsfeatures cannot be opened here ($($_.Exception.Message))" }
        $shown = $false
        for ($i = 0; $i -lt 20 -and -not $shown; $i++) {
            Start-Sleep -Milliseconds 500
            $shown = [bool](Get-Process SystemSettings -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 })
        }
        if (-not $shown) { Unsupported "the Settings app did not open a window within 10 s" }
        Start-Sleep -Seconds 4
        try { Shot "07-settings-installed-apps" } finally { Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force }
    }
    Invoke-Section "Control Panel > Programs and Features" $false {
        $before = @(New-ShellWindows | ForEach-Object { $_.HWND })
        Start-Process control.exe -ArgumentList "appwiz.cpl"
        Start-Sleep -Seconds 6
        try { Shot "08-programs-and-features" } finally { Close-NewShellWindows $before }
    }
    Invoke-Section "uninstaller: first page" $false {
        $un = Start-Process -FilePath (Join-Path $newDir "uninstall.exe") -ArgumentList "_?=$newDir" -PassThru # interactive, in place; first page only
        try {
            if (-not (Wait-Window $un)) { throw "the uninstaller window did not appear within 20 s" }
            Shot "09-uninstaller-first-page"
        } finally { Stop-Own $un }
    }

    "== silent uninstall"
    $p = Start-Process -FilePath (Join-Path $newDir "uninstall.exe") -ArgumentList "/S", "_?=$newDir" -Wait -PassThru
    $notes.Add("silent uninstall exit code: $($p.ExitCode)")
} catch {
    $results.Add([pscustomobject]@{ Section = "script"; Status = "failed"; Essential = $true; Detail = $_.Exception.Message })
} finally {
    Stop-Own $script:gui
    Write-Summary
}
$missing = @($results | Where-Object { $_.Essential -and $_.Status -eq "failed" })
if ($missing.Count -gt 0) {
    [Console]::Error.WriteLine("Essential branding evidence missing: $(($missing | ForEach-Object Section) -join '; ')")
    exit 1
}
