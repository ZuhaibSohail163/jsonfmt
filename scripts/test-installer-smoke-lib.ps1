# Regression tests for scripts/installer-smoke-lib.ps1 (Invoke-InNewShell). Safe on
# any Windows machine: it starts child PowerShell processes that print text and
# exit; nothing is installed and PATH and the registry are only read.
# Run by the CI job "test (windows-latest)":  pwsh -NoProfile -File scripts/test-installer-smoke-lib.ps1
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "installer-smoke-lib.ps1")

$script:passed = 0
$script:failed = 0
function Assert-ExitCode([string]$name, [string]$command, [int]$expected, [switch]$FreshPath) {
    $result = Invoke-InNewShell -Command $command -FreshPath:$FreshPath
    $single = ($result -is [int])
    # The installer smoke test checks results with "-ne 0"; that must be a plain comparison.
    $consistent = (($result -ne 0) -eq ($expected -ne 0))
    if ($single -and $result -eq $expected -and $consistent) {
        $script:passed++; Write-Host "  PASS  $name (exit $result)"
    } else {
        $script:failed++
        $shown = @($result) -join ' | '
        Write-Host "  FAIL  $name : returned [$shown] ($(if ($null -eq $result) { 'null' } else { $result.GetType().Name })), expected the single int $expected"
    }
}

Write-Host "exit codes"
Assert-ExitCode "success with text on stdout" "Write-Output 'CLI smoke test passed: jsonfmt 0.2.0'; exit 0" 0
Assert-ExitCode "failure with text on stdout" "Write-Output 'something failed'; exit 3" 3
Assert-ExitCode "success without output" "exit 0" 0
Assert-ExitCode "failure without output" "exit 5" 5
Assert-ExitCode "success with several lines and a number on stdout" "Write-Output 'line 1'; Write-Output 0; Write-Output 'line 3'; exit 0" 0
Assert-ExitCode "success with text on stderr" "[Console]::Error.WriteLine('warning only'); exit 0" 0
Assert-ExitCode "failure with text on stderr" "[Console]::Error.WriteLine('error text'); exit 4" 4
Assert-ExitCode "an uncaught error is a failure" "throw 'boom'" 1
Assert-ExitCode "-FreshPath: success" "Write-Output ok; exit 0" 0 -FreshPath
Assert-ExitCode "-FreshPath: failure" "exit 2" 2 -FreshPath

Write-Host "child output stays visible but is not returned"
$exe = (Get-Process -Id $PID).Path
$probe = ". '$PSScriptRoot\installer-smoke-lib.ps1'; `$r = Invoke-InNewShell 'Write-Output visible-marker-7f3; exit 0'; Write-Output ('returned:' + (@(`$r) -join ','))"
$out = (& $exe -NoProfile -NonInteractive -Command $probe | Out-String)
if ($out -match 'visible-marker-7f3' -and $out -match 'returned:0(\r?\n|$)') {
    $script:passed++; Write-Host "  PASS  output shown in the log; return value is only the exit code"
} else {
    $script:failed++; Write-Host "  FAIL  output/return separation: $out"
}

Write-Host ""
Write-Host "installer-smoke-lib tests: $script:passed passed, $script:failed failed"
if ($script:failed -ne 0) { exit 1 }
exit 0
