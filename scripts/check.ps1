# Local quality gate: the same four checks CI runs (Task 1116).
# Usage: pwsh scripts/check.ps1   (or: powershell -ExecutionPolicy Bypass -File scripts/check.ps1)
#        pwsh scripts/check.ps1 -Full   closer to CI (Task 1127): also warnings as errors in a
#          separate target folder, CI's property-test budget, strict rustdoc, the MSRV build,
#          cargo deny, the release/install script suites (Git Bash and PowerShell) and, when
#          JSONFMT_CTS names a cts.json, the pinned JSONPath Compliance Test Suite.
#        pwsh scripts/check.ps1 -Full -CleanAfter   then, only if every step ran and passed (none
#          skipped), remove the full gate's build folders (target\full-check and
#          target\full-check-msrv) with scripts/clean-target.ps1. Off by default; a failed,
#          cancelled or interrupted run removes nothing.
# Stops at the first failing step and exits with that step's status. In -Full mode a step whose
# tool is not installed is reported as SKIPPED (never as passed) and listed at the end.
# Every completed or failed run ends with a read-only line on the size of target\
# (clean-target.ps1 -Summary), with a warning above 30 GiB; it never deletes anything or changes
# the exit status.
param([switch]$Full, [switch]$CleanAfter)
$ErrorActionPreference = "Continue"
Set-Location (Join-Path $PSScriptRoot "..")
if ($CleanAfter -and -not $Full) {
    [Console]::Error.WriteLine("usage: -CleanAfter needs -Full (it removes the full gate's build folders)")
    exit 2
}

function Show-BuildStorage {
    try { & (Join-Path $PSScriptRoot "clean-target.ps1") -Summary } catch { Write-Host "Build storage: not measured ($($_.Exception.Message))" }
}
function Invoke-Step([string]$Display, [scriptblock]$Command) {
    Write-Host "==> $Display"
    & $Command
    if ($LASTEXITCODE -ne 0) {
        $code = $LASTEXITCODE
        [Console]::Error.WriteLine("FAILED: $Display")
        Show-BuildStorage
        exit $code
    }
}
$skipped = [System.Collections.Generic.List[string]]::new()
function Skip-Step([string]$Reason) {
    Write-Host "==> SKIPPED: $Reason"
    $skipped.Add($Reason)
}

$steps = @(
    @("fmt", "--all", "--", "--check"),
    @("clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"),
    @("test", "--workspace", "--locked"),
    @("build", "--workspace", "--locked")
)
foreach ($step in $steps) {
    Invoke-Step ("cargo " + ($step -join " ")) { & cargo @step }
}

if ($Full) {
    # Environment changes are scoped to each step and restored afterwards.
    function Invoke-WithEnv([hashtable]$Vars, [scriptblock]$Command) {
        # Restores each variable afterwards, removing it if it was unset. (Not
        # [Environment]::SetEnvironmentVariable($k, $null): PowerShell passes $null to a .NET
        # string parameter as "", and an empty CARGO_TARGET_DIR breaks every later cargo call.)
        $old = @{}
        foreach ($k in $Vars.Keys) { $old[$k] = (Get-Item "env:$k" -ErrorAction SilentlyContinue).Value; Set-Item "env:$k" $Vars[$k] }
        try { & $Command } finally {
            foreach ($k in $old.Keys) {
                if ($null -eq $old[$k]) { Remove-Item "env:$k" -ErrorAction SilentlyContinue } else { Set-Item "env:$k" $old[$k] }
            }
        }
    }
    Invoke-Step "CI test (RUSTFLAGS=-D warnings, PROPTEST_CASES=2048)" {
        Invoke-WithEnv @{ RUSTFLAGS = "-D warnings"; PROPTEST_CASES = "2048"; CARGO_TARGET_DIR = "target/full-check" } { cargo test --workspace --locked }
    }
    Invoke-Step "rustdoc (RUSTDOCFLAGS=-D warnings)" {
        Invoke-WithEnv @{ RUSTDOCFLAGS = "-D warnings"; CARGO_TARGET_DIR = "target/full-check" } { cargo doc --workspace --no-deps --locked }
    }
    if ((rustup toolchain list 2>$null) -match '^1\.92') {
        Invoke-Step "MSRV build (cargo +1.92)" {
            Invoke-WithEnv @{ CARGO_TARGET_DIR = "target/full-check-msrv" } { cargo +1.92 build --workspace --locked }
        }
    } else {
        Skip-Step "MSRV build: toolchain 1.92 not installed (rustup toolchain install 1.92)"
    }
    if (Get-Command cargo-deny -ErrorAction SilentlyContinue) {
        Invoke-Step "cargo deny --locked check" { cargo deny --locked check }
    } else {
        Skip-Step "cargo deny: not installed (cargo install cargo-deny --locked)"
    }
    # Git Bash, not C:\Windows\System32\bash.exe (WSL), which `bash` may resolve to.
    $git = Get-Command git -ErrorAction SilentlyContinue
    $gitBash = if ($git) { Join-Path (Split-Path (Split-Path $git.Source)) "bin\bash.exe" }
    if ($IsWindows -or $env:OS -eq 'Windows_NT') { $bash = $gitBash } else { $bash = (Get-Command bash -ErrorAction SilentlyContinue).Source }
    if ($bash -and (Test-Path $bash)) {
        foreach ($s in "test-release-verify.sh", "test-release-tag.sh", "test-install.sh", "test-release-signing.sh", "test-ci-changes.sh", "test-ci-result.sh", "test-clean-target.sh") {
            Invoke-Step "bash scripts/$s" { & $bash "scripts/$s" }
        }
        if ($env:JSONFMT_CTS) {
            Invoke-Step "JSONPath Compliance Test Suite (pinned)" { & $bash scripts/jsonpath-cts.sh $env:JSONFMT_CTS }
        } else {
            Skip-Step "JSONPath Compliance Test Suite: set JSONFMT_CTS to a downloaded cts.json (see scripts/jsonpath-cts.sh)"
        }
    } else {
        Skip-Step "shell script suites: Git Bash not found"
    }
    if ($IsWindows -or $env:OS -eq 'Windows_NT') {
        Invoke-Step "install.ps1 tests (PowerShell 7)" { pwsh -NoProfile -File scripts/test-install.ps1 }
        Invoke-Step "install.ps1 tests (Windows PowerShell 5.1)" { powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/test-install.ps1 }
        Invoke-Step "installer smoke-test helper" { pwsh -NoProfile -File scripts/test-installer-smoke-lib.ps1 }
        Invoke-Step "build storage maintenance (PowerShell 7)" { pwsh -NoProfile -File scripts/test-clean-target.ps1 }
        Invoke-Step "build storage maintenance (Windows PowerShell 5.1)" { powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/test-clean-target.ps1 }
    }
}

if ($skipped.Count -gt 0) {
    Write-Host "All run checks passed; $($skipped.Count) skipped (not verified):"
    $skipped | ForEach-Object { Write-Host "  - $_" }
} else {
    Write-Host "All checks passed."
}

if ($CleanAfter) {
    if ($skipped.Count -gt 0) {
        Write-Host "-CleanAfter: nothing removed, because $($skipped.Count) step(s) were skipped (not verified)."
    } else {
        Write-Host "==> -CleanAfter: removing the full gate's build folders (target\full-check, target\full-check-msrv)"
        & (Join-Path $PSScriptRoot "clean-target.ps1") -Clean gate -Yes
        if ($LASTEXITCODE -ne 0) {
            [Console]::Error.WriteLine("WARNING: every check passed, but the -CleanAfter cleanup did not complete (clean-target exit $LASTEXITCODE); nothing else was changed.")
        }
    }
}
Show-BuildStorage
exit 0
