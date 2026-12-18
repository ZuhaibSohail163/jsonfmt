# Regression tests for scripts/clean-target.ps1 and the -CleanAfter / storage summary of
# scripts/check.ps1, in the PowerShell that runs this file (check.ps1 -Full runs it in PowerShell 7
# and Windows PowerShell 5.1). Every case uses a fake repository in a temporary folder, never this
# repository's target\. GitHub, Git and the release verifier are fakes (bash scripts run by the
# shared release verification in clean-target.sh): no network, no commits, no real builds.
# Windows only (junctions, Windows file locks). Also checks that clean-target.ps1 and
# clean-target.sh plan exactly the same folders.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3
$repo = Split-Path -Parent $PSScriptRoot
$script:passed = 0; $script:failed = 0
$script:out = ''; $script:rc = 0
function Ok([string] $d) { $script:passed++; Write-Host "  ok    $d" }
function No([string] $d) { $script:failed++; Write-Host "  FAIL  $d"; if ($script:out) { ($script:out -split "`n" | Select-Object -First 15) | ForEach-Object { Write-Host "        | $_" } } }
function Expect([string] $d, [scriptblock] $test) { try { if (& $test) { Ok $d } else { No $d } } catch { No "$d ($($_.Exception.Message))" } }

if ($env:OS -ne 'Windows_NT') { Write-Host 'clean-target.ps1 tests: Windows only (skipped)'; exit 0 }
$hostExe = (Get-Process -Id $PID).Path
$edition = if ($PSVersionTable.PSEdition -eq 'Core') { "PowerShell $($PSVersionTable.PSVersion)" } else { "Windows PowerShell $($PSVersionTable.PSVersion)" }
Write-Host "clean-target.ps1 tests in $edition"
$git = Get-Command git -ErrorAction SilentlyContinue
$bash = if ($git) { Join-Path (Split-Path (Split-Path $git.Source)) 'bin\bash.exe' } else { $null }
if (-not $bash -or -not (Test-Path $bash)) { throw 'Git Bash is required (release verification and the equivalence checks)' }

$work = Join-Path ([IO.Path]::GetTempPath()) ('jsonfmt-clean-target-test-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $work | Out-Null
$env:CLEAN_TARGET_PROCESS_NAMES = 'ctfake-build-tool' # real build tools must not influence the tests
$script:n = 0
$script:R = ''; $script:T = ''
$background = New-Object 'System.Collections.Generic.List[System.Diagnostics.Process]'

function New-FakeRepo {
    $script:n++
    $script:R = Join-Path $work "repo$script:n"; $script:T = Join-Path $script:R 'target'
    foreach ($d in 'scripts', 'src', 'packaging\release-signing') { New-Item -ItemType Directory -Force -Path (Join-Path $script:R $d) | Out-Null }
    Copy-Item (Join-Path $repo 'scripts\clean-target.ps1'), (Join-Path $repo 'scripts\clean-target.sh') (Join-Path $script:R 'scripts')
    Set-Content -LiteralPath (Join-Path $script:R 'src\main.rs') 'fn main() {}'
    Set-Content -LiteralPath (Join-Path $script:R 'secret.pem') 'secret'
    Set-Content -LiteralPath (Join-Path $script:R 'lcov.info') 'report'
    $dirs = 'debug\deps', 'debug\incremental\s1', 'full-check\debug\deps', 'full-check\debug\incremental\s2', 'full-check-msrv\debug\deps',
        'llvm-cov-target\debug\deps', 'release\incremental\s3', 'packager\x', 'msrv\debug\deps', 'docs-check', 'doc', 'tmp',
        'x86_64-unknown-linux-gnu\release\.fingerprint', 'notes', 'old-build\debug'
    foreach ($d in $dirs) { New-Item -ItemType Directory -Force -Path (Join-Path $script:T $d) | Out-Null }
    $files = @{ 'debug\deps\a.rlib' = 'a'; 'debug\incremental\s1\f' = 'i'; 'debug\.cargo-lock' = ''; 'full-check\debug\deps\b.rlib' = 'b'
        'full-check\debug\incremental\s2\f' = 'i'; 'full-check\debug\.cargo-lock' = ''; 'full-check-msrv\debug\deps\c.rlib' = 'c'
        'llvm-cov-target\debug\deps\d.rlib' = 'd'; 'llvm-cov-target\x.profraw' = 'p'; 'release\e.exe' = 'e'; 'release\incremental\s3\f' = 'i'
        'packager\x\installer.nsi' = 'n'; 'msrv\debug\deps\f.rlib' = 'f'; 'docs-check\CACHEDIR.TAG' = 'tag'; 'doc\index.html' = 'h'
        'x86_64-unknown-linux-gnu\release\.fingerprint\x' = 'x'; 'notes\notes.txt' = 'keep'; 'old-build\CACHEDIR.TAG' = 'tag'
        'old-build\debug\o' = 'o'; 'CACHEDIR.TAG' = 'tag'; '.rustc_info.json' = '{}' }
    foreach ($f in $files.Keys) { [IO.File]::WriteAllText((Join-Path $script:T $f), $files[$f]) }
    $outside = Join-Path $work "outside$script:n"; New-Item -ItemType Directory -Force -Path $outside | Out-Null
    Set-Content -LiteralPath (Join-Path $outside 'keep') 'keep'
}
function Get-Snapshot { (Get-ChildItem -LiteralPath $script:R -Recurse -Force | ForEach-Object { $_.FullName.Substring($script:R.Length) } | Sort-Object) -join "`n" }
# Windows PowerShell 5.1 turns a native command's stderr lines into error records, which
# $ErrorActionPreference = 'Stop' would make terminating; the scripts report refusals on stderr.
function Invoke-CT {
    $ErrorActionPreference = 'Continue'
    $all = & $hostExe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $script:R 'scripts\clean-target.ps1') @args 2>&1
    $script:rc = $LASTEXITCODE
    $script:out = ($all | ForEach-Object { "$_" }) -join "`n"
}
function Invoke-CTBash {
    $ErrorActionPreference = 'Continue'
    $all = '' | & $bash (Join-Path $script:R 'scripts/clean-target.sh').Replace('\', '/') @args 2>&1
    $script:rc = $LASTEXITCODE
    $script:out = ($all | ForEach-Object { "$_" }) -join "`n"
}
function Test-Gone([string[]] $Paths) { foreach ($p in $Paths) { if (Test-Path -LiteralPath (Join-Path $script:T $p)) { return $false } }; $true }
function Test-Preserved {
    (Test-Path (Join-Path $script:R 'src\main.rs')) -and (Test-Path (Join-Path $script:R 'secret.pem')) -and (Test-Path (Join-Path $script:R 'lcov.info')) -and
    (Test-Path (Join-Path $script:T 'CACHEDIR.TAG')) -and (Test-Path (Join-Path $script:T '.rustc_info.json')) -and
    (Test-Path (Join-Path $script:T 'notes\notes.txt')) -and (Test-Path (Join-Path $work "outside$script:n\keep"))
}
function New-Junction([string] $Link, [string] $To) { cmd /c mklink /J "$Link" "$To" | Out-Null; Test-Path -LiteralPath $Link }
function Has([string] $Pattern) { $script:out -match $Pattern }

try {
    Write-Host '== report and summary (read-only)'
    New-FakeRepo; $before = Get-Snapshot
    Invoke-CT
    Expect 'report exits 0' { $script:rc -eq 0 }
    Expect 'report lists every category' { foreach ($c in 'debug', 'gate', 'coverage', 'release', 'oneoff', 'cross', 'unknown') { if ($script:out -notmatch "(?m)^  $c ") { return $false } }; $true }
    Expect 'report marks unknown folders as reported only' { Has 'not a known category: reported only' }
    Expect 'report shows logical and unique (hard links once) totals' { Has 'GiB unique \(hard links once\)' }
    Invoke-CT -Summary
    Expect 'summary is one line without a warning under the threshold' { ($script:out -split "`n").Count -eq 1 -and (Has '^Build storage: target/ uses') }
    Invoke-CT -Summary -WarnGiB 0.00000001
    Expect 'summary warns above the threshold and says nothing was deleted' { (Has '(?m)^WARNING: target/ uses') -and (Has 'Nothing was deleted') }
    $env:JSONFMT_TARGET_WARN_GIB = '0.00000001'; Invoke-CT -Summary; Remove-Item env:JSONFMT_TARGET_WARN_GIB
    Expect 'JSONFMT_TARGET_WARN_GIB sets the threshold' { Has '(?m)^WARNING' }
    Expect 'report and summary changed nothing' { $before -eq (Get-Snapshot) }

    Write-Host '== usage errors (exit 2, nothing changed)'
    $usage = @(@('-Clean', 'bogus'), @('-Clean', 'debug,nope'), @('-Unknown', '..\x'), @('-Unknown', 'a/b'), @('-Unknown', '..'), @('-Unknown', '.'),
        @('-Unknown', 'C:\abs'), @('-WarnGiB', '0'), @('-WarnGiB', 'abc'), @('-Summary', '-Clean', 'debug'), @('-PostRelease', 'v1.0.0', '-Clean', 'debug'))
    foreach ($a in $usage) { Invoke-CT @a; Expect "rejects: $($a -join ' ')" { $script:rc -eq 2 } }
    Expect 'usage errors changed nothing' { $before -eq (Get-Snapshot) }

    Write-Host '== dry run and confirmation'
    Invoke-CT -Clean all -DryRun
    Expect 'dry run exits 0 and plans every known folder' { if ($script:rc -ne 0) { return $false }; foreach ($p in 'debug', 'full-check', 'full-check-msrv', 'llvm-cov-target', 'release', 'packager', 'msrv', 'docs-check', 'doc', 'tmp', 'x86_64-unknown-linux-gnu') { if ($script:out -notmatch "  plan  .* target/$([regex]::Escape($p))  \(") { return $false } }; $true }
    Expect 'dry run plans no unknown folder' { -not (Has 'target/notes|target/old-build') }
    Expect 'dry run changed nothing' { $before -eq (Get-Snapshot) }
    $ErrorActionPreference = 'Continue'
    $all = '' | & $hostExe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $script:R 'scripts\clean-target.ps1') -Clean debug 2>&1; $script:rc = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    Expect 'without -Yes and without a console: exit 2' { $script:rc -eq 2 }
    Expect 'no confirmation changed nothing' { $before -eq (Get-Snapshot) }

    Write-Host '== selective cleanup and repeated runs'
    Invoke-CT -Clean debug -Yes
    Expect '-Clean debug exits 0 and removes only target\debug' { $script:rc -eq 0 -and (Test-Gone 'debug') -and (Test-Path (Join-Path $script:T 'full-check')) -and (Test-Path (Join-Path $script:T 'release')) }
    Expect 'unrelated files are preserved' { Test-Preserved }
    Expect 'before/after storage is reported' { (Has '(?m)^free space: .* GiB -> .* GiB \(observed change') -and (Has '(?m)^target/ unique:') }
    Invoke-CT -Clean debug -Yes
    Expect 'repeating it is safe (exit 0, nothing to remove)' { $script:rc -eq 0 -and (Has 'Nothing to remove') }
    Invoke-CT -Clean incremental -Yes
    Expect '-Clean incremental removes only incremental caches' { (Test-Gone 'full-check\debug\incremental', 'release\incremental') -and (Test-Path (Join-Path $script:T 'full-check\debug\deps\b.rlib')) }
    Invoke-CT -Clean 'gate,coverage' -Yes
    Expect 'a category list removes each listed category' { $script:rc -eq 0 -and (Test-Gone 'full-check', 'full-check-msrv', 'llvm-cov-target') -and (Test-Path (Join-Path $script:T 'msrv')) }
    Invoke-CT -Clean all -Yes
    Expect '-Clean all removes the remaining known folders' { Test-Gone 'release', 'packager', 'msrv', 'docs-check', 'doc', 'tmp', 'x86_64-unknown-linux-gnu' }
    Expect '-Clean all keeps unknown folders, target''s own files and everything outside' { (Test-Path (Join-Path $script:T 'old-build')) -and (Test-Preserved) }
    Expect 'no trash or lock is left behind' { Test-Gone '.clean-target-trash', '.clean-target.lock' }

    Write-Host '== unknown folders'
    New-FakeRepo
    Invoke-CT -Unknown notes -Yes; Expect 'an unknown folder that is not Cargo output is refused (exit 2)' { $script:rc -eq 2 -and (Test-Path (Join-Path $script:T 'notes\notes.txt')) }
    Invoke-CT -Unknown debug -Yes; Expect '-Unknown refuses a folder of a known category' { $script:rc -eq 2 -and (Has 'use -Clean debug') }
    Invoke-CT -Unknown missing -Yes; Expect '-Unknown refuses a missing folder' { $script:rc -eq 2 }
    Invoke-CT -Unknown old-build -Yes; Expect '-Unknown removes a recognised Cargo folder' { $script:rc -eq 0 -and (Test-Gone 'old-build') -and (Test-Path (Join-Path $script:T 'notes')) }

    Write-Host '== junctions'
    New-FakeRepo; $outside = Join-Path $work "outside$script:n"
    Expect 'a junction can be created for the tests' { New-Junction (Join-Path $script:T 'debug\deps\escape') $outside }
    Invoke-CT -Clean debug -Yes
    Expect 'a junction inside a candidate refuses the cleanup (exit 1)' { $script:rc -eq 1 -and (Has 'contains links') -and (Test-Path (Join-Path $script:T 'debug\deps\a.rlib')) }
    Expect 'the junction''s target outside target\ is untouched' { Test-Path (Join-Path $outside 'keep') }
    cmd /c rmdir (Join-Path $script:T 'debug\deps\escape') | Out-Null
    New-Junction (Join-Path $script:T 'linked') $outside | Out-Null
    Invoke-CT; Expect 'a top-level junction is reported as a link' { Has '(?m)^  link\s+target/linked' }
    Invoke-CT -Unknown linked -Yes; Expect '-Unknown refuses a junction' { $script:rc -eq 2 -and (Test-Path (Join-Path $outside 'keep')) }
    Remove-Item -LiteralPath (Join-Path $script:T 'release') -Recurse -Force
    New-Junction (Join-Path $script:T 'release') $outside | Out-Null
    Invoke-CT -Clean release -Yes
    Expect 'a known name that is a junction is never removed or followed' { (Test-Path (Join-Path $script:T 'release')) -and (Test-Path (Join-Path $outside 'keep')) }
    Expect 'everything else is preserved' { Test-Preserved }

    Write-Host '== concurrency protection'
    New-FakeRepo
    $lock = [IO.FileStream]::new((Join-Path $script:T '.clean-target.lock'), 'OpenOrCreate', 'ReadWrite', 'None')
    Invoke-CT -Clean debug -Yes; Expect 'a running cleanup''s lock refuses the cleanup (exit 3)' { $script:rc -eq 3 -and (Test-Path (Join-Path $script:T 'debug')) }
    Invoke-CT -Clean debug -DryRun; Expect 'the dry run reports the lock too (exit 3)' { $script:rc -eq 3 }
    $lock.Dispose()
    Invoke-CT -Clean oneoff -Yes; Expect 'a leftover lock file that nobody holds does not block (exit 0)' { $script:rc -eq 0 -and (Test-Gone 'msrv') }
    Remove-Item -LiteralPath (Join-Path $script:T '.clean-target.lock') -Force -ErrorAction SilentlyContinue
    Expect 'the lock is deleted when the run ends' { Test-Gone '.clean-target.lock' }
    $fake = Join-Path $work 'ctfake-build-tool.exe'; Copy-Item (Join-Path $env:SystemRoot 'System32\ping.exe') $fake
    $p = Start-Process $fake -ArgumentList '-n', '30', '127.0.0.1' -WindowStyle Hidden -PassThru; $background.Add($p); Start-Sleep 1
    Invoke-CT -Clean debug -Yes; Expect 'a running build tool refuses the cleanup (exit 3)' { $script:rc -eq 3 -and (Has 'build tools are running') -and (Test-Path (Join-Path $script:T 'debug')) }
    Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $p.WaitForExit()
    $fs = [IO.File]::Open((Join-Path $script:T 'debug\.cargo-lock'), 'Open', 'ReadWrite', 'ReadWrite, Delete'); $fs.Lock(0, [long]::MaxValue)
    Invoke-CT -Clean debug -Yes; Expect 'a held Cargo lock file refuses the cleanup (exit 3)' { $script:rc -eq 3 -and (Has 'Cargo lock files are held') -and (Test-Path (Join-Path $script:T 'debug')) }
    $fs.Unlock(0, [long]::MaxValue); $fs.Dispose()
    Invoke-CT -Clean debug -Yes; Expect 'after the build ends, the cleanup proceeds' { $script:rc -eq 0 -and (Test-Gone 'debug') }

    Write-Host '== partial failures and leftovers'
    New-FakeRepo
    New-Item -ItemType Directory -Force -Path (Join-Path $script:T '.clean-target-trash\debug-old\x') | Out-Null
    Set-Content -LiteralPath (Join-Path $script:T '.clean-target-trash\debug-old\x\f') 't'
    Invoke-CT; Expect 'the report shows a leftover trash folder' { Has 'left by an interrupted or failed cleanup' }
    $held = [IO.File]::Open((Join-Path $script:T 'full-check\debug\deps\b.rlib'), 'Open', 'Read', 'Read') # no delete sharing
    Invoke-CT -Clean 'debug,gate' -Yes
    Expect 'a folder in use is kept, the others are removed (exit 1)' { $script:rc -eq 1 -and (Has 'could not move target/full-check aside') -and (Test-Gone 'debug', 'full-check-msrv') -and (Test-Path (Join-Path $script:T 'full-check\debug\deps\b.rlib')) }
    Expect 'the leftover trash was removed by the cleaning run' { Test-Gone '.clean-target-trash\debug-old' }
    $held.Dispose()
    Invoke-CT -Clean gate -Yes; Expect 'the next run finishes the cleanup (exit 0)' { $script:rc -eq 0 -and (Test-Gone 'full-check', '.clean-target-trash') }
    Expect 'unrelated files are preserved' { Test-Preserved }
    Remove-Item -LiteralPath $script:T -Recurse -Force
    Invoke-CT; Expect 'a missing target\ folder is reported, exit 0' { $script:rc -eq 0 -and (Has 'no target/ folder') }
    Invoke-CT -Clean all -Yes; Expect 'cleaning without target\ is a no-op, exit 0' { $script:rc -eq 0 }

    Write-Host '== -PostRelease (mocked GitHub, Git and verifier; shared verification in clean-target.sh)'
    $fakes = Join-Path $work 'fakes'; New-Item -ItemType Directory -Force -Path (Join-Path $fakes 'assets') | Out-Null
    $sums = ('a' * 64) + "  pkg-a.tar.gz`n" + ('b' * 64) + "  pkg-b.zip`n"
    [IO.File]::WriteAllText((Join-Path $fakes 'assets\SHA256SUMS'), $sums)
    [IO.File]::WriteAllText((Join-Path $fakes 'assets\pkg-a.tar.gz'), 'a'); [IO.File]::WriteAllText((Join-Path $fakes 'assets\pkg-b.zip'), 'b')
    $lf = { param($t) $t.Replace("`r`n", "`n") }
    [IO.File]::WriteAllText((Join-Path $fakes 'gh'), (& $lf @'
#!/usr/bin/env bash
case "$1 $2" in
  "release view") [[ "${FAKE_VIEW:-}" == fail ]] && exit 1; printf '%s\n' "$FAKE_VIEW" ;;
  "release download")
    [[ "${FAKE_DOWNLOAD:-ok}" == fail ]] && exit 1
    while [[ $# -gt 0 ]]; do [[ "$1" == --dir ]] && dir="$2"; shift; done
    mkdir -p "$dir" && cp "$FAKE_ASSETS"/* "$dir/" ;;
  "attestation verify") [[ "$3" == *"${FAKE_ATTEST_FAIL:-none}"* ]] && exit 1; exit 0 ;;
  *) echo "fake gh: unexpected $*" >&2; exit 99 ;;
esac
'@))
    [IO.File]::WriteAllText((Join-Path $fakes 'git'), (& $lf @'
#!/usr/bin/env bash
[[ "$1" == -C ]] && shift 2
case "$1" in
  remote) echo "https://github.com/example/project.git" ;;
  cat-file) [[ -z "${FAKE_GIT_MISSING:-}" ]] ;;
  diff) [[ -z "${FAKE_GIT_DIFFERS:-}" ]] ;;
  *) exit 99 ;;
esac
'@))
    $releaseTag = & $lf @'
#!/usr/bin/env bash
[[ "$1 $2 $3 $4 $5" == "check example/project v9.8.7 1111111111111111111111111111111111111111 --require" ]] || exit 98
exit "${FAKE_TAG_RC:-0}"
'@
    $verifier = & $lf @'
#!/usr/bin/env bash
[[ "$2 $3" == "9.8.7 --complete" ]] || exit 97
echo "  PASS  exactly the 2 expected assets plus SHA256SUMS"
echo "  PASS  SHA256SUMS verifies (2 files)"
[[ -z "${FAKE_NO_SIG:-}" ]] && echo "  PASS  SHA256SUMS.sig verifies with the committed release public key"
[[ "${FAKE_VERIFY_RC:-0}" -ne 0 ]] && echo "  FAIL  something"
exit "${FAKE_VERIFY_RC:-0}"
'@
    function Add-ReleaseStubs {
        [IO.File]::WriteAllText((Join-Path $script:R 'scripts\release-tag.sh'), $releaseTag)
        [IO.File]::WriteAllText((Join-Path $script:R 'scripts\verify-release-assets.sh'), $verifier)
    }
    $toBash = { param($p) (& $bash -c 'cygpath -u "$1"' _ $p).Trim() }
    $env:GH = & $toBash (Join-Path $fakes 'gh'); $env:GIT = & $toBash (Join-Path $fakes 'git'); $env:FAKE_ASSETS = & $toBash (Join-Path $fakes 'assets')
    $good = "false`tv9.8.7`t1111111111111111111111111111111111111111"
    $cases = [ordered]@{
        'a draft release' = @{ FAKE_VIEW = "true`tv9.8.7`t1111111111111111111111111111111111111111" }
        'a release of another tag' = @{ FAKE_VIEW = "false`tv9.8.6`t1111111111111111111111111111111111111111" }
        'a failed GitHub request' = @{ FAKE_VIEW = 'fail' }
        'a tag that does not point at the commit' = @{ FAKE_TAG_RC = '1' }
        'a verifier that differs from the release''s' = @{ FAKE_GIT_DIFFERS = '1' }
        'a failed download' = @{ FAKE_DOWNLOAD = 'fail' }
        'a failed asset verification' = @{ FAKE_VERIFY_RC = '1' }
        'an unconfirmed signature' = @{ FAKE_NO_SIG = '1' }
        'a package without provenance' = @{ FAKE_ATTEST_FAIL = 'pkg-b.zip' }
    }
    foreach ($name in $cases.Keys) {
        New-FakeRepo; Add-ReleaseStubs; $b = Get-Snapshot
        $env:FAKE_VIEW = $good
        foreach ($k in $cases[$name].Keys) { Set-Item "env:$k" $cases[$name][$k] }
        Invoke-CT -PostRelease v9.8.7 -Yes
        foreach ($k in $cases[$name].Keys) { Remove-Item "env:$k" -ErrorAction SilentlyContinue }
        Expect "${name}: exit 1, nothing removed" { $script:rc -eq 1 -and $b -eq (Get-Snapshot) -and (Has 'post-release cleanup NOT performed') }
    }
    New-FakeRepo; Add-ReleaseStubs; $env:FAKE_VIEW = $good
    Invoke-CT -PostRelease v9.8.7 -DryRun
    Expect 'post-release dry run verifies and plans, removes nothing' { $script:rc -eq 0 -and (Has 'Release v9.8.7 verified') -and (Has 'Dry run') -and (Test-Path (Join-Path $script:T 'debug')) }
    Invoke-CT -PostRelease v9.8.7 -Yes
    Expect 'a verified release is cleaned up (exit 0)' { $script:rc -eq 0 -and (Test-Gone 'debug', 'full-check', 'full-check-msrv', 'llvm-cov-target', 'release', 'packager', 'msrv', 'docs-check', 'doc', 'tmp', 'x86_64-unknown-linux-gnu') }
    Expect 'post-release keeps unknown folders and unrelated files' { (Test-Path (Join-Path $script:T 'old-build')) -and (Test-Preserved) }
    Expect 'the verification output separates publication, verifier, assets, signature and provenance' { foreach ($k in 'ok    publication:', 'ok    verifier:', 'ok    assets:', 'ok    signature:', 'ok    provenance: all 2 packages') { if (-not $script:out.Contains($k)) { return $false } }; $true }
    Expect 'the verification output has no shell errors' { -not (Has 'command not found|syntax error|unbound variable') }
    foreach ($v in 'GH', 'GIT', 'FAKE_ASSETS', 'FAKE_VIEW') { Remove-Item "env:$v" -ErrorAction SilentlyContinue }

    Write-Host '== equivalence with clean-target.sh'
    New-FakeRepo
    foreach ($sel in @(@('-Clean', 'all'), @('-Clean', 'incremental'), @('-Clean', 'debug,gate'), @('-Clean', 'cross,oneoff'), @('-Unknown', 'old-build'))) {
        Invoke-CT @sel -DryRun; $psPlan = @($script:out -split "`n" | Where-Object { $_ -match '^  plan  ' }); $psRc = $script:rc
        $bashSel = @($sel[0].Replace('-Clean', '--clean').Replace('-Unknown', '--unknown'), $sel[1])
        Invoke-CTBash @bashSel --dry-run; $shPlan = @($script:out -split "`n" | Where-Object { $_ -match '^  plan  ' })
        Expect "both variants plan the same folders and sizes for $($sel -join ' ')" { $psRc -eq 0 -and $script:rc -eq 0 -and $psPlan.Count -gt 0 -and (($psPlan -join "`n") -ceq ($shPlan -join "`n")) }
    }
    Invoke-CT; $psRows = @($script:out -split "`n" | Where-Object { $_ -match '^  (debug|gate|coverage|release|cross|oneoff|unknown|link) ' } | ForEach-Object { ($_ -split '\s+')[1..3] -join ' ' })
    Invoke-CTBash; $shRows = @($script:out -split "`n" | Where-Object { $_ -match '^  (debug|gate|coverage|release|cross|oneoff|unknown|link) ' } | ForEach-Object { ($_ -split '\s+')[1..3] -join ' ' })
    Expect 'both reports list the same folders, categories and logical sizes' { $psRows.Count -gt 0 -and (($psRows -join "`n") -ceq ($shRows -join "`n")) }
    foreach ($pair in @(@(@('-Clean', 'bogus'), @('--clean', 'bogus')), @(@('-Unknown', '..'), @('--unknown', '..')), @(@('-Unknown', 'notes', '-Yes'), @('--unknown', 'notes', '--yes')))) {
        Invoke-CT @($pair[0]); $a = $script:rc; Invoke-CTBash @($pair[1]); $b = $script:rc
        Expect "both variants exit $a for $($pair[0] -join ' ')" { $a -eq $b -and $a -eq 2 }
    }

    Write-Host '== check.ps1 -CleanAfter and storage summary (fake cargo)'
    function New-GateRepo {
        New-FakeRepo
        Copy-Item (Join-Path $repo 'scripts\check.ps1') (Join-Path $script:R 'scripts')
        foreach ($s in 'test-release-verify.sh', 'test-release-tag.sh', 'test-install.sh', 'test-release-signing.sh', 'test-ci-changes.sh', 'test-ci-result.sh', 'test-clean-target.sh', 'jsonpath-cts.sh') {
            [IO.File]::WriteAllText((Join-Path $script:R "scripts\$s"), "#!/usr/bin/env bash`nexit 0`n")
        }
        foreach ($s in 'test-install.ps1', 'test-installer-smoke-lib.ps1', 'test-clean-target.ps1') { Set-Content -LiteralPath (Join-Path $script:R "scripts\$s") 'exit 0' }
        $bin = Join-Path $script:R 'bin'; New-Item -ItemType Directory -Path $bin | Out-Null
        Set-Content -LiteralPath (Join-Path $bin 'cargo.cmd') "@echo off`r`nif defined FAKE_SLOW if `"%1`"==`"%FAKE_SLOW%`" ping -n 30 127.0.0.1 >nul`r`nif defined FAKE_FAIL if `"%1`"==`"%FAKE_FAIL%`" exit /b 1`r`nexit /b 0"
        Set-Content -LiteralPath (Join-Path $bin 'rustup.cmd') "@echo off`r`necho 1.92-x86_64-pc-windows-msvc (default)"
        Set-Content -LiteralPath (Join-Path $bin 'cargo-deny.cmd') "@echo off`r`nexit /b 0"
    }
    function Invoke-Gate {
        $ErrorActionPreference = 'Continue'
        $oldPath = $env:PATH; $env:PATH = (Join-Path $script:R 'bin') + ';' + $env:PATH; $env:JSONFMT_CTS = 'x'
        try {
            $all = & $hostExe -NoProfile -ExecutionPolicy Bypass -File (Join-Path $script:R 'scripts\check.ps1') @args 2>&1
            $script:rc = $LASTEXITCODE; $script:out = ($all | ForEach-Object { "$_" }) -join "`n"
        } finally { $env:PATH = $oldPath; Remove-Item env:JSONFMT_CTS }
    }
    New-GateRepo; Invoke-Gate -Full -CleanAfter
    Expect 'after a passing full run, -CleanAfter removes only the gate folders' { $script:rc -eq 0 -and (Test-Gone 'full-check', 'full-check-msrv') -and (Test-Path (Join-Path $script:T 'debug')) -and (Test-Path (Join-Path $script:T 'llvm-cov-target')) }
    Expect 'the run ends with the storage summary' { ($script:out.TrimEnd() -split "`n")[-1] -match '^Build storage: target/ uses' }
    New-GateRepo; Invoke-Gate -Full
    Expect 'without -CleanAfter nothing is removed' { $script:rc -eq 0 -and (Test-Path (Join-Path $script:T 'full-check')) }
    New-GateRepo; $env:FAKE_FAIL = 'doc'; Invoke-Gate -Full -CleanAfter; Remove-Item env:FAKE_FAIL
    Expect 'a failed run removes nothing and keeps its exit status' { $script:rc -ne 0 -and (Test-Path (Join-Path $script:T 'full-check')) -and (Test-Path (Join-Path $script:T 'full-check-msrv')) }
    Expect 'a failed run still ends with the storage summary' { Has '(?m)^Build storage: target/ uses' }
    New-GateRepo; Remove-Item -LiteralPath (Join-Path $script:R 'bin\rustup.cmd'); Set-Content -LiteralPath (Join-Path $script:R 'bin\rustup.cmd') "@echo off`r`necho stable-x86_64-pc-windows-msvc"
    Invoke-Gate -Full -CleanAfter
    Expect 'a run with skipped steps removes nothing' { (Test-Path (Join-Path $script:T 'full-check')) -and (Has 'nothing removed, because 1 step\(s\) were skipped') }
    New-GateRepo; Invoke-Gate -CleanAfter
    Expect '-CleanAfter without -Full is a usage error' { $script:rc -eq 2 -and (Test-Path (Join-Path $script:T 'full-check')) }
    New-GateRepo
    $oldPath = $env:PATH; $env:PATH = (Join-Path $script:R 'bin') + ';' + $env:PATH; $env:JSONFMT_CTS = 'x'; $env:FAKE_SLOW = 'doc'
    $g = Start-Process $hostExe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', (Join-Path $script:R 'scripts\check.ps1'), '-Full', '-CleanAfter' -WindowStyle Hidden -PassThru
    $env:PATH = $oldPath; Remove-Item env:JSONFMT_CTS, env:FAKE_SLOW
    Start-Sleep 8
    $ErrorActionPreference = 'Continue'; taskkill /T /F /PID $g.Id 2>&1 | Out-Null; $ErrorActionPreference = 'Stop'; $g.WaitForExit()
    Expect 'an interrupted run removes nothing' { (Test-Path (Join-Path $script:T 'full-check')) -and (Test-Path (Join-Path $script:T 'full-check-msrv')) }
} finally {
    foreach ($p in $background) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    Remove-Item env:CLEAN_TARGET_PROCESS_NAMES -ErrorAction SilentlyContinue
    # Junctions first (rmdir removes the link, never its target), then the rest.
    Get-ChildItem -LiteralPath $work -Recurse -Force -Directory -ErrorAction SilentlyContinue | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint } |
        ForEach-Object { cmd /c rmdir "$($_.FullName)" | Out-Null }
    Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host "clean-target.ps1 tests ($edition): $script:passed passed, $script:failed failed"
if ($script:failed -gt 0) { exit 1 }
exit 0
