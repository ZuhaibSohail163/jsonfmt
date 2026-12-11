# Installs JSON Formatter for the current user on Windows: the desktop app plus the `jsonfmt`
# command line tool (the per-user installer), or only the command line tool (-CliOnly).
# Works in Windows PowerShell 5.1 and PowerShell 7. No administrator rights are needed.
#
# Recommended: download the script, read it, then run it:
#   Invoke-WebRequest https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.ps1 -OutFile install.ps1
#   notepad install.ps1
#   powershell -ExecutionPolicy Bypass -File .\install.ps1            # add -Help for the options
#
# One step (same checks, but you run the script without reading it first):
#   irm https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.ps1 | iex
#   & ([scriptblock]::Create((irm https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.ps1))) -CliOnly -Yes
#
# Before anything is installed it checks that SHA256SUMS is signed with the JSON Formatter
# release key (the public key is in this script) and that the downloaded package matches
# SHA256SUMS. If any check fails, nothing is installed or changed.
#
# What it changes:
#   app (default): runs the release's per-user installer (%LOCALAPPDATA%\JSON Formatter, Start
#                  menu entry, one user PATH entry); uninstall it in Settings -> Apps or with -Uninstall
#   -CliOnly:      %LOCALAPPDATA%\Programs\jsonfmt\jsonfmt.exe plus one user PATH entry
# It never adds a PATH entry twice, never changes other PATH entries, documents or security
# settings, and does not use administrator rights. SyntaxDesk keeps its few preferences in
# %APPDATA%\SyntaxDesk\settings.toml, which uninstalling leaves in place (docs/PRIVACY.md).
#
# Your PowerShell session is left as it was: everything below runs in its own scope, so
# `irm | iex` does not change your error or strict-mode settings or leave functions behind,
# and a failed installation reports an error without closing the window.
#
# Full documentation: docs/INSTALL.md in the repository.

param(
    [switch] $CliOnly,
    [switch] $Yes,
    [switch] $Uninstall,
    [string] $Version,
    [string] $InstallDir,
    [switch] $Help
)

& {
param([bool] $CliOnly, [bool] $Yes, [bool] $Uninstall, [string] $Version, [string] $InstallDir, [bool] $Help)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3

$Repository = 'ZuhaibSohail163/jsonfmt'
$Platform = 'win-x64'   # release asset names (BUILD.md "Release assets")

# The public half of the release signing key (ADR 0013). Written by
# scripts/release-signing-key.sh; tests check it equals
# packaging/release-signing/jsonfmt-release-signing.pub.pem.
# BEGIN JSONFMT RELEASE KEY
$ReleaseKey = @'
-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAExqWooyYgfEuYhexdQiYj6kJMpa6D
8te4SHxNz0ONIlx6dUdrP4M4gQVDcnljNYURrZjaAXS50EkMcMRK1//VBA==
-----END PUBLIC KEY-----
'@
# END JSONFMT RELEASE KEY

function Fail([string] $Message) { throw "jsonfmt install: $Message" }

# ---- signature check: ECDSA P-256 with SHA-256, DER signature (`openssl dgst -sha256 -sign`) ----
# One code path for Windows PowerShell 5.1 and PowerShell 7 (Windows CNG).

# SubjectPublicKeyInfo of a P-256 key: a fixed 26-byte prefix, then 0x04 || X(32) || Y(32).
function ConvertFrom-PublicKeyPem([string] $Pem) {
    $prefix = [byte[]](0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01,
        0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00)
    $lines = @($Pem -split "`r?`n" | ForEach-Object { $_.Trim() } | Where-Object { $_ })
    if ($lines.Count -lt 3 -or $lines[0] -ne '-----BEGIN PUBLIC KEY-----' -or $lines[-1] -ne '-----END PUBLIC KEY-----') { return $null }
    try { $der = [Convert]::FromBase64String(($lines[1..($lines.Count - 2)] -join '')) } catch { return $null }
    if ($der.Length -ne 91) { return $null }
    for ($i = 0; $i -lt $prefix.Length; $i++) { if ($der[$i] -ne $prefix[$i]) { return $null } }
    if ($der[26] -ne 0x04) { return $null }
    return , [byte[]]$der[27..90]
}

# DER SEQUENCE { INTEGER r, INTEGER s } -> r || s (32 bytes each), or $null if malformed.
function ConvertFrom-DerSignature([byte[]] $Der) {
    if ($null -eq $Der -or $Der.Length -lt 8 -or $Der.Length -gt 72) { return $null }
    if ($Der[0] -ne 0x30 -or $Der[1] -ne ($Der.Length - 2)) { return $null }
    $offset = 2
    $out = New-Object byte[] 64
    for ($n = 0; $n -lt 2; $n++) {
        if ($offset + 2 -gt $Der.Length -or $Der[$offset] -ne 0x02) { return $null }
        $len = [int]$Der[$offset + 1]
        $start = $offset + 2
        if ($len -lt 1 -or $start + $len -gt $Der.Length) { return $null }
        while ($len -gt 1 -and $Der[$start] -eq 0) { $start++; $len-- }
        if ($len -gt 32) { return $null }
        [Array]::Copy($Der, $start, $out, $n * 32 + (32 - $len), $len)
        $offset = $start + $len
    }
    if ($offset -ne $Der.Length) { return $null }
    return , $out
}

function Test-ReleaseSignature([byte[]] $Data, [byte[]] $Signature, [string] $PublicKeyPem) {
    $point = ConvertFrom-PublicKeyPem $PublicKeyPem
    $raw = ConvertFrom-DerSignature $Signature
    if ($null -eq $point -or $null -eq $raw) { return $false }
    # BCRYPT_ECCKEY_BLOB: magic ECS1 (P-256 public), key length 32, then X and Y.
    $blob = [byte[]](0x45, 0x43, 0x53, 0x31, 0x20, 0x00, 0x00, 0x00) + $point
    $key = [Security.Cryptography.CngKey]::Import($blob, [Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
    try {
        $ecdsa = New-Object Security.Cryptography.ECDsaCng($key)
        $sha = [Security.Cryptography.SHA256]::Create()
        try { return $ecdsa.VerifyHash($sha.ComputeHash($Data), $raw) } finally { $sha.Dispose(); $ecdsa.Dispose() }
    } finally { $key.Dispose() }
}

# The zip must hold only files under "<Top>/": no absolute paths, drive letters or "..".
function Test-ZipLayout([string] $Path, [string] $Top) {
    Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
    $zip = [IO.Compression.ZipFile]::OpenRead($Path)
    try {
        foreach ($entry in $zip.Entries) {
            $name = $entry.FullName -replace '\\', '/'
            if (-not ($name -eq "$Top/" -or $name.StartsWith("$Top/", [StringComparison]::Ordinal))) { return $false }
            if ($name -match '(^|/)\.\.(/|$)' -or $name.Contains(':')) { return $false }
        }
        return $zip.Entries.Count -gt 0
    } finally { $zip.Dispose() }
}

# ---- user PATH (registry, keeping REG_EXPAND_SZ entries such as %USERPROFILE%\bin intact) ----
function Get-NormalizedPath([string] $p) { [Environment]::ExpandEnvironmentVariables($p).Trim().TrimEnd('\').ToLowerInvariant() }

function Get-UserPathEntries {
    $k = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
    if ($null -eq $k) { return @() }
    try { $raw = [string]$k.GetValue('Path', '', [Microsoft.Win32.RegistryValueOptions]::DoNotExpandEnvironmentNames) } finally { $k.Close() }
    return @($raw -split ';' | Where-Object { $_ })
}

function Set-UserPathEntries([string[]] $Entries) {
    $k = [Microsoft.Win32.Registry]::CurrentUser.CreateSubKey('Environment')
    try { $k.SetValue('Path', ($Entries -join ';'), [Microsoft.Win32.RegistryValueKind]::ExpandString) } finally { $k.Close() }
    # Tell running programs (Explorer, new terminals) that the environment changed.
    if (-not ('JsonfmtInstall.Native' -as [type])) {
        Add-Type -Namespace JsonfmtInstall -Name Native -MemberDefinition @'
[DllImport("user32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
public static extern IntPtr SendMessageTimeout(IntPtr hWnd, uint Msg, UIntPtr wParam, string lParam, uint fuFlags, uint uTimeout, out UIntPtr lpdwResult);
'@
    }
    $result = [UIntPtr]::Zero
    [void][JsonfmtInstall.Native]::SendMessageTimeout([IntPtr]0xffff, 0x1A, [UIntPtr]::Zero, 'Environment', 2, 5000, [ref]$result)
}

# Pure helpers (tested without touching the registry). They return the new entry list, or
# $null when nothing has to change. Other entries keep their order and spelling.
function Get-PathWithEntry([string[]] $Entries, [string] $Dir) {
    $want = Get-NormalizedPath $Dir
    $Entries = @($Entries | Where-Object { $_ })
    $kept = @($Entries | Where-Object { (Get-NormalizedPath $_) -ne $want })
    if ($Entries.Count -gt 0 -and $kept.Count -eq $Entries.Count - 1) { return $null } # already there exactly once
    return , [string[]](@($kept) + $Dir)
}
function Get-PathWithoutEntry([string[]] $Entries, [string] $Dir) {
    $want = Get-NormalizedPath $Dir
    $Entries = @($Entries | Where-Object { $_ })
    $kept = @($Entries | Where-Object { (Get-NormalizedPath $_) -ne $want })
    if ($kept.Count -eq $Entries.Count) { return $null }
    return , [string[]]$kept
}

# Adds $Dir once; duplicate spellings of the same folder collapse into one entry.
function Add-UserPathEntry([string] $Dir) {
    $new = Get-PathWithEntry @(Get-UserPathEntries) $Dir
    if ($null -eq $new) { return $false }
    Set-UserPathEntries $new
    return $true
}
function Remove-UserPathEntry([string] $Dir) {
    $new = Get-PathWithoutEntry @(Get-UserPathEntries) $Dir
    if ($null -eq $new) { return $false }
    Set-UserPathEntries $new
    return $true
}

# The -CliOnly marker lists the files this script put into the folder ("file <name>").
function Get-MarkerFiles([string] $Marker) {
    @([IO.File]::ReadAllLines($Marker) | Where-Object { $_ -match '^file [A-Za-z0-9._-]+$' } | ForEach-Object { $_.Substring(5) })
}

if ($Help) {
    @'
Usage: install.ps1 [-CliOnly] [-Version X.Y.Z] [-InstallDir DIR] [-Yes] [-Uninstall]

Installs JSON Formatter for the current user (no administrator rights). Default: the desktop
app and the jsonfmt command, through the release's per-user installer. Every download is
checked against the signed SHA256SUMS first.

  -CliOnly     install only jsonfmt.exe (to -InstallDir, default %LOCALAPPDATA%\Programs\jsonfmt)
  -Version     install this release instead of the latest
  -Yes         unattended: no questions
  -Uninstall   remove what this script installed
Environment (same as the options): JSONFMT_CLI_ONLY=1, JSONFMT_VERSION, JSONFMT_INSTALL_DIR,
JSONFMT_INSTALL_YES=1, GITHUB_TOKEN (only for GitHub's rate limit).
'@ | Write-Host
    return
}

if (-not $CliOnly -and $env:JSONFMT_CLI_ONLY -eq '1') { $CliOnly = $true }
if (-not $Yes -and $env:JSONFMT_INSTALL_YES -eq '1') { $Yes = $true }
if (-not $Version) { $Version = $env:JSONFMT_VERSION }
if (-not $InstallDir) { $InstallDir = $env:JSONFMT_INSTALL_DIR }
if (-not $InstallDir) { $InstallDir = Join-Path $env:LOCALAPPDATA 'Programs\jsonfmt' }
if ($Version) { $Version = $Version.TrimStart('v') }
# Test hooks: a replacement trust anchor is accepted only together with a local release folder,
# never for downloads from GitHub.
if ($env:JSONFMT_INSTALL_PUBLIC_KEY_FILE -and -not $env:JSONFMT_INSTALL_SOURCE) {
    Fail 'JSONFMT_INSTALL_PUBLIC_KEY_FILE is only for tests with JSONFMT_INSTALL_SOURCE; remove it'
}
$mode = if ($CliOnly) { 'cli' } else { 'app' }
# Folders of the per-user installer (fixed by it): SyntaxDesk from v0.3.0; releases up to v0.2.x
# used "JSON Formatter". The SyntaxDesk installer removes that one when it upgrades
# (packaging/nsis/README.md); both can exist only after a downgrade.
$appDirs = @((Join-Path $env:LOCALAPPDATA 'SyntaxDesk'), (Join-Path $env:LOCALAPPDATA 'JSON Formatter'))
$installedAppDirs = @($appDirs | Where-Object { Test-Path (Join-Path $_ 'uninstall.exe') })
$appDir = if ($installedAppDirs.Count) { $installedAppDirs[0] } else { $appDirs[0] }
$marker = Join-Path $InstallDir '.jsonfmt-install'

$interactive = (-not $Yes) -and [Environment]::UserInteractive -and -not [Console]::IsInputRedirected
function Confirm-Step([string] $Question, [bool] $Default) {
    if (-not $interactive) { return $Default }
    $hint = if ($Default) { '[Y/n]' } else { '[y/N]' }
    $a = Read-Host "$Question $hint"
    if ($a -match '^(y|yes)$') { return $true }
    if ($a -match '^(n|no)$') { return $false }
    return $Default
}

$principal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Warning 'This PowerShell runs as administrator. That is not needed: JSON Formatter installs for your own user account.'
}

$appInstalled = $installedAppDirs.Count -gt 0
$cliInstalled = Test-Path $marker

# ---- uninstall ---------------------------------------------------------------------------------
if ($Uninstall) {
    if (-not $appInstalled -and -not $cliInstalled) {
        Write-Host 'Nothing to uninstall: JSON Formatter is not installed for this user (by this script or the installer).'
        return
    }
    foreach ($dir in $installedAppDirs) { Write-Host "Removes the desktop app and its jsonfmt command: $dir" }
    if ($cliInstalled) { Write-Host "Removes the jsonfmt command from $InstallDir (and its PATH entry)" }
    Write-Host 'Your documents and other files are not touched.'
    if (-not (Confirm-Step 'Remove JSON Formatter?' $true)) { Fail 'cancelled; nothing was removed' }
    foreach ($dir in $installedAppDirs) {
        $p = Start-Process -FilePath (Join-Path $dir 'uninstall.exe') -ArgumentList '/S' -Wait -PassThru
        if ($p.ExitCode -ne 0) { Fail "the uninstaller in $dir failed with exit code $($p.ExitCode)" }
        # The NSIS uninstaller copies itself to %TEMP% and returns early; wait for the files to go.
        for ($i = 0; $i -lt 60 -and (Test-Path (Join-Path $dir 'jsonfmt.exe')); $i++) { Start-Sleep -Seconds 1 }
        if (Test-Path (Join-Path $dir 'jsonfmt.exe')) { Fail "the uninstaller did not remove $dir" }
    }
    if ($cliInstalled) {
        [void](Remove-UserPathEntry $InstallDir)
        # Only the files the marker lists, then the folder if nothing else is in it.
        foreach ($f in Get-MarkerFiles $marker) { Remove-Item -Force -LiteralPath (Join-Path $InstallDir $f) -ErrorAction SilentlyContinue }
        Remove-Item -Force -LiteralPath $marker
        if (@(Get-ChildItem -Force -LiteralPath $InstallDir).Count -eq 0) { Remove-Item -Force -LiteralPath $InstallDir }
        else { Write-Host "Kept ${InstallDir}: it contains files this script did not install." }
    }
    Write-Host 'JSON Formatter was removed.'
    return
}

# ---- release -----------------------------------------------------------------------------------
$arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
if ($arch -ne 'AMD64' -and $arch -ne 'ARM64') { Fail "unsupported processor $arch (needs 64-bit Windows)" }
if ($arch -eq 'ARM64') { Write-Host 'Windows on Arm: installing the x64 build, which runs under emulation.' }

if ($mode -eq 'cli' -and $appInstalled) { Fail "the desktop app (with jsonfmt) is installed in $appDir; use it, or run with -Uninstall first to switch to -CliOnly" }
if ($mode -eq 'app' -and $cliInstalled) { Fail "jsonfmt is installed with -CliOnly in $InstallDir; run with -CliOnly -Uninstall first to switch to the desktop app" }
if ($mode -eq 'cli' -and (Test-Path $InstallDir) -and -not $cliInstalled -and @(Get-ChildItem -Force $InstallDir).Count -gt 0) {
    Fail "$InstallDir already exists and was not created by this script; choose another -InstallDir"
}

$headers = @{ 'User-Agent' = 'jsonfmt-install' }      # release downloads
$apiHeaders = @{ 'User-Agent' = 'jsonfmt-install' }   # GitHub API only
# GITHUB_TOKEN (optional, for the API rate limit) is sent only to api.github.com, never to downloads.
if ($env:GITHUB_TOKEN) { $apiHeaders['Authorization'] = "Bearer $($env:GITHUB_TOKEN)" }
# Process-wide setting: TLS 1.2 for Windows PowerShell 5.1; restored in `finally`.
$savedProtocol = [Net.ServicePointManager]::SecurityProtocol
[Net.ServicePointManager]::SecurityProtocol = $savedProtocol -bor [Net.SecurityProtocolType]::Tls12
$ProgressPreference = 'SilentlyContinue' # much faster downloads in Windows PowerShell 5.1 (this scope only)

$work = Join-Path ([IO.Path]::GetTempPath()) ('jsonfmt-install-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
try {
    # JSONFMT_INSTALL_SOURCE (tests only): a local folder with one subfolder per release, named
    # v<version>, laid out like the release's downloads. The signature is still required.
    if ($env:JSONFMT_INSTALL_SOURCE) {
        if (-not $Version) { Fail 'JSONFMT_INSTALL_SOURCE needs -Version' }
        function Get-Asset([string] $Name) {
            $from = Join-Path $env:JSONFMT_INSTALL_SOURCE "v$Version\$Name"
            if (-not (Test-Path $from)) { Fail "$Name is missing from release $Version" }
            Copy-Item $from (Join-Path $work $Name)
        }
    }
    else {
        if (-not $Version) {
            # /releases/latest never returns drafts or pre-releases.
            try { $latest = Invoke-RestMethod -Headers $apiHeaders "https://api.github.com/repos/$Repository/releases/latest" }
            catch { Fail "could not reach GitHub to find the latest release: $($_.Exception.Message)" }
            $Version = ([string]$latest.tag_name).TrimStart('v')
        }
        function Get-Asset([string] $Name) {
            try { Invoke-WebRequest -UseBasicParsing -Headers $headers -OutFile (Join-Path $work $Name) "https://github.com/$Repository/releases/download/v$Version/$Name" }
            catch { Fail "could not download $Name of release ${Version}: $($_.Exception.Message)" }
        }
    }
    if ($Version -notmatch '^\d+\.\d+\.\d+(-rc\.\d+)?$') { Fail "'$Version' is not a version like 0.2.1" }
    $base = ($Version -split '-')[0]
    $cliName = "jsonfmt-cli-$base-$Platform"
    $package = if ($mode -eq 'cli') { "$cliName.zip" } else { "jsonfmt-$base-$Platform-setup.exe" }

    Write-Host "JSON Formatter $Version for Windows x64 ($Platform)"
    if ($mode -eq 'app') { Write-Host "  desktop app and jsonfmt: $appDir (per-user installer, Start menu entry, user PATH)" }
    else { Write-Host "  jsonfmt: $InstallDir (user PATH)" }
    if (-not (Confirm-Step 'Install?' $true)) { Fail 'cancelled; nothing was installed' }

    # ---- download and verify (nothing is changed before this succeeds) ----
    Get-Asset 'SHA256SUMS'
    Get-Asset 'SHA256SUMS.sig'
    Get-Asset $package
    if ($env:JSONFMT_INSTALL_PUBLIC_KEY_FILE) {
        Write-Warning "Trusting the key in $($env:JSONFMT_INSTALL_PUBLIC_KEY_FILE) instead of the release key (testing only)"
        $keyPem = [IO.File]::ReadAllText($env:JSONFMT_INSTALL_PUBLIC_KEY_FILE)
    }
    else {
        if ($ReleaseKey.Trim() -eq 'NOT CONFIGURED') { Fail 'this copy of install.ps1 has no release key; download it again from the repository' }
        $keyPem = $ReleaseKey
    }
    $sumsPath = Join-Path $work 'SHA256SUMS'
    $sums = [IO.File]::ReadAllBytes($sumsPath)
    $signature = [IO.File]::ReadAllBytes((Join-Path $work 'SHA256SUMS.sig'))
    if (-not (Test-ReleaseSignature $sums $signature $keyPem)) { Fail "SHA256SUMS of release $Version is not signed with the JSON Formatter release key; nothing was installed" }
    $expected = @(foreach ($line in [IO.File]::ReadAllLines($sumsPath)) {
            $parts = $line -split '\s+', 2
            if ($parts.Count -eq 2 -and $parts[1].TrimStart('*') -eq $package) { $parts[0].ToLowerInvariant() }
        })
    if ($expected.Count -ne 1 -or $expected[0] -notmatch '^[0-9a-f]{64}$') { Fail "$package is not listed exactly once in the signed SHA256SUMS" }
    $actual = (Get-FileHash -Algorithm SHA256 (Join-Path $work $package)).Hash.ToLowerInvariant()
    if ($actual -ne $expected[0]) { Fail "$package does not match the signed SHA256SUMS; nothing was installed" }
    Write-Host "Verified: release signature and SHA-256 of $package"

    function Test-Version([string] $Exe, [string] $Name) {
        $out = (& $Exe --version 2>$null | Out-String).Trim()
        if ($LASTEXITCODE -ne 0 -or $out -ne "$Name $base") { Fail "$Exe reports '$out', expected '$Name $base'" }
    }

    if ($mode -eq 'app') {
        # The release's per-user NSIS installer: it replaces an older version in place and keeps
        # exactly one user PATH entry (checked by the release workflow's installer test).
        $p = Start-Process -FilePath (Join-Path $work $package) -ArgumentList '/S' -Wait -PassThru
        if ($p.ExitCode -ne 0) { Fail "the installer failed with exit code $($p.ExitCode)" }
        # The folder depends on the release (see $appDirs): use the one that now has this version.
        $where = @($appDirs | Where-Object {
                $exe = Join-Path $_ 'jsonfmt.exe'
                (Test-Path $exe) -and ((& $exe --version 2>$null | Out-String).Trim() -eq "jsonfmt $base")
            } | Select-Object -First 1)
        if (-not $where) { Fail "the installer finished, but no jsonfmt $base was found in $($appDirs -join ' or ')" }
        $where = [string]$where[0]
        Test-Version (Join-Path $where 'jsonfmt.exe') 'jsonfmt'
    }
    else {
        $zipPath = Join-Path $work $package
        if (-not (Test-ZipLayout $zipPath $cliName)) { Fail "$package contains paths outside $cliName/; nothing was installed" }
        $unpacked = Join-Path $work 'unpacked'
        [IO.Compression.ZipFile]::ExtractToDirectory($zipPath, $unpacked)
        $src = Join-Path $unpacked $cliName
        if (-not (Test-Path (Join-Path $src 'jsonfmt.exe'))) { Fail "$package has an unexpected layout" }
        Test-Version (Join-Path $src 'jsonfmt.exe') 'jsonfmt'
        New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
        $files = @(Get-ChildItem -File $src | ForEach-Object { $_.Name })
        foreach ($f in $files) {
            # Copy next to the destination, then swap: a failure (for example jsonfmt.exe in use)
            # leaves the previous file working.
            $dest = Join-Path $InstallDir $f
            $next = "$dest.jsonfmt-new"
            Copy-Item -Force (Join-Path $src $f) $next
            try {
                if (Test-Path -LiteralPath $dest) { [IO.File]::Replace($next, $dest, [NullString]::Value) }
                else { [IO.File]::Move($next, $dest) }
            } catch {
                Remove-Item -Force -LiteralPath $next -ErrorAction SilentlyContinue
                Fail "could not replace $dest ($($_.Exception.Message)); close programs using it and run the script again"
            }
        }
        $lines = @("jsonfmt $base installed by install.ps1; removed by install.ps1 -CliOnly -Uninstall") + @($files | ForEach-Object { "file $_" })
        [IO.File]::WriteAllLines($marker, [string[]]$lines)
        if (Add-UserPathEntry $InstallDir) { Write-Host "Added $InstallDir to your user PATH; open a new terminal to use jsonfmt." }
        Test-Version (Join-Path $InstallDir 'jsonfmt.exe') 'jsonfmt'
        $where = $InstallDir
    }

    Write-Host "Installed JSON Formatter $base in $where"
    Write-Host 'Open a new terminal, then: jsonfmt --version'
    Write-Host 'Upgrade: run this script again. Remove: install.ps1 -Uninstall (or Settings -> Apps for the desktop app).'
}
finally {
    [Net.ServicePointManager]::SecurityProtocol = $savedProtocol
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
} -CliOnly ([bool]$CliOnly) -Yes ([bool]$Yes) -Uninstall ([bool]$Uninstall) -Version $Version -InstallDir $InstallDir -Help ([bool]$Help)
