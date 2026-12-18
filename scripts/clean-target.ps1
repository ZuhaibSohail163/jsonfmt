# Local build-storage maintenance for this repository's target\ folder (docs/DEVELOPMENT.md,
# "Build storage and cleanup"). Windows variant of scripts/clean-target.sh, with the same options,
# categories, checks, output and exit codes; PowerShell 7 or Windows PowerShell 5.1. It only ever
# touches the local workstation: GitHub-hosted runners start empty for every job, and publishing a
# release never cleans this machine.
#
# Usage: pwsh scripts/clean-target.ps1 [options]
#   (no option)             report only: size per category, free space, warning (read-only)
#   -Summary                one line: total size of target\ and the warning, if any (read-only)
#   -Clean <list>           remove these categories (comma-separated): debug, incremental, gate,
#                           coverage, release, cross, oneoff, all (see clean-target.sh)
#   -Unknown <name>         also remove target\<name>, a folder of none of the categories, after
#                           checking that it is Cargo output (CACHEDIR.TAG or a .fingerprint folder)
#   -PostRelease <tag>      after a release has been published: verify it, then remove debug,
#                           gate, coverage, release, cross and oneoff
#   -Repo <owner/name>      GitHub repository for -PostRelease (default: from `origin`)
#   -DryRun                 run every check and show what would be removed; remove nothing
#   -Yes                    do not ask for confirmation (required without a console)
#   -WarnGiB <n>            warning threshold in GiB (default 30, or JSONFMT_TARGET_WARN_GIB)
#
# Safety (details in clean-target.sh): allowlisted folders directly inside <repo>\target only;
# links, junctions and other reparse points, at any depth, are refused, never followed. Before
# removing anything it takes its own lock (target\.clean-target.lock, held open exclusively for
# the run), refuses while a build tool runs (CLEAN_TARGET_PROCESS_NAMES overrides the list) or
# while a Cargo lock file inside a candidate is held, then renames each folder into
# target\.clean-target-trash and deletes it from there. Windows refuses that rename while any
# process has a file open inside the folder, so a build that is running cannot lose its folder.
# -PostRelease runs the release verification of clean-target.sh (in Git Bash), so both variants
# use one implementation of it. Exit status: 0 done, 1 a check or removal failed, 2 usage error or
# no confirmation, 3 a build or another cleanup appears to be running.
param(
    [string[]] $Clean = @(),
    [string[]] $Unknown = @(),
    [string] $PostRelease = '',
    [string] $Repo = '',
    [switch] $DryRun,
    [switch] $Yes,
    [switch] $Summary,
    [string] $WarnGiB = ''
)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3

$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$target = Join-Path $root 'target'
$lockFile = Join-Path $target '.clean-target.lock'
$trash = Join-Path $target '.clean-target-trash'
$allCategories = @('debug', 'incremental', 'gate', 'coverage', 'release', 'cross', 'oneoff')
$postReleaseCategories = @('debug', 'gate', 'coverage', 'release', 'cross', 'oneoff')
$processNames = if ($env:CLEAN_TARGET_PROCESS_NAMES) { $env:CLEAN_TARGET_PROCESS_NAMES -split '\s+' | Where-Object { $_ } } else { @('cargo', 'rustc', 'clippy-driver', 'rustdoc', 'cargo-llvm-cov', 'cargo-packager', 'makensis') }
$inv = [Globalization.CultureInfo]::InvariantCulture

function Write-Err([string] $Message) { [Console]::Error.WriteLine("clean-target: $Message") }
function Stop-Usage([string] $Message) { Write-Err $Message; exit 2 }

# ---- arguments ----------------------------------------------------------------------------
$Clean = @($Clean | ForEach-Object { $_ -split ',' } | ForEach-Object { $_.Trim() } | Where-Object { $_ })
$selected = New-Object 'System.Collections.Generic.List[string]'
foreach ($c in $Clean) {
    if ($c -eq 'all') { $allCategories | ForEach-Object { $selected.Add($_) } }
    elseif ($allCategories -contains $c) { $selected.Add($c) }
    else { Stop-Usage "unknown category '$c' (debug, incremental, gate, coverage, release, cross, oneoff, all)" }
}
foreach ($u in $Unknown) {
    if ($u -notmatch '^[A-Za-z0-9][A-Za-z0-9._-]*$' -or $u.Contains('..')) { Stop-Usage "-Unknown takes one folder name directly inside target\, not '$u'" }
}
if (-not $WarnGiB) { $WarnGiB = if ($env:JSONFMT_TARGET_WARN_GIB) { $env:JSONFMT_TARGET_WARN_GIB } else { '30' } }
$warn = 0.0
if (-not [double]::TryParse($WarnGiB, [Globalization.NumberStyles]::Float, $inv, [ref] $warn) -or $warn -le 0 -or $WarnGiB -notmatch '^[0-9]+([.][0-9]+)?$') {
    Stop-Usage "-WarnGiB must be a positive number, not '$WarnGiB'"
}
if ($PostRelease -and $Clean.Count -gt 0) { Stop-Usage '-PostRelease chooses its own categories; do not combine it with -Clean' }
if ($Summary -and ($Clean.Count -gt 0 -or $Unknown.Count -gt 0 -or $PostRelease)) { Stop-Usage '-Summary is read-only; do not combine it with cleaning options' }

# ---- file system helpers ------------------------------------------------------------------
if (-not ('CleanTarget.FileId' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
namespace CleanTarget {
public static class FileId {
    [StructLayout(LayoutKind.Sequential)]
    struct Info { public uint Attributes; public long Created, Accessed, Written; public uint Volume, SizeHigh, SizeLow, Links, IndexHigh, IndexLow; }
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern SafeFileHandle CreateFileW(string name, uint access, uint share, IntPtr sec, uint disposition, uint flags, IntPtr template);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetFileInformationByHandle(SafeFileHandle h, out Info info);
    // "volume:index" for files with more than one hard link, "" for single-link files, null on error.
    public static string LinkKey(string path) {
        using (var h = CreateFileW(path, 0x80 /* FILE_READ_ATTRIBUTES */, 7, IntPtr.Zero, 3, 0x00200000 /* OPEN_REPARSE_POINT */, IntPtr.Zero)) {
            if (h.IsInvalid) return null;
            Info i;
            if (!GetFileInformationByHandle(h, out i)) return null;
            return i.Links > 1 ? i.Volume + ":" + i.IndexHigh + ":" + i.IndexLow : "";
        }
    }
}
}
'@
}
function Test-Link([IO.FileSystemInfo] $Item) { ($Item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0 }

# Walks a folder without following links. Returns logical bytes (every hard-link name counted),
# unique bytes (each hard-linked file once; with -Unique), the file count and the links found.
function Measure-Tree([string] $Path, [switch] $Unique) {
    $r = [pscustomobject]@{ Logical = [double]0; UniqueBytes = [double]0; Files = 0; Links = New-Object 'System.Collections.Generic.List[string]' }
    $seen = New-Object 'System.Collections.Generic.HashSet[string]'
    $stack = New-Object 'System.Collections.Generic.Stack[IO.DirectoryInfo]'
    $stack.Push([IO.DirectoryInfo]::new($Path))
    while ($stack.Count -gt 0) {
        $dir = $stack.Pop()
        foreach ($e in $dir.EnumerateFileSystemInfos()) {
            if (Test-Link $e) { $r.Links.Add($e.FullName); continue }
            if ($e -is [IO.DirectoryInfo]) { $stack.Push($e); continue }
            $r.Files++; $r.Logical += $e.Length
            if ($Unique) {
                $k = [CleanTarget.FileId]::LinkKey($e.FullName)
                if ($k -eq '' -or $null -eq $k -or $seen.Add($k)) { $r.UniqueBytes += $e.Length }
            }
        }
    }
    $r
}
function Format-GiB([double] $Bytes) { ($Bytes / 1GB).ToString('F2', $inv) }
function Get-FreeBytes { [double]([IO.DriveInfo]::new([IO.Path]::GetPathRoot($target)).AvailableFreeSpace) }

function Get-Category([string] $Name) {
    $p = Join-Path $target $Name
    $item = Get-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue
    if (-not $item) { return '' }
    if (Test-Link $item) { return 'link' }
    if (-not $item.PSIsContainer) { return '' }
    switch -CaseSensitive ($Name) {
        '.clean-target-trash' { return 'trash' }
        'debug' { return 'debug' }
        { $_ -in 'full-check', 'full-check-msrv' } { return 'gate' }
        'llvm-cov-target' { return 'coverage' }
        { $_ -in 'release', 'packager' } { return 'release' }
        { $_ -in 'msrv', 'docs-check', 'doc', 'tmp' } { return 'oneoff' }
    }
    if ($Name -cmatch '^[a-z0-9_]+-[a-z0-9_]+-[a-z0-9_]+(-[a-z0-9_]+)?$' -and ((Test-Path -LiteralPath (Join-Path $p 'debug')) -or (Test-Path -LiteralPath (Join-Path $p 'release')))) { return 'cross' }
    'unknown'
}
function Get-TopEntries {
    if (-not (Test-Path -LiteralPath $target -PathType Container)) { return @() }
    $names = @(Get-ChildItem -LiteralPath $target -Force | Where-Object { $_.PSIsContainer -or (Test-Link $_) } | ForEach-Object { $_.Name } | Where-Object { $_ -ne '.clean-target.lock' })
    [Array]::Sort($names, [StringComparer]::Ordinal)
    $names
}
function Get-IncrementalDirs {
    foreach ($n in Get-TopEntries) {
        if ((Get-Category $n) -notin 'debug', 'gate', 'coverage', 'release', 'cross', 'oneoff') { continue }
        $top = Join-Path $target $n
        $candidates = @(Join-Path $top 'incremental') + @(Get-ChildItem -LiteralPath $top -Directory -Force -ErrorAction SilentlyContinue | Where-Object { -not (Test-Link $_) } | ForEach-Object { Join-Path $_.FullName 'incremental' })
        foreach ($d in $candidates) {
            $i = Get-Item -LiteralPath $d -Force -ErrorAction SilentlyContinue
            if ($i -and $i.PSIsContainer -and -not (Test-Link $i)) { $d.Substring($target.Length + 1).Replace('\', '/') }
        }
    }
}
function Test-CargoOutput([string] $Path) {
    if (Test-Path -LiteralPath (Join-Path $Path 'CACHEDIR.TAG') -PathType Leaf) { return $true }
    $level = @([IO.DirectoryInfo]::new($Path))
    for ($depth = 1; $depth -le 3; $depth++) {
        $next = @()
        foreach ($d in $level) { foreach ($c in $d.EnumerateDirectories()) { if (Test-Link $c) { continue }; if ($c.Name -eq '.fingerprint') { return $true }; $next += $c } }
        $level = $next
    }
    $false
}
function Test-InsideTarget([string] $Rel) {
    $full = [IO.Path]::GetFullPath((Join-Path $target $Rel))
    $troot = [IO.Path]::GetFullPath($target).TrimEnd('\') + '\'
    if (-not $full.StartsWith($troot, [StringComparison]::OrdinalIgnoreCase)) { return $false }
    # Every component from target\ down must be a real folder, not a link or junction.
    $p = $troot.TrimEnd('\')
    foreach ($part in $Rel.Split('/')) {
        $p = Join-Path $p $part
        $i = Get-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue
        if (-not $i -or -not $i.PSIsContainer -or (Test-Link $i)) { return $false }
    }
    $true
}
function Get-RunningBuildTools {
    $running = @(Get-Process -ErrorAction SilentlyContinue | ForEach-Object { $_.ProcessName.ToLowerInvariant() })
    @($processNames | Where-Object { $running -contains $_.ToLowerInvariant() })
}
function Get-HeldCargoLocks([string] $Path) {
    $base = $Path
    if ((Split-Path -Leaf $base) -eq 'incremental') { $base = Split-Path -Parent $base }
    $files = @()
    $level = @([IO.DirectoryInfo]::new($base))
    for ($depth = 0; $depth -le 3 -and $level.Count -gt 0; $depth++) {
        $next = @()
        foreach ($d in $level) {
            foreach ($n in '.cargo-lock', '.cargo-build-lock', '.cargo-artifact-lock') { $f = Join-Path $d.FullName $n; if ([IO.File]::Exists($f)) { $files += $f } }
            if ($depth -lt 3) { foreach ($c in $d.EnumerateDirectories()) { if (-not (Test-Link $c) -and $c.Name -ne 'incremental' -and $c.Name -ne 'deps') { $next += $c } } }
        }
        $level = $next
    }
    foreach ($f in $files) {
        try {
            $fs = [IO.File]::Open($f, 'Open', 'ReadWrite', 'ReadWrite, Delete')
            try { $fs.Lock(0, 1); $fs.Unlock(0, 1) } catch { $f.Substring($target.Length + 1).Replace('\', '/') } finally { $fs.Dispose() }
        } catch { $f.Substring($target.Length + 1).Replace('\', '/') }
    }
}
function Find-GitBash {
    if ($env:OS -ne 'Windows_NT') { return (Get-Command bash -ErrorAction SilentlyContinue).Source }
    $git = Get-Command git -ErrorAction SilentlyContinue
    if (-not $git) { return $null }
    $b = Join-Path (Split-Path (Split-Path $git.Source)) 'bin\bash.exe'
    if (Test-Path -LiteralPath $b) { $b } else { $null }
}

# ---- report -------------------------------------------------------------------------------
function Write-Warning30([double] $Bytes, [string] $Measure) {
    if ($Bytes -gt $warn * 1GB) {
        Write-Host "WARNING: target/ uses $(Format-GiB $Bytes) GiB ($Measure), above the $WarnGiB GiB warning threshold."
        Write-Host '         Nothing was deleted. See docs/DEVELOPMENT.md "Build storage and cleanup" (scripts/clean-target.ps1 -Clean ...).'
    }
}
if ($Summary) {
    if (-not (Test-Path -LiteralPath $target -PathType Container)) { Write-Host 'Build storage: no target/ folder'; exit 0 }
    # Logical size (fast; hard links counted once per name, so it can only over-report).
    $m = Measure-Tree $target
    Write-Host "Build storage: target/ uses $(Format-GiB $m.Logical) GiB (logical; warning threshold $WarnGiB GiB); $(Format-GiB (Get-FreeBytes)) GiB free"
    Write-Warning30 $m.Logical 'logical'
    exit 0
}
$cleaning = $Clean.Count -gt 0 -or $Unknown.Count -gt 0 -or $PostRelease
if (-not $cleaning) {
    Write-Host "Build storage in $target"
    if (-not (Test-Path -LiteralPath $target -PathType Container)) { Write-Host '  (no target/ folder)'; exit 0 }
    Write-Host ('  {0,-12} {1,-34} {2,12} {3,12}' -f 'category', 'folder', 'logical GiB', 'unique GiB')
    foreach ($n in Get-TopEntries) {
        $c = Get-Category $n
        if ($c -eq 'link') { Write-Host ('  {0,-12} {1,-34} {2,12} {3,12}' -f 'link', "target/$n", '-', '-'); Write-Host '               (a link: never followed or removed)'; continue }
        if (-not $c) { continue }
        $m = Measure-Tree (Join-Path $target $n) -Unique
        Write-Host ('  {0,-12} {1,-34} {2,12} {3,12}' -f $c, "target/$n", (Format-GiB $m.Logical), (Format-GiB $m.UniqueBytes))
        if ($c -eq 'unknown') { Write-Host '               (not a known category: reported only; see -Unknown)' }
        if ($c -eq 'trash') { Write-Host '               (left by an interrupted or failed cleanup; removed by the next cleaning run)' }
    }
    $inc = @(Get-IncrementalDirs)
    if ($inc.Count -gt 0) {
        $l = 0.0; $u = 0.0
        foreach ($d in $inc) { $m = Measure-Tree (Join-Path $target $d) -Unique; $l += $m.Logical; $u += $m.UniqueBytes }
        Write-Host ('  {0,-12} {1,-34} {2,12} {3,12}' -f '(incremental', 'caches inside the folders above)', (Format-GiB $l), (Format-GiB $u))
    }
    $t = Measure-Tree $target -Unique
    Write-Host "  total: $(Format-GiB $t.Logical) GiB logical (each hard-link name counted), $(Format-GiB $t.UniqueBytes) GiB unique (hard links once)"
    Write-Host "  free space on this drive: $(Format-GiB (Get-FreeBytes)) GiB"
    Write-Warning30 $t.UniqueBytes 'unique'
    exit 0
}

# ---- plan ---------------------------------------------------------------------------------
if ($PostRelease) {
    $bash = Find-GitBash
    if (-not $bash) { Write-Err 'post-release cleanup NOT performed: Git Bash is needed for the release verification'; exit 1 }
    $verifyArgs = @((Join-Path $PSScriptRoot 'clean-target.sh'), '--verify-release', $PostRelease)
    if ($Repo) { $verifyArgs += @('--repo', $Repo) }
    & $bash @verifyArgs
    if ($LASTEXITCODE -ne 0) { Write-Err 'post-release cleanup NOT performed: the release could not be fully verified'; exit 1 }
    $selected = New-Object 'System.Collections.Generic.List[string]'; $postReleaseCategories | ForEach-Object { $selected.Add($_) }
}
if (-not (Test-Path -LiteralPath $target -PathType Container)) { Write-Host 'Nothing to remove: no target/ folder.'; exit 0 }
$plan = New-Object 'System.Collections.Generic.List[object]'
foreach ($n in Get-TopEntries) {
    $c = Get-Category $n
    if ($c -in 'debug', 'gate', 'coverage', 'release', 'cross', 'oneoff' -and $selected.Contains($c)) { $plan.Add([pscustomobject]@{ Category = $c; Rel = $n }) }
    elseif ($c -eq 'trash') { $plan.Add([pscustomobject]@{ Category = 'trash'; Rel = $n }) }
}
if ($selected.Contains('incremental')) {
    foreach ($d in Get-IncrementalDirs) {
        if (-not ($plan | Where-Object { $d.StartsWith($_.Rel + '/', [StringComparison]::Ordinal) })) { $plan.Add([pscustomobject]@{ Category = 'incremental'; Rel = $d }) }
    }
}
foreach ($u in $Unknown) {
    $c = Get-Category $u
    if ($c -eq '') { Stop-Usage "-Unknown ${u}: target/$u does not exist or is not a folder" }
    if ($c -eq 'link') { Stop-Usage "-Unknown ${u}: target/$u is a link; links are never removed" }
    if ($c -ne 'unknown') { Stop-Usage "-Unknown ${u}: target/$u belongs to category '$c'; use -Clean $c" }
    if (-not (Test-CargoOutput (Join-Path $target $u))) { Stop-Usage "-Unknown ${u}: target/$u is not recognisable as Cargo output (no CACHEDIR.TAG or .fingerprint); check it and remove it by hand if it is not needed" }
    $plan.Add([pscustomobject]@{ Category = 'unknown'; Rel = $u })
}
if ($plan.Count -eq 0) { Write-Host "Nothing to remove for: $((@($selected) + $Unknown) -join ' ')"; exit 0 }
$planArray = $plan.ToArray()
$keys = [string[]]($planArray | ForEach-Object { $_.Rel })
[Array]::Sort($keys, $planArray, [StringComparer]::Ordinal)

$refused = $false
foreach ($p in $planArray) {
    if ($p.Rel.Contains('..') -or -not (Test-InsideTarget $p.Rel)) { Write-Err "refused: target/$($p.Rel) is a link or does not resolve inside target/"; $refused = $true; continue }
    $m = Measure-Tree (Join-Path $target $p.Rel)
    if ($m.Links.Count -gt 0) {
        Write-Err "refused: target/$($p.Rel) contains links (never followed or removed):"
        $m.Links | Select-Object -First 5 | ForEach-Object { [Console]::Error.WriteLine('    target/' + $_.Substring($target.Length + 1).Replace('\', '/')) }
        $refused = $true
    }
    $p | Add-Member -NotePropertyName Logical -NotePropertyValue $m.Logical
}
if ($refused) { Write-Err 'nothing removed: remove or relocate the links above, or clean other categories'; exit 1 }

$busy = @(Get-RunningBuildTools)
if ($busy.Count -gt 0) { Write-Err "refused: build tools are running ($($busy -join ' ')); wait for them to finish (close the IDE's build) and try again"; exit 3 }
$held = @(foreach ($p in $planArray) { Get-HeldCargoLocks (Join-Path $target $p.Rel) })
if ($held.Count -gt 0) {
    Write-Err 'refused: Cargo lock files are held, a build is using these folders:'
    $held | ForEach-Object { [Console]::Error.WriteLine("    target/$_") }
    exit 3
}

if ($DryRun -and (Test-Path -LiteralPath $lockFile)) { Write-Err 'refused: another cleanup appears to be running (target/.clean-target.lock)'; exit 3 }
Write-Host 'Plan:'
foreach ($p in $planArray) { Write-Host ('  plan  {0,-12} target/{1}  ({2} GiB logical)' -f $p.Category, $p.Rel, (Format-GiB $p.Logical)) }
if ($DryRun) { Write-Host 'Dry run: nothing was removed.'; exit 0 }
if (-not $Yes) {
    if ([Console]::IsInputRedirected) { Write-Err 'confirmation required: run in a console, or pass -Yes'; exit 2 }
    $answer = Read-Host "Remove the folders above? Type 'yes' to continue"
    if ($answer -cne 'yes') { Write-Host 'Cancelled: nothing was removed.'; exit 2 }
}

# The lock file is held open without sharing for the whole run and deleted when it closes (also if
# this process ends abnormally), so a leftover file never blocks a later run.
try {
    $lock = [IO.FileStream]::new($lockFile, [IO.FileMode]::OpenOrCreate, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None, 4096, [IO.FileOptions]::DeleteOnClose)
} catch {
    Write-Err "another cleanup appears to be running (target/.clean-target.lock is in use). If none is, remove that file or folder and try again."
    exit 3
}
$failed = $false
try {
    $beforeFree = Get-FreeBytes; $beforeUnique = (Measure-Tree $target -Unique).UniqueBytes
    $i = 0
    foreach ($p in $planArray) {
        $i++
        $busy = @(Get-RunningBuildTools)
        if ($busy.Count -gt 0) { Write-Err "stopped: build tools started meanwhile ($($busy -join ' ')); the remaining folders were kept"; $failed = $true; break }
        $src = Join-Path $target ($p.Rel.Replace('/', '\'))
        if ($p.Category -eq 'trash') {
            try { Remove-Item -LiteralPath $src -Recurse -Force -ErrorAction Stop; Write-Host "  removed  trash        target/$($p.Rel)" }
            catch { Write-Err "could not finish removing target/$($p.Rel): $($_.Exception.Message)"; $failed = $true }
            continue
        }
        if (-not (Test-Path -LiteralPath $trash)) { New-Item -ItemType Directory -Path $trash | Out-Null }
        $dest = Join-Path $trash ('{0}-{1}-{2}-{3}' -f $p.Rel.Replace('/', '_'), (Get-Date -Format 'yyyyMMddHHmmss'), $PID, $i)
        try { [IO.Directory]::Move($src, $dest) }
        catch { Write-Err "could not move target/$($p.Rel) aside (in use?); it was kept"; $failed = $true; continue }
        try { Remove-Item -LiteralPath $dest -Recurse -Force -ErrorAction Stop; Write-Host ('  removed  {0,-12} target/{1}' -f $p.Category, $p.Rel) }
        catch { Write-Err "target/$($p.Rel) was only partly removed; the rest is in target/.clean-target-trash (removed by the next cleaning run)"; $failed = $true }
    }
    if ((Test-Path -LiteralPath $trash) -and -not (Get-ChildItem -LiteralPath $trash -Force)) { Remove-Item -LiteralPath $trash -Force }
    $afterFree = Get-FreeBytes; $afterUnique = (Measure-Tree $target -Unique).UniqueBytes
    Write-Host "target/ unique: $(Format-GiB $beforeUnique) GiB -> $(Format-GiB $afterUnique) GiB"
    Write-Host "free space: $(Format-GiB $beforeFree) GiB -> $(Format-GiB $afterFree) GiB (observed change $(Format-GiB ($afterFree - $beforeFree)) GiB; other programs can affect it)"
} finally {
    $lock.Dispose()
}
if ($failed) { Write-Err 'some folders were not removed (see above)'; exit 1 }
Write-Host 'Done.'
exit 0
