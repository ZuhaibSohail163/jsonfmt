# End-to-end test of install.ps1 with the REAL Windows release packages (release.yml, build
# job, Windows runner). The packages are copied into a local release folder signed with a
# throwaway key (the release key signs only in the `assemble` job). Then: the desktop app
# through the per-user installer (install, reinstall, one PATH entry, uninstall), CLI only
# (install, reinstall, one PATH entry, uninstall) and a tampered installer that must not run.
# CI only: it installs for the runner user and changes that user's PATH; never run it on a
# machine you use.
# Usage: scripts/test-install-e2e.ps1 -Dist dist -Version 0.2.1 -Target x86_64-pc-windows-msvc
param([Parameter(Mandatory)] [string] $Dist, [Parameter(Mandatory)] [string] $Version, [Parameter(Mandatory)] [string] $Target)
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'test-install-e2e.ps1 installs for the current user; it runs on GitHub Actions runners only' }
$repo = Split-Path -Parent $PSScriptRoot
$base = ($Version -split '-')[0]
$script:passed = 0; $script:failed = 0
function Ok([string] $d) { $script:passed++; Write-Host "  ok    $d" }
function No([string] $d) { $script:failed++; Write-Host "::error::install.ps1 e2e: $d"; Write-Host "  FAIL  $d" }
function Expect([string] $d, [scriptblock] $test) { try { if (& $test) { Ok $d } else { No $d } } catch { No "$d ($($_.Exception.Message))" } }

# The PATH helpers of install.ps1 (definitions only, from its syntax tree; nothing else runs).
$ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $repo 'install.ps1'), [ref]$null, [ref]$null)
foreach ($f in $ast.FindAll({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] }, $true)) {
    if ($f.Name -in 'Get-NormalizedPath', 'Get-UserPathEntries') { . ([scriptblock]::Create($f.Extent.Text)) }
}

$openssl = (Get-Command openssl -ErrorAction SilentlyContinue).Source
if (-not $openssl) { $openssl = Join-Path $env:ProgramFiles 'Git\usr\bin\openssl.exe' }
$tmp = Join-Path $env:RUNNER_TEMP ('install-e2e-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
# Fails on OpenSSL's exit code, not on stderr output (see Invoke-OpenSsl in test-install.ps1).
function Invoke-OpenSsl {
    $ErrorActionPreference = 'Continue'
    $stderr = @(& $openssl @args 2>&1 | Where-Object { $_ -is [Management.Automation.ErrorRecord] } | ForEach-Object { "$_" })
    if ($LASTEXITCODE -ne 0) { throw "openssl $args failed (exit $LASTEXITCODE): $($stderr -join ' ')" }
}
Invoke-OpenSsl ecparam -name prime256v1 -genkey -noout -out "$tmp\ec.pem"
Invoke-OpenSsl pkcs8 -topk8 -nocrypt -in "$tmp\ec.pem" -out "$tmp\key.pem"
Invoke-OpenSsl pkey -in "$tmp\key.pem" -pubout -out "$tmp\key.pub"
if ($Target -ne 'x86_64-pc-windows-msvc') { throw "install.ps1 handles x86_64-pc-windows-msvc only, not $Target" }
$cliPkg = "jsonfmt-cli-$base-win-x64.zip"     # asset names: BUILD.md "Release assets"
$appPkg = "jsonfmt-$base-win-x64-setup.exe"
function New-Release([string] $Label) {
    # The packages get the file names install.ps1 expects for $Label (they carry X.Y.Z).
    $d = Join-Path $tmp "releases\v$Label"
    $labelBase = ($Label -split '-')[0]
    New-Item -ItemType Directory -Force -Path $d | Out-Null
    foreach ($f in $cliPkg, $appPkg) { Copy-Item (Join-Path $Dist $f) (Join-Path $d $f.Replace("-$base-", "-$labelBase-")) }
    $lines = Get-ChildItem -File $d | Sort-Object Name | ForEach-Object { "$((Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLowerInvariant())  $($_.Name)" }
    [IO.File]::WriteAllText("$d\SHA256SUMS", (($lines -join "`n") + "`n"))
    Invoke-OpenSsl dgst -sha256 -sign "$tmp\key.pem" -out "$d\SHA256SUMS.sig" "$d\SHA256SUMS"
    return $d
}
New-Release $Version | Out-Null
$hostExe = (Get-Process -Id $PID).Path
function Invoke-Install([string[]] $Arguments) {
    $env:JSONFMT_INSTALL_SOURCE = Join-Path $tmp 'releases'
    $env:JSONFMT_INSTALL_PUBLIC_KEY_FILE = "$tmp\key.pub"
    $ErrorActionPreference = 'Continue'
    $script:out = (& $hostExe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File (Join-Path $repo 'install.ps1') @Arguments 2>&1 | Out-String)
    $code = $LASTEXITCODE
    if ($code -ne 0) { Write-Host $script:out }
    return $code
}
$appDir = Join-Path $env:LOCALAPPDATA 'SyntaxDesk' # the build under test installs as SyntaxDesk
$cliDir = Join-Path $env:LOCALAPPDATA 'Programs\jsonfmt'
function Get-Count([string] $Dir) { @(Get-UserPathEntries | Where-Object { (Get-NormalizedPath $_) -eq (Get-NormalizedPath $Dir) }).Count }
function Get-Version([string] $Exe) { (& $Exe --version | Out-String).Trim() }

Write-Host "== desktop app + CLI ($Target)"
$pathBefore = (Get-UserPathEntries) -join ';'
Expect 'install succeeds' { (Invoke-Install @('-Yes', '-Version', $Version)) -eq 0 }
Expect "jsonfmt.exe reports $base" { (Get-Version "$appDir\jsonfmt.exe") -eq "jsonfmt $base" }
Expect 'the GUI is installed' { Test-Path "$appDir\jsonfmt-gui.exe" }
Expect 'one user PATH entry' { (Get-Count $appDir) -eq 1 }
Expect 'reinstall succeeds' { (Invoke-Install @('-Yes', '-Version', $Version)) -eq 0 }
Expect 'still one user PATH entry' { (Get-Count $appDir) -eq 1 }
Expect '-CliOnly is refused while the app is installed' { (Invoke-Install @('-CliOnly', '-Yes', '-Version', $Version)) -ne 0 }

Write-Host '== a tampered installer is refused and not run'
$t = New-Release '9.9.9'
[IO.File]::AppendAllText("$t\jsonfmt-9.9.9-win-x64-setup.exe", 'x')   # after signing: SHA256SUMS lists the original
Expect 'refused' { (Invoke-Install @('-Yes', '-Version', '9.9.9')) -ne 0 -and $script:out.Contains('does not match') }
Expect 'the installed version is untouched' { (Get-Version "$appDir\jsonfmt.exe") -eq "jsonfmt $base" }

Write-Host '== uninstall'
Expect 'uninstall succeeds' { (Invoke-Install @('-Uninstall', '-Yes')) -eq 0 }
Expect 'the app folder is gone' { -not (Test-Path "$appDir\jsonfmt.exe") }
Expect 'the PATH entry is gone' { (Get-Count $appDir) -eq 0 }

Write-Host '== CLI only'
Expect 'install succeeds' { (Invoke-Install @('-CliOnly', '-Yes', '-Version', $Version)) -eq 0 }
Expect "jsonfmt.exe reports $base" { (Get-Version "$cliDir\jsonfmt.exe") -eq "jsonfmt $base" }
Expect 'one user PATH entry' { (Get-Count $cliDir) -eq 1 }
Expect 'reinstall succeeds' { (Invoke-Install @('-CliOnly', '-Yes', '-Version', $Version)) -eq 0 }
Expect 'still one user PATH entry' { (Get-Count $cliDir) -eq 1 }
Expect 'uninstall succeeds' { (Invoke-Install @('-Uninstall', '-Yes')) -eq 0 }
Expect 'the folder is gone' { -not (Test-Path $cliDir) }
Expect 'the PATH entry is gone' { (Get-Count $cliDir) -eq 0 }
Expect 'the rest of the user PATH is as before' { ((Get-UserPathEntries) -join ';') -eq $pathBefore }

Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
Write-Host "install.ps1 end to end ($Target): $script:passed passed, $script:failed failed"
if ($script:failed -gt 0) { exit 1 }
