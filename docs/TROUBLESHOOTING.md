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
| 5 | limit exceeded | input > 64 MiB or nested deeper than 100 levels |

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

- **Windows "Windows protected your PC" (SmartScreen):** builds are not code-signed yet. Click
  *More info → Run anyway* only if the SHA-256 matches `SHA256SUMS` from the release.
- **macOS "cannot be opened because the developer cannot be verified":** builds are not
  notarized yet. Verify the checksum, then right-click the app → *Open*, or run
  `xattr -d com.apple.quarantine "/Applications/JSON Formatter.app"`.
- **`jsonfmt` not found after installing on Windows:** open a *new* terminal; already-open
  terminals keep their old PATH. Check with `Get-Command jsonfmt`. The entry is
  `%LOCALAPPDATA%\JSON Formatter` in your *user* PATH.
- **`jsonfmt` not found after the macOS `.dmg`:** the dmg does not touch PATH. Use the Homebrew
  formula, or link it as described in [CLI.md §5](CLI.md#5-install-locations-and-path).
- **Uninstall:** Windows: *Settings → Apps → JSON Formatter → Uninstall* (also removes the PATH
  entry). Debian/Ubuntu: `sudo apt remove jsonfmt-gui`. macOS: delete the app (and the symlink,
  if you made one).

## Reporting a bug

Include the output of `jsonfmt --version`, your OS, the exact command, the full stderr line(s)
and the exit code (`echo $?` / `$LASTEXITCODE`). Exit code 101 means jsonfmt crashed. That is
always a bug; please report it with a minimal input.
