# Headless smoke test for `jsonfmt` on Windows PowerShell 5.1 / PowerShell 7
# (Tasks 1047, 1048, 1087). Usage: scripts/smoke-cli.ps1 [-Bin jsonfmt]
# With no -Bin it resolves `jsonfmt` from PATH, which is exactly the check an
# installer smoke test needs ("a new terminal finds the command").
param([string]$Bin = "jsonfmt")
# Native-command stderr must not become a terminating error (PS 5.1); every
# step checks $LASTEXITCODE explicitly instead.
$ErrorActionPreference = "Continue"
# Windows PowerShell 5.1 pipes ASCII to native programs by default; use UTF-8.
$OutputEncoding = [System.Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)

function Fail($msg) { [Console]::Error.WriteLine("SMOKE FAIL: $msg"); exit 1 }
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("jsonfmt-smoke-" + [Guid]::NewGuid())
New-Item -ItemType Directory $tmp | Out-Null
try {
    $cmd = Get-Command $Bin -ErrorAction SilentlyContinue
    if (-not $cmd) { Fail "'$Bin' not found on PATH" }
    "Using $($cmd.Source)"

    $v = & $Bin --version
    if ($LASTEXITCODE -ne 0 -or $v -notmatch '^jsonfmt \d+\.\d+\.\d+') { Fail "--version: $v" }
    & $Bin --help | Out-Null
    if ($LASTEXITCODE -ne 0) { Fail "--help" }

    $out = ('{"b":1,"a":[true]}' | & $Bin format --sort-keys) -join "`n"
    if ($out -ne "{`n  `"a`": [`n    true`n  ],`n  `"b`": 1`n}") { Fail "format via pipe: $out" }

    $e = [char]0xE9  # keeps this script ASCII-only for PS 5.1
    $out = "{ `"a`" : `"h${e}llo`" }" | & $Bin minify
    if ($out -ne "{`"a`":`"h${e}llo`"}") { Fail "minify UTF-8 via pipe: $out" }

    '[1]' | & $Bin validate -q
    if ($LASTEXITCODE -ne 0) { Fail "validate valid" }
    '{"a":' | & $Bin validate -q 2>$null
    if ($LASTEXITCODE -ne 1) { Fail "invalid JSON exit code $LASTEXITCODE" }

    $out = ('{"a":1}' | & $Bin convert --to xml) -join "`n"
    if ($out -notmatch '<a>1</a>') { Fail "xml conversion" }

    $in = Join-Path $tmp "in.json"; $dest = Join-Path $tmp "out.json"
    [IO.File]::WriteAllText($in, '[1]')
    & $Bin format $in -o $dest
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $dest)) { Fail "file output" }
    & $Bin format $in -o $dest 2>$null
    if ($LASTEXITCODE -ne 3) { Fail "overwrite protection exit code $LASTEXITCODE" }

    "CLI smoke test passed: $v"
} finally {
    Remove-Item -Recurse -Force $tmp
}
