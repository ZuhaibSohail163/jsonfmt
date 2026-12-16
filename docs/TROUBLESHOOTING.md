# Troubleshooting (Task 1078)

Neither the CLI nor the desktop app writes log files. Diagnostics go to stderr (CLI) or the
status bar (GUI), and they never include document content: at most a short, escaped object-key
name. It is safe to paste them into an issue. Please do **not** attach confidential JSON; reduce
it to a minimal example first.

## Exit codes (CLI)

| Code | Meaning | What to do |
|---|---|---|
| 1 | invalid input | fix the JSON at the reported line/column (see below) |
| 2 | usage error | run `jsonfmt <command> --help` |
| 3 | I/O error | check the path, permissions, free space; add `--force` to replace an existing output |
| 4 | conversion error | the JSON is valid but the target format cannot hold it; see the path in the message |
| 5 | limit exceeded | input > 64 MiB, nested deeper than 100 levels, or YAML aliases that expand too far |
| 6 | not an error | `diff`: the documents differ; `repair --check`: the input needs repairs (run `jsonfmt repair`) |

## Common errors

| Message | Cause | Fix |
|---|---|---|
| `invalid JSON at line L, column C: trailing comma` | `[1, 2,]` or `{"a":1,}` | remove the last comma |
| `unexpected end of input while parsing an object; the object opened at line L, column C is not closed` | the document stops early: missing `}`/`]`, a truncated download, or text pasted into the middle of another document | close the named bracket, or re-paste the whole document (the GUI toolbar **Paste (replace)** replaces the input) |
| `… the string starting at line L, column C is not terminated` | a missing closing `"`, often from an escaped `\"` at the end of a value with no real closing quote | add the closing quote |
| `… key must be a string` | unquoted or single-quoted keys (JSON5/JavaScript style) | use double quotes: `{"a": 1}` |
| `… expected value` | comments, `NaN`, `undefined`, `+1`, `.5` | JSON allows none of these; write `1`, `0.5` |
| `… invalid number` | leading zeros (`01`) | write `1` |
| `duplicate object key "id"` | the same key twice in one object | remove or rename one; jsonfmt refuses to guess which value wins |
| `input is empty; expected a JSON value` | empty file, or nothing piped in | check the producer command |
| `invalid text encoding: input looks like UTF-16` | saved by Notepad/PowerShell as "Unicode" | save as UTF-8 (see below) |
| `invalid text encoding: invalid UTF-8 at byte offset N` | Latin-1/Windows-1252 file | re-save as UTF-8 |
| `no input: give a FILE argument or pipe JSON …` | `jsonfmt format` typed alone in a terminal | pass a file, pipe data, or use `-` to type JSON |
| `output file '…' already exists` | overwrite protection | choose another name or add `--force` |
| `output file '…' is the input file` | `-o` points at the input | add `--force` (the replacement is atomic) |
| `cannot convert to CSV at $[0].address: nested object …` | CSV cells cannot hold objects/arrays | flatten first, or convert to YAML/XML |
| `cannot convert to CSV at $: … needs an array of objects` | top-level value is not tabular | wrap rows in an array of objects |
| `… starts with a formula character …` | `--csv-formula reject` found `=`, `+`, `-`, `@` | default `escape` prefixes `'`; use `off` only for non-spreadsheet consumers |
| `cannot convert to XML at $.x: character U+0001 …` | control characters XML 1.0 cannot store | use JSON/YAML, or remove the characters |
| `nesting depth exceeds the limit of 100` | very deep or hostile input | not configurable in v0.1.0 |
| `input is … which exceeds the 64 MiB size limit` | very large input | split the input; streaming is planned |
| `invalid JSON at line L, column 1: blank line; every JSON Lines record must be a JSON value` | an empty line inside JSON Lines input | remove the empty line (only a final newline may end the file) |
| `invalid CSV at line L, column 1: row N has 3 fields but the header has 2` | a ragged row (a missing or extra delimiter, or an unquoted delimiter inside a value) | fix the row, or quote the value: `"a, b"`; check `--csv-delimiter` |
| `invalid CSV … duplicate header "a" in columns 1 and 2` | two columns with the same name (JSON keys must be unique) | rename one, or use `--csv-header false` |
| `invalid YAML … the tag "!custom" is not supported` | an application-specific tag | remove the tag; only the YAML core tags are read |
| `invalid YAML … duplicate or colliding key "a"` | the same key twice, or keys such as `1` and `"1"` that become the same JSON key | rename one |
| `invalid YAML … more than one document (---)` | a multi-document stream | split the file and convert each document |
| `invalid YAML … infinity and NaN (.inf, .nan) have no JSON representation` | JSON has no such numbers | quote the value to keep it as text |
| `jsonfmt repair` fails with `invalid JSON at line L, column C: …` | a problem outside the four repairs (missing comma or colon, `undefined`, `NaN`, a duplicate key) | fix it at the reported position in the original; repair never guesses |
| `cannot apply patch: operation N ("/path"): …` | operation N (from 0) of the patch failed, for example `the path does not exist` or `test failed`; nothing was written | check the operation against the document; operations apply in order, so an earlier `remove` may have moved array indexes |
| `cannot apply patch: a JSON Patch must be an array of operations` | the patch is a single object, or a Merge Patch | wrap the operation in `[ ]`, or use `--merge` for a Merge Patch |
| `invalid JSON at line 1, column 1: blank line; every JSON Lines record …` on a file that looks empty | the file holds a line break or spaces but no record; only a 0-byte file is an empty dataset (0 records) | empty the file completely, or add the records |
| `nothing to redact: give at least one --key or --path` | `redact` without a rule | add `--key NAME` or `--path QUERY` |
| `--from csv can only be converted --to json …` | import and conversion combined in one step | convert to JSON, then pipe: `jsonfmt convert --to json a.csv \| jsonfmt convert --to yaml` |

## Encoding and shells

- **Windows PowerShell 5.1** sends ASCII to native programs by default, turning `é` into `?`.
  Fix it per session with `$OutputEncoding = [System.Text.UTF8Encoding]::new($false)`, or use
  PowerShell 7. `Out-File`/`>` in 5.1 writes UTF-16, which jsonfmt rejects with a clear message.
  Use `jsonfmt … -o file.json` instead of `>`.
- Output always uses LF line endings (CSV uses CRLF). Use `-o` when you need exact bytes on Windows.
- A UTF-8 BOM in input is accepted and not written back out.

## Permissions

- Exit code 3 with `permission denied`: you cannot read the input or write the destination
  directory. jsonfmt writes a temporary file **in the destination directory** and renames it, so
  that directory must be writable even when replacing an existing file.
- Read-only destination files on Windows cannot be replaced (`--force` does not override
  read-only). Clear the attribute first.

## Desktop app

| Symptom | Fix |
|---|---|
| Buttons are greyed out | the input is empty, or an operation/file load is running. Hover for the reason. |
| "Large file … read-only preview" | the file is > 2 MiB. Operations use the whole file; use New to edit something else. |
| Output shows "Preview only" | output > 1 MiB. Save output / Copy output contain everything. |
| Asked twice before replacing a file | the native dialog and the app both confirm (by design, see GUI.md) |
| Window does not start on Linux | needs a Wayland or X11 session plus GPU or software rendering. Run `jsonfmt-gui` in a terminal to see the error. |

## Installation

Release builds are **not code-signed (Windows) or notarized (macOS)**, so the operating system
warns before the first launch. Always **verify the download first** (next item); only then
allow the program, and only that one program. Never turn off SmartScreen or Gatekeeper as a
whole (for example with `spctl --master-disable`).

- **Verify a download:** download `SHA256SUMS` from the same release page, then
  `sha256sum --check --ignore-missing SHA256SUMS` (Linux),
  `shasum -a 256 --check --ignore-missing SHA256SUMS` (macOS), or on Windows
  `(Get-FileHash <file> -Algorithm SHA256).Hash.ToLower()` and compare with the line for that
  file. A matching checksum proves the file is intact. To also prove it was built by this
  repository's release workflow, run
  `gh attestation verify <file> --repo ZuhaibSohail163/jsonfmt` (needs the
  [GitHub CLI](https://cli.github.com)); it must report a verified attestation from
  `.github/workflows/release.yml`.
- **Verify the signature (from v0.2.1):** `SHA256SUMS.sig` is a signature of `SHA256SUMS` made
  with the JSON Formatter release key. With the public key from this repository
  (`packaging/release-signing/jsonfmt-release-signing.pub.pem`),
  `openssl dgst -sha256 -verify jsonfmt-release-signing.pub.pem -signature SHA256SUMS.sig SHA256SUMS`
  must print `Verified OK`. The installation scripts ([INSTALL.md](INSTALL.md)) do this, and
  the checksum check, for you.
- **macOS: "JSON Formatter is damaged and can't be opened" (v0.2.0):** the v0.2.0 app has no
  code signature over the whole bundle, so macOS reports a downloaded copy as damaged instead
  of offering *Open Anyway*. Verify the `.dmg` against `SHA256SUMS` first, copy the app to
  *Applications*, then remove the quarantine mark from that one app only:
  `xattr -dr com.apple.quarantine "/Applications/JSON Formatter.app"`. From v0.2.1 the app has
  an ad-hoc signature and this message should not appear; use the installation script or the
  *Open Anyway* steps below. Never disable Gatekeeper as a whole.
- **Installation script errors:** "is not signed with the JSON Formatter release key" or
  "does not match the signed SHA256SUMS" means a download failed or was changed. Nothing was
  installed; try again later, and report it if it persists. "was not installed by this script"
  means a `jsonfmt` from another source (Homebrew, `.deb`, a manual copy) is in the way: remove
  it or use `--bin-dir`. "run with --uninstall first" appears when you switch between the app
  and `--cli-only`. Details: [INSTALL.md](INSTALL.md).
- **Windows "Windows protected your PC" (SmartScreen):** shown for the installer, and for
  programs from a downloaded `.zip`. Click *More info → Run anyway* only if the checksum
  matched. Browsers may also say the file "isn't commonly downloaded"; choose *Keep* only after
  the same check.
- **macOS blocks the desktop app** (a message such as "Apple could not verify "SyntaxDesk"
  is free of malware", or "cannot be opened because the developer cannot be verified" on older
  versions): since macOS 15, Control-click → *Open* no longer bypasses this check. These steps
  work on every supported version (macOS 11 and later). After verifying the checksum:
  1. Copy *SyntaxDesk* (v0.2.x: *JSON Formatter*) from the disk image to *Applications* and open it once; close the
     message when macOS blocks it (do not choose *Move to Trash*).
  2. Open *System Settings → Privacy & Security* (macOS 12 and earlier: *System Preferences →
     Security & Privacy → General*), scroll to *Security*, and click *Open Anyway* next to the
     message about *SyntaxDesk* (the button appears for about an hour after the blocked
     attempt).
  3. Confirm with your login password, then click *Open*. macOS remembers this exception.
- **macOS: the CLI from the `.tar.gz` archive is blocked:** a browser marks the downloaded
  archive, and extracting it in Finder passes that mark on to `jsonfmt`. Either allow it as
  above (run `./jsonfmt --version` once, then *Open Anyway*), or remove the mark from that one
  verified file only: `xattr -d com.apple.quarantine ./jsonfmt`. Archives downloaded with
  `curl` or extracted with `tar -xzf` in Terminal are not marked, so this step is not needed
  there; verify the checksum either way. (The quarantine attribute is how macOS records that a
  file was downloaded; removing it from a single file you have verified is equivalent to
  *Open Anyway* for that file and changes no system setting.)
- **Linux:** the `.deb` and archives are not GPG-signed; `sudo apt install ./<file>.deb`
  installs a local file without a signature check, so verify the checksum first.
- **Linux: `jsonfmt-gui` exits at start with "Library libxkbcommon-x11.so could not be
  loaded"** (or another missing `libX…` library): the desktop app loads the X11 keyboard and
  window libraries when it starts. Desktop installations include them; on a minimal system
  install them with `sudo apt install libx11-6 libx11-xcb1 libxcursor1 libxi6 libxcb1
  libxkbcommon0 libxkbcommon-x11-0 libwayland-client0` (Fedora: `sudo dnf install libX11
  libX11-xcb libXcursor libXi libxcb libxkbcommon libxkbcommon-x11 libwayland-client`). From
  0.2.1 the `.deb` declares them, so `apt` installs them with the package, and `install.sh`
  lists any that are missing before it installs. The `jsonfmt` CLI does not need them.
- **`jsonfmt` not found after installing on Windows:** open a *new* terminal; already-open
  terminals keep their old PATH. Check with `Get-Command jsonfmt`. The entry is
  `%LOCALAPPDATA%\SyntaxDesk` (v0.2.x: `%LOCALAPPDATA%\JSON Formatter`) in your *user* PATH.
- **After upgrading from JSON Formatter, `jsonfmt --version` still shows 0.2.x** (Windows): the
  installer could not remove the old installation and said so. Close JSON Formatter, uninstall
  it in *Settings → Apps*, or delete `%LOCALAPPDATA%\JSON Formatter` and its PATH entry if it is
  no longer listed ([packaging/nsis/README.md](../packaging/nsis/README.md#downgrade-and-recovery)).
- **Two "JSON Formatter"/"SyntaxDesk" entries in Installed apps:** an installation in a
  folder other than `%LOCALAPPDATA%\JSON Formatter` is not removed automatically, and installing
  v0.2.x after SyntaxDesk installs it side by side. Uninstall the one you do not need.
- **Taskbar pin does not start the app after the upgrade:** the pin pointed to the removed
  JSON Formatter folder. Unpin it and pin SyntaxDesk from the Start menu.
- **`jsonfmt` not found after the macOS `.dmg`:** the dmg does not touch PATH. Use the
  installation script (links it into `~/.local/bin`), the Homebrew formula, or link it as
  described in [CLI.md §5](CLI.md#5-install-locations-and-path).
- **`jsonfmt` not found after the installation script (macOS, Linux):** the script installs
  into `~/.local/bin` and prints the line to add if that folder is not on your `PATH`, for
  example `export PATH="$HOME/.local/bin:$PATH"` in `~/.zshrc` or `~/.bashrc`; open a new
  terminal afterwards.
- **Uninstall:** installed with a script: `sh install.sh --uninstall` or
  `.\install.ps1 -Uninstall` ([INSTALL.md](INSTALL.md#uninstall)). Windows: *Settings → Apps → SyntaxDesk → Uninstall* (v0.2.x: *JSON Formatter*; also
  removes the PATH entry). Debian/Ubuntu: `sudo apt remove json-formatter` (the package name
  of every release, also for SyntaxDesk). macOS: delete the app (and the symlink,
  if you made one).

## Update checks

`jsonfmt update` and *Help → Check for updates…* contact GitHub only when you ask. CLI
failures exit with status 3; the GUI shows the message in the dialog with *Try again*.

| Message | Cause and fix |
|---|---|
| `could not connect to the update server (…)` | No network, DNS failure or a firewall. Check the connection; behind a proxy, set `HTTPS_PROXY` (and `NO_PROXY`). |
| `the update check timed out` | No answer within 10 seconds (slow or filtered network). Try again later. |
| `GitHub's request limit for this network was reached` | GitHub allows 60 anonymous API requests per hour per IP address; shared networks can exhaust it. Wait an hour, or check the [releases page](https://github.com/ZuhaibSohail163/jsonfmt/releases) in a browser. |
| `invalid peer certificate: …` (or `secure connection failed: …`) | The server certificate was rejected (unknown issuer, expired, wrong name). jsonfmt trusts the Mozilla root certificates built into the program, not the system store, so proxies that intercept HTTPS with their own certificate are not supported. Check the releases page in a browser instead. |
| `the release list was not found (HTTP 404)` | The repository is not publicly visible (private or moved). |
| `the release list could not be read` | Something other than GitHub's release list answered, such as a captive portal or login page. Sign in to the network and try again. |
| `No release has been published yet.` | Not an error: there is no release on the chosen channel. Use `--pre` / *Include pre-releases* for release candidates. |
| "… is not part of this release" / "no release build for this system" | The release lacks the file for your platform or installation type (for example ARM64 Linux, which has no builds). Use the release page. |

jsonfmt never installs updates itself; follow the printed steps. If the installation type looks
wrong (for example "development build"), the program was started from a Cargo `target/` folder.

## Reporting a bug

Include the output of `jsonfmt --version`, your OS, the exact command, the full stderr line(s)
and the exit code (`echo $?` / `$LASTEXITCODE`). Exit code 101 means jsonfmt crashed. That is
always a bug; please report it with a minimal input.
