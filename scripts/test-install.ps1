# Regression tests for install.ps1 (ADR 0013), in the PowerShell that runs this file
# (CI runs it in Windows PowerShell 5.1 and PowerShell 7). No network.
#   Everywhere: signature parsing and verification, the PATH helpers (pure functions), and
#   refusals that stop before anything is changed (tampered package, wrong key, missing
#   signature, wrong version, unknown release key). LOCALAPPDATA points to a temporary folder.
#   GitHub Actions only (GITHUB_ACTIONS=true): a real -CliOnly install, reinstall, PATH
#   de-duplication and uninstall, which write the runner's user PATH in the registry. They are
#   skipped elsewhere so that a developer's PATH and registry are never changed.
# Needs openssl (Git for Windows ships one) and a built jsonfmt.exe (target\debug or
# target\release; `cargo build -p jsonfmt-cli`).
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version 3
$repo = Split-Path -Parent $PSScriptRoot
$script:passed = 0; $script:failed = 0
function Ok([string] $d) { $script:passed++; Write-Host "  ok    $d" }
function No([string] $d) { $script:failed++; Write-Host "  FAIL  $d" }
function Expect([string] $d, [scriptblock] $test) { try { if (& $test) { Ok $d } else { No $d } } catch { No "$d ($($_.Exception.Message))" } }

$openssl = (Get-Command openssl -ErrorAction SilentlyContinue).Source
if (-not $openssl) { $openssl = Join-Path $env:ProgramFiles 'Git\usr\bin\openssl.exe' }
if (-not (Test-Path $openssl)) { throw 'openssl is required (Git for Windows includes one)' }
$jsonfmt = @('target\release\jsonfmt.exe', 'target\debug\jsonfmt.exe') | ForEach-Object { Join-Path $repo $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $jsonfmt) { throw 'build jsonfmt first: cargo build -p jsonfmt-cli --locked' }
$real = (& $jsonfmt --version).Trim() -replace '^jsonfmt ', ''
$hostExe = (Get-Process -Id $PID).Path
$edition = if ($PSVersionTable.PSEdition -eq 'Core') { "PowerShell $($PSVersionTable.PSVersion)" } else { "Windows PowerShell $($PSVersionTable.PSVersion)" }
Write-Host "install.ps1 tests in $edition (jsonfmt $real)"

$tmp = Join-Path ([IO.Path]::GetTempPath()) ('jsonfmt-install-test-' + [Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $tmp | Out-Null
try {
    # Success is decided by OpenSSL's exit code only. Windows PowerShell 5.1 turns every native
    # stderr line into an error record, which $ErrorActionPreference = 'Stop' makes terminating
    # even with 2>$null; OpenSSL 3 writes RSA key-generation progress (".+++") to stderr. So
    # 'Continue' applies inside this function only, and stderr is shown when OpenSSL fails.
    function Invoke-OpenSsl {
        $ErrorActionPreference = 'Continue'
        $stderr = @(& $openssl @args 2>&1 | Where-Object { $_ -is [Management.Automation.ErrorRecord] } | ForEach-Object { "$_" })
        if ($LASTEXITCODE -ne 0) { throw "openssl $args failed (exit $LASTEXITCODE): $($stderr -join ' ')" }
    }
    function New-TestKey([string] $Name) {
        $key = Join-Path $tmp "$Name.key"
        $ec = Join-Path $tmp "$Name.ec"
        Invoke-OpenSsl ecparam -name prime256v1 -genkey -noout -out $ec
        Invoke-OpenSsl pkcs8 -topk8 -nocrypt -in $ec -out $key
        Invoke-OpenSsl pkey -in $key -pubout -out (Join-Path $tmp "$Name.pub")
    }
    New-TestKey test; New-TestKey other
    $testPub = Join-Path $tmp 'test.pub'
    $platform = 'win-x64' # release asset names (BUILD.md "Release assets")
    $src = Join-Path $tmp 'releases'
    Add-Type -AssemblyName System.IO.Compression.FileSystem

    # A release folder v<label> with the CLI zip (real jsonfmt.exe) and a fake installer.
    function New-Release([string] $Label, [string] $Base = $Label) {
        $d = Join-Path $src "v$Label"; $b = Join-Path $tmp "build-$Label"
        $inner = Join-Path $b "jsonfmt-cli-$Base-$platform"
        New-Item -ItemType Directory -Force -Path $d, $inner | Out-Null
        Copy-Item $jsonfmt (Join-Path $inner 'jsonfmt.exe')
        Set-Content -Path (Join-Path $inner 'README.txt') -Value 'readme'
        $zip = Join-Path $d "jsonfmt-cli-$Base-$platform.zip"
        [IO.Compression.ZipFile]::CreateFromDirectory($inner, $zip, 'Optimal', $true)
        # Never a real installer: plain text, so even a test bug could not run anything.
        [IO.File]::WriteAllText((Join-Path $d "jsonfmt-$Base-$platform-setup.exe"), 'not a real installer')
        Set-ReleaseSums $d
        return $d
    }
    function Set-ReleaseSums([string] $d) {
        Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $d 'SHA256SUMS'), (Join-Path $d 'SHA256SUMS.sig')
        $lines = Get-ChildItem -File $d | Sort-Object Name | ForEach-Object { "$((Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLowerInvariant())  $($_.Name)" }
        [IO.File]::WriteAllText((Join-Path $d 'SHA256SUMS'), (($lines -join "`n") + "`n"))
        Invoke-OpenSsl dgst -sha256 -sign (Join-Path $tmp 'test.key') -out (Join-Path $d 'SHA256SUMS.sig') (Join-Path $d 'SHA256SUMS')
    }

    # Runs install.ps1 in a child process of the same PowerShell, with LOCALAPPDATA in $tmp.
    $script:out = ''
    $script:installScript = Join-Path $repo 'install.ps1'
    function Invoke-Install([hashtable] $Env, [string[]] $Arguments) {
        $saved = @{}
        $all = @{ LOCALAPPDATA = (Join-Path $tmp 'localappdata'); JSONFMT_INSTALL_SOURCE = $src; JSONFMT_INSTALL_PUBLIC_KEY_FILE = $testPub
            JSONFMT_VERSION = $null; JSONFMT_CLI_ONLY = $null; JSONFMT_INSTALL_DIR = $null; JSONFMT_INSTALL_YES = $null }
        foreach ($k in $Env.Keys) { $all[$k] = $Env[$k] }
        foreach ($k in $all.Keys) { $saved[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $all[$k]) }
        New-Item -ItemType Directory -Force -Path (Join-Path $tmp 'localappdata') | Out-Null
        try {
            # Windows PowerShell 5.1 turns redirected stderr of a child into a terminating error under 'Stop'.
            $ErrorActionPreference = 'Continue'
            $script:out = (& $hostExe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $script:installScript @Arguments 2>&1 | Out-String)
            return $LASTEXITCODE
        } finally { foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) } }
    }
    # Windows PowerShell 5.1 wraps error records at the console width, even inside words.
    function Says([string] $Text) { ($script:out -replace '\s', '').Contains(($Text -replace '\s', '')) }
    function Refused([string] $d, [string] $Message, [hashtable] $Env, [string[]] $Arguments) {
        $code = Invoke-Install $Env $Arguments
        $installed = Test-Path (Join-Path $tmp 'localappdata\Programs\jsonfmt')
        if ($code -eq 0) { No "$d (exit 0)"; Write-Host $script:out }
        elseif (-not (Says $Message)) { No "$d (message)"; Write-Host $script:out }
        elseif ($installed) { No "$d (left files behind)" }
        else { Ok $d }
    }

    Write-Host '== signature and PATH helpers (functions only)'
    # The helpers live inside the script's own scope; load just their definitions from the syntax
    # tree (nothing else in install.ps1 runs).
    $ast = [Management.Automation.Language.Parser]::ParseFile((Join-Path $repo 'install.ps1'), [ref]$null, [ref]$null)
    $helpers = 'ConvertFrom-PublicKeyPem', 'ConvertFrom-DerSignature', 'Test-ReleaseSignature', 'Test-ZipLayout', 'Get-NormalizedPath',
        'Get-UserPathEntries', 'Set-UserPathEntries', 'Get-PathWithEntry', 'Get-PathWithoutEntry', 'Add-UserPathEntry', 'Remove-UserPathEntry', 'Get-MarkerFiles'
    foreach ($f in $ast.FindAll({ param($a) $a -is [Management.Automation.Language.FunctionDefinitionAst] }, $true)) {
        if ($helpers -contains $f.Name) { . ([scriptblock]::Create($f.Extent.Text)) }
    }
    Expect 'every helper is found in install.ps1' { @($helpers | Where-Object { -not (Get-Command $_ -ErrorAction SilentlyContinue) }).Count -eq 0 }
    $data = [Text.Encoding]::ASCII.GetBytes("abc  file`n")
    $dataFile = Join-Path $tmp 'data'; [IO.File]::WriteAllBytes($dataFile, $data)
    Invoke-OpenSsl dgst -sha256 -sign (Join-Path $tmp 'test.key') -out "$dataFile.sig" $dataFile
    $sig = [IO.File]::ReadAllBytes("$dataFile.sig")
    $pem = [IO.File]::ReadAllText($testPub)
    $otherPem = [IO.File]::ReadAllText((Join-Path $tmp 'other.pub'))
    Expect 'a valid openssl signature verifies' { Test-ReleaseSignature $data $sig $pem }
    Expect 'changed data fails' { -not (Test-ReleaseSignature ([Text.Encoding]::ASCII.GetBytes("abd  file`n")) $sig $pem) }
    Expect 'another key fails' { -not (Test-ReleaseSignature $data $sig $otherPem) }
    $bad = [byte[]]$sig.Clone(); $bad[$bad.Length - 1] = $bad[$bad.Length - 1] -bxor 1
    Expect 'a changed signature fails' { -not (Test-ReleaseSignature $data $bad $pem) }
    Expect 'an empty signature fails' { -not (Test-ReleaseSignature $data ([byte[]]@()) $pem) }
    Expect 'a truncated signature fails' { -not (Test-ReleaseSignature $data ([byte[]]$sig[0..10]) $pem) }
    Expect 'the placeholder is not a key' { -not (Test-ReleaseSignature $data $sig 'NOT CONFIGURED') }
    Expect 'an RSA key is not accepted' {
        Invoke-OpenSsl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:2048 -out (Join-Path $tmp 'rsa.key')
        Invoke-OpenSsl pkey -in (Join-Path $tmp 'rsa.key') -pubout -out (Join-Path $tmp 'rsa.pub')
        Invoke-OpenSsl dgst -sha256 -sign (Join-Path $tmp 'rsa.key') -out "$dataFile.rsa.sig" $dataFile
        $rsaPem = [IO.File]::ReadAllText((Join-Path $tmp 'rsa.pub'))
        # A real RSA public key (not an empty file), which is refused both as a key and for verifying.
        $rsaPem.StartsWith('-----BEGIN PUBLIC KEY-----') -and $rsaPem.Length -gt 400 -and
            ($null -eq (ConvertFrom-PublicKeyPem $rsaPem)) -and
            -not (Test-ReleaseSignature $data ([IO.File]::ReadAllBytes("$dataFile.rsa.sig")) $rsaPem)
    }
    Expect 'Invoke-OpenSsl: a failing OpenSSL command throws with its exit code' {
        try { Invoke-OpenSsl pkey -in (Join-Path $tmp 'missing.key') -pubout -out (Join-Path $tmp 'missing.pub'); $false }
        catch { $_.Exception.Message -match '^openssl pkey .* failed \(exit [1-9][0-9]*\)' }
    }
    # Many signatures, so r and s values with leading zero bytes (shorter DER integers) occur.
    Expect '64 fresh signatures all verify (variable-length DER integers)' {
        $all = $true
        for ($i = 0; $i -lt 64; $i++) {
            Invoke-OpenSsl dgst -sha256 -sign (Join-Path $tmp 'test.key') -out "$dataFile.sig" $dataFile
            if (-not (Test-ReleaseSignature $data ([IO.File]::ReadAllBytes("$dataFile.sig")) $pem)) { $all = $false }
        }
        $all
    }
    $dir = 'C:\Users\me\AppData\Local\Programs\jsonfmt'
    Expect 'PATH: adds a missing folder at the end' { (Get-PathWithEntry @('C:\a', '%USERPROFILE%\bin') $dir) -join ';' -eq "C:\a;%USERPROFILE%\bin;$dir" }
    Expect 'PATH: adds to an empty PATH' { (Get-PathWithEntry @() $dir) -join ';' -eq $dir }
    Expect 'PATH: no change when present once' { $null -eq (Get-PathWithEntry @('C:\a', $dir) $dir) }
    Expect 'PATH: no change for another spelling (case, trailing \)' { $null -eq (Get-PathWithEntry @('C:\a', ($dir.ToUpper() + '\')) $dir) }
    Expect 'PATH: duplicates collapse into one entry' { (Get-PathWithEntry @($dir, 'C:\a', "$dir\") $dir) -join ';' -eq "C:\a;$dir" }
    Expect 'PATH: %LOCALAPPDATA% spelling counts as the same folder' {
        $null -eq (Get-PathWithEntry @('C:\a', '%LOCALAPPDATA%\Programs\jsonfmt') (Join-Path $env:LOCALAPPDATA 'Programs\jsonfmt'))
    }
    Expect 'PATH: other entries keep their spelling (%USERPROFILE% unexpanded)' { (Get-PathWithEntry @('%USERPROFILE%\bin') $dir)[0] -eq '%USERPROFILE%\bin' }
    Expect 'PATH: removes every spelling of the folder' { (Get-PathWithoutEntry @($dir, 'C:\a', "$dir\") $dir) -join ';' -eq 'C:\a' }
    Expect 'PATH: removing a missing folder changes nothing' { $null -eq (Get-PathWithoutEntry @('C:\a') $dir) }
    function New-TestZip([string] $Name, [string[]] $Entries) {
        $path = Join-Path $tmp $Name
        $z = [IO.Compression.ZipFile]::Open($path, 'Create')
        try { foreach ($e in $Entries) { $w = New-Object IO.StreamWriter($z.CreateEntry($e).Open()); $w.Write('x'); $w.Dispose() } } finally { $z.Dispose() }
        return $path
    }
    Add-Type -AssemblyName System.IO.Compression
    Expect 'zip layout: files under the top folder are accepted' { Test-ZipLayout (New-TestZip 'ok.zip' @('top/jsonfmt.exe', 'top/README.md')) 'top' }
    Expect 'zip layout: a ".." entry is refused' { -not (Test-ZipLayout (New-TestZip 'dots.zip' @('top/jsonfmt.exe', 'top/../evil.exe')) 'top') }
    Expect 'zip layout: an entry outside the top folder is refused' { -not (Test-ZipLayout (New-TestZip 'other.zip' @('top/jsonfmt.exe', 'other/evil.exe')) 'top') }
    Expect 'zip layout: a backslash or drive path is refused' { -not (Test-ZipLayout (New-TestZip 'drive.zip' @('top/jsonfmt.exe', 'C:\evil.exe')) 'top') }
    Expect 'zip layout: a similarly named folder is refused' { -not (Test-ZipLayout (New-TestZip 'prefix.zip' @('top-evil/jsonfmt.exe')) 'top') }
    $markerFile = Join-Path $tmp 'marker'
    [IO.File]::WriteAllLines($markerFile, [string[]]@('jsonfmt 1.0.0 installed by install.ps1', 'file jsonfmt.exe', 'file ..\evil', 'file C:\x', 'file README.md'))
    Expect 'marker: only plain file names are used for removal' { (Get-MarkerFiles $markerFile) -join ',' -eq 'jsonfmt.exe,README.md' }

    Write-Host '== refusals (nothing is installed, PATH untouched)'
    New-Release $real | Out-Null
    $cli = @('-CliOnly', '-Yes', '-Version', $real)
    $tampered = New-Release '7.0.1'
    Add-Content -Path (Join-Path $tampered "jsonfmt-cli-7.0.1-$platform.zip") -Value 'x'
    Add-Content -Path (Join-Path $tampered "jsonfmt-7.0.1-$platform-setup.exe") -Value 'x'
    Refused 'a tampered package is refused' 'does not match the signed SHA256SUMS' @{} @('-CliOnly', '-Yes', '-Version', '7.0.1')
    Refused 'a tampered installer is never run' 'does not match the signed SHA256SUMS' @{} @('-Yes', '-Version', '7.0.1')
    $edited = New-Release '7.0.2'
    Add-Content -Path (Join-Path $edited 'SHA256SUMS') -Value "0000  extra"
    Refused 'an edited SHA256SUMS fails the signature' 'is not signed with the JSON Formatter release key' @{} @('-CliOnly', '-Yes', '-Version', '7.0.2')
    Refused 'a signature by another key is refused' 'is not signed with the JSON Formatter release key' @{ JSONFMT_INSTALL_PUBLIC_KEY_FILE = (Join-Path $tmp 'other.pub') } $cli
    $nosig = New-Release '7.0.3'; Remove-Item (Join-Path $nosig 'SHA256SUMS.sig')
    Refused 'a release without SHA256SUMS.sig is refused' 'SHA256SUMS.sig is missing' @{} @('-CliOnly', '-Yes', '-Version', '7.0.3')
    New-Release '9.9.9' | Out-Null
    Refused 'a binary reporting another version is refused' "expected 'jsonfmt 9.9.9'" @{} @('-CliOnly', '-Yes', '-Version', '9.9.9')
    # A copy of install.ps1 in the unconfigured state (placeholder instead of a key), so this
    # holds whether or not the repository's copy already embeds the release key.
    $unconfigured = Join-Path $tmp 'install-unconfigured.ps1'
    $bytes = [IO.File]::ReadAllBytes($script:installScript)
    $hasBom = $bytes.Length -ge 3 -and $bytes[0] -eq 0xEF -and $bytes[1] -eq 0xBB -and $bytes[2] -eq 0xBF
    $text = [IO.File]::ReadAllText($script:installScript)
    $nl = if ($text.Contains("`r`n")) { "`r`n" } else { "`n" }
    $placeholder = [regex]::Replace($text, '(?s)(# BEGIN JSONFMT RELEASE KEY\r?\n).*?(\r?\n# END JSONFMT RELEASE KEY)',
        { param($m) $m.Groups[1].Value + "`$ReleaseKey = @'" + $nl + 'NOT CONFIGURED' + $nl + "'@" + $m.Groups[2].Value })
    [IO.File]::WriteAllText($unconfigured, $placeholder, (New-Object Text.UTF8Encoding($hasBom)))
    $script:installScript = $unconfigured
    try {
        Refused 'without the release key in the script, nothing is installed' 'has no release key' @{ JSONFMT_INSTALL_PUBLIC_KEY_FILE = $null } $cli
    } finally { $script:installScript = Join-Path $repo 'install.ps1' }
    Refused 'an invalid version is refused' 'is not a version' @{} @('-CliOnly', '-Yes', '-Version', '1.0')
    $foreign = Join-Path $tmp 'foreign'; New-Item -ItemType Directory -Force $foreign | Out-Null; Set-Content (Join-Path $foreign 'mine.txt') 'mine'
    Refused 'a foreign -InstallDir is not used' 'was not created by this script' @{} @('-CliOnly', '-Yes', '-Version', $real, '-InstallDir', $foreign)
    Expect 'the foreign folder is unchanged' { (Get-Content (Join-Path $foreign 'mine.txt')) -eq 'mine' -and @(Get-ChildItem $foreign).Count -eq 1 }
    $code = Invoke-Install @{} @('-Uninstall', '-Yes')
    Expect 'uninstall with nothing installed is harmless' { $code -eq 0 -and (Says 'Nothing to uninstall') }
    $code = Invoke-Install @{} @('-Help')
    Expect '-Help prints the usage' { $code -eq 0 -and (Says 'Usage: install.ps1') }
    Refused 'a test key without a local release folder is refused' 'only for tests with JSONFMT_INSTALL_SOURCE' @{ JSONFMT_INSTALL_SOURCE = $null } $cli
    $dup = New-Release '7.0.4'
    $sumsFile = Join-Path $dup 'SHA256SUMS'
    $first = ([IO.File]::ReadAllLines($sumsFile) | Where-Object { $_ -match 'jsonfmt-cli' })
    [IO.File]::AppendAllText($sumsFile, "$(('0' * 64))  $(($first -split '\s+', 2)[1].TrimStart('*'))`n")
    Invoke-OpenSsl dgst -sha256 -sign (Join-Path $tmp 'test.key') -out (Join-Path $dup 'SHA256SUMS.sig') $sumsFile
    Refused 'a package listed twice in a signed SHA256SUMS is refused' 'is not listed exactly once' @{} @('-CliOnly', '-Yes', '-Version', '7.0.4')

    Write-Host '== the caller''s PowerShell session is left unchanged (irm | iex)'
    # A child PowerShell with non-default settings runs the script text the way `irm | iex` does
    # (in the caller's scope): once successfully and once failing, then reports its settings.
    $probe = Join-Path $tmp 'probe.ps1'
    [IO.File]::WriteAllText($probe, @'
param([string] $Script)
$ErrorActionPreference = 'Continue'
Set-StrictMode -Off
$ProgressPreference = 'Continue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls11
$text = [IO.File]::ReadAllText($Script)
$ok = $true
try { . ([scriptblock]::Create($text)) -Uninstall -Yes } catch { $ok = $false; "UNEXPECTED: $($_.Exception.Message)" }
"SUCCESS-RAN=$ok"
$caught = ''
try { $text | Invoke-Expression } catch { $caught = $_.Exception.Message }
"FAILURE-CAUGHT=$caught"
"EAP=$ErrorActionPreference"
$strict = try { $null = $thisVariableDoesNotExist; 'off' } catch { 'on' }
"STRICT=$strict"
"PROGRESS=$ProgressPreference"
"PROTOCOL=$([Net.ServicePointManager]::SecurityProtocol)"
"FUNCTIONS=$(@(Get-Command Fail, Test-ReleaseSignature, Get-Asset, Confirm-Step -ErrorAction SilentlyContinue).Count)"
"VARIABLES=$(@(Get-Variable mode, ReleaseKey, work, appDir, marker -ErrorAction SilentlyContinue).Count)"
'ALIVE'
'@)
    $saved = @{}
    $probeEnv = @{ LOCALAPPDATA = (Join-Path $tmp 'localappdata'); JSONFMT_INSTALL_SOURCE = $src; JSONFMT_INSTALL_PUBLIC_KEY_FILE = $testPub
        JSONFMT_CLI_ONLY = '1'; JSONFMT_INSTALL_YES = '1'; JSONFMT_VERSION = '7.0.1'; JSONFMT_INSTALL_DIR = $null }
    foreach ($k in $probeEnv.Keys) { $saved[$k] = [Environment]::GetEnvironmentVariable($k); [Environment]::SetEnvironmentVariable($k, $probeEnv[$k]) }
    try {
        $ErrorActionPreference = 'Continue'
        $script:out = (& $hostExe -NoProfile -NonInteractive -ExecutionPolicy Bypass -File $probe -Script (Join-Path $repo 'install.ps1') 2>&1 | Out-String)
        $probeCode = $LASTEXITCODE
        $ErrorActionPreference = 'Stop'
    } finally { foreach ($k in $saved.Keys) { [Environment]::SetEnvironmentVariable($k, $saved[$k]) } }
    $probeLines = @($script:out -split "`r?`n")
    function Probe([string] $Key) { $l = @($probeLines | Where-Object { $_.StartsWith("$Key=") }); if ($l.Count) { $l[0].Substring($Key.Length + 1) } else { '<missing>' } }
    Expect 'session: a successful run (dot-sourced, as iex does) completes' { (Probe 'SUCCESS-RAN') -eq 'True' }
    Expect 'session: a failed install reports its error to the caller' { (Probe 'FAILURE-CAUGHT') -like '*does not match the signed SHA256SUMS*' }
    Expect 'session: $ErrorActionPreference is unchanged' { (Probe 'EAP') -eq 'Continue' }
    Expect 'session: strict mode stays off' { (Probe 'STRICT') -eq 'off' }
    Expect 'session: $ProgressPreference is unchanged' { (Probe 'PROGRESS') -eq 'Continue' }
    Expect 'session: the TLS protocol setting is restored' { (Probe 'PROTOCOL') -eq 'Tls11' }
    Expect 'session: no installer functions are left behind' { (Probe 'FUNCTIONS') -eq '0' }
    Expect 'session: no installer variables are left behind' { (Probe 'VARIABLES') -eq '0' }
    Expect 'session: the session is still running afterwards' { $probeCode -eq 0 -and ($probeLines -contains 'ALIVE') }
    if (-not ($probeLines -contains 'ALIVE')) { Write-Host $script:out }
    Expect 'session: nothing was installed by the probe' { -not (Test-Path (Join-Path $tmp 'localappdata\Programs\jsonfmt')) }

    if ($env:GITHUB_ACTIONS -eq 'true') {
        Write-Host '== CLI-only install, reinstall, uninstall (CI runner: writes the user PATH)'
        $installDir = Join-Path $tmp 'localappdata\Programs\jsonfmt'
        $userPath = { @(Get-UserPathEntries) }
        $countEntries = { @(& $userPath | Where-Object { (Get-NormalizedPath $_) -eq (Get-NormalizedPath $installDir) }).Count }
        $before = (& $userPath) -join ';'
        try {
            # Unattended through environment variables, the way `irm | iex` users pass options.
            $code = Invoke-Install @{ JSONFMT_CLI_ONLY = '1'; JSONFMT_INSTALL_YES = '1'; JSONFMT_VERSION = $real } @()
            Expect 'install succeeds (options from environment variables)' { $code -eq 0 }
            if ($code -ne 0) { Write-Host $script:out }
            Expect 'jsonfmt.exe is installed and reports the version' { (& (Join-Path $installDir 'jsonfmt.exe') --version).Trim() -eq "jsonfmt $real" }
            Expect 'the install marker is written' { Test-Path (Join-Path $installDir '.jsonfmt-install') }
            Expect 'one user PATH entry' { (& $countEntries) -eq 1 }
            $code = Invoke-Install @{} $cli
            Expect 'reinstall (upgrade path) succeeds' { $code -eq 0 }
            Expect 'still one user PATH entry after reinstall' { (& $countEntries) -eq 1 }
            Expect 'a mode switch to the app is refused' { (Invoke-Install @{} @('-Yes', '-Version', $real)) -ne 0 -and (Says 'run with -CliOnly -Uninstall first') }
            Expect 'the marker lists the installed files' { (Get-MarkerFiles (Join-Path $installDir '.jsonfmt-install')) -contains 'jsonfmt.exe' }
            Expect 'no temporary copies are left' { @(Get-ChildItem $installDir -Filter '*.jsonfmt-new').Count -eq 0 }
            Set-Content -Path (Join-Path $installDir 'mine.txt') -Value 'mine'
            $code = Invoke-Install @{} @('-Uninstall', '-Yes')
            Expect 'uninstall with a foreign file succeeds' { $code -eq 0 -and (Says 'it contains files this script did not install') }
            Expect 'uninstall keeps files it did not install (and their folder)' { (Get-Content (Join-Path $installDir 'mine.txt')) -eq 'mine' -and -not (Test-Path (Join-Path $installDir 'jsonfmt.exe')) }
            Remove-Item -Recurse -Force $installDir
            $code = Invoke-Install @{} $cli
            Expect 'install again after that' { $code -eq 0 }
            $code = Invoke-Install @{} @('-Uninstall', '-Yes')
            Expect 'uninstall succeeds' { $code -eq 0 }
            Expect 'uninstall removes the folder' { -not (Test-Path $installDir) }
            Expect 'uninstall removes the PATH entry' { (& $countEntries) -eq 0 }
            Expect 'the rest of the user PATH is as before' { ((& $userPath) -join ';') -eq $before }
        } finally {
            [void](Remove-UserPathEntry $installDir)
        }
    } else {
        Write-Host '== skipped: real install/uninstall cycle (writes the user PATH; runs on GitHub Actions only)'
    }

    Write-Host '== script checks'
    $text = [IO.File]::ReadAllText((Join-Path $repo 'install.ps1'))
    $embedded = [regex]::Match($text, "(?s)# BEGIN JSONFMT RELEASE KEY\r?\n\`$ReleaseKey = @'\r?\n(.*?)\r?\n'@\r?\n# END JSONFMT RELEASE KEY").Groups[1].Value
    $committed = Join-Path $repo 'packaging\release-signing\jsonfmt-release-signing.pub.pem'
    if (Test-Path $committed) {
        Expect 'install.ps1 embeds the committed public key' { ($embedded -replace "`r", '') -eq ([IO.File]::ReadAllText($committed).Trim() -replace "`r", '') }
    } else {
        Expect 'no committed key yet: install.ps1 holds the placeholder' { $embedded -eq 'NOT CONFIGURED' }
    }
    $tokens = $null; $errors = $null
    [void][Management.Automation.Language.Parser]::ParseInput($text, [ref]$tokens, [ref]$errors)
    Expect 'install.ps1 parses without errors' { @($errors).Count -eq 0 }
    $exits = @($ast.FindAll({ param($a) $a -is [Management.Automation.Language.ExitStatementAst] }, $true))
    Expect 'install.ps1 never uses exit (it would close an iex caller''s window)' { $exits.Count -eq 0 -and $text -notmatch 'Environment\]::Exit' }
    Expect 'install.ps1 runs its body in a child scope (& { ... })' { $text -match "(?m)^& \{\r?\nparam\(" }
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
Write-Host "install.ps1 tests ($edition): $script:passed passed, $script:failed failed"
if ($script:failed -gt 0) { exit 1 }
