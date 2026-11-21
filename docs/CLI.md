# `jsonfmt` command-line interface

`jsonfmt` is the headless half of JSON Formatter. It never opens a window and needs no display
server, so it works in terminals, scripts, SSH sessions, containers and CI runners. It uses
exactly the same engine as the desktop app, so the same input and options give the same bytes.

- Quickstart: [§1](#1-quickstart)
- Commands and options: [§2](#2-commands-and-options)
- Exit codes: [§3](#3-exit-codes)
- Streams, files and overwrite safety: [§4](#4-streams-files-and-overwrite-safety)
- Install locations and PATH: [§5](#5-install-locations-and-path)
- Errors and troubleshooting: [TROUBLESHOOTING.md](TROUBLESHOOTING.md)
- Exact conversion rules: [SPEC.md](SPEC.md)

## 1. Quickstart

The examples use `fixtures/valid/people.json` from this repository. Every command below was
run on Windows 11 with Git Bash and with PowerShell 7 / Windows PowerShell 5.1 (see
[TESTING.md](TESTING.md#documentation-examples)). The macOS/Linux shell syntax is the same as Bash.

### Bash / zsh (Linux, macOS, Git Bash)

```bash
# Pretty-print a file (2-space indent by default)
jsonfmt format fixtures/valid/people.json

# Pipe in, pipe out
curl -s https://example.com/data.json | jsonfmt format --indent 4 --sort-keys
cat fixtures/valid/people.json | jsonfmt minify > people.min.json

# Validate one or many files (exit status 0 = all valid)
jsonfmt validate fixtures/valid/*.json && echo "all valid"
jsonfmt validate -q config.json || echo "config.json is broken"

# Convert
jsonfmt convert --to csv fixtures/valid/people.json -o people.csv
jsonfmt convert --to xml fixtures/valid/config.json
jsonfmt convert --to yaml --sort-keys fixtures/valid/config.json > config.yaml

# Use exit codes in scripts
if ! jsonfmt validate -q "$f" 2>err.txt; then
  echo "invalid: $(cat err.txt)"
fi

# Re-format a file in place (atomic; --force is required to replace it)
jsonfmt format data.json -o data.json --force
```

### PowerShell (Windows)

```powershell
jsonfmt format fixtures\valid\people.json
Get-Content fixtures\valid\people.json -Raw | jsonfmt minify
jsonfmt convert --to csv fixtures\valid\people.json -o people.csv
jsonfmt validate -q fixtures\valid\config.json; if ($LASTEXITCODE -ne 0) { "invalid" }

# Windows PowerShell 5.1 only: send UTF-8 to native commands, otherwise
# non-ASCII characters arrive as '?'. PowerShell 7+ already does this.
$OutputEncoding = [System.Text.UTF8Encoding]::new($false)
```

### GitHub Actions

```yaml
- name: Validate JSON files
  run: jsonfmt validate -q config/*.json
```

## 2. Commands and options

```
jsonfmt <COMMAND> [OPTIONS] [FILE]
```

`FILE` omitted or `-` reads standard input. If standard input is an interactive terminal and no
`FILE` is given, `jsonfmt` exits with a usage error rather than waiting silently. Use `-` to
type JSON by hand (end with Ctrl+D, or Ctrl+Z then Enter on Windows).

| Command | Purpose | Options |
|---|---|---|
| `format` | pretty-print | `-i, --indent <N\|tab>` (1–16, default 2), `-s, --sort-keys`, `-o, --output FILE`, `-f, --force` |
| `minify` | remove whitespace | `-s, --sort-keys`, `-o`, `-f` |
| `validate` | check syntax; accepts **many files** | `-q, --quiet` |
| `convert` | to another format | `-t, --to <xml\|csv\|yaml>` (required; `yml` accepted), `-i, --indent` (XML/YAML only), `-s, --sort-keys`, `--csv-formula <escape\|reject\|off>` (CSV only, default `escape`), `-o`, `-f` |

Global: `-h, --help` (also per command, e.g. `jsonfmt convert --help`), `-V, --version`.

Rejected combinations (exit 2): `--indent` with `--to csv`, and `--csv-formula` with a non-CSV
target. Both would silently do nothing. `minify` has no `--indent`.

Validation output goes to **stderr**: `FILE: valid JSON (object)` per valid file (suppressed by
`-q`), and an error line per invalid file. Nothing is printed to stdout.

## 3. Exit codes

These values are a stable contract within a major version (`ErrorCategory::exit_code`).

| Code | Meaning | Examples |
|---|---|---|
| 0 | success | |
| 1 | invalid input | syntax error, duplicate key, empty input, UTF-16 or invalid UTF-8 |
| 2 | usage error | unknown command/flag, bad `--indent`, `--to toml`, incompatible options, two inputs to `format`, no input with a terminal stdin |
| 3 | I/O error | input missing or unreadable, input is a directory, output directory missing or unwritable, **output exists without `--force`** |
| 4 | conversion error | CSV from nested data, XML with U+0001, CSV formula with `--csv-formula reject` |
| 5 | limit exceeded | input > 64 MiB, nesting > 100 levels |

Diagnostic format (stderr, one line, safe to log because document content is not included):

```
jsonfmt: error: data.json: invalid JSON at line 1, column 17: trailing comma
jsonfmt: error: <stdin>: duplicate object key "id" at line 3, column 6 (duplicate keys are rejected to avoid silent data loss)
jsonfmt: error: output file 'out.json' already exists and overwriting was not permitted
hint: pass --force to replace it
```

`validate` with several files processes all of them and exits with the code of the **first**
failing file.

## 4. Streams, files and overwrite safety

- **stdout carries only result bytes**, followed by one trailing newline. Logs, progress and
  errors go to stderr only. On any error, stdout is empty.
- Output bytes are UTF-8 with LF line endings on every OS. The only exception is CSV, which
  uses CRLF per RFC 4180. Windows consoles display UTF-8 correctly; redirect to a file for
  exact bytes.
- If the reader of stdout goes away (`jsonfmt format big.json | head`), `jsonfmt` stops
  quietly with exit 0.
- `-o FILE` writes atomically (temp file plus rename): an interrupted or failed run never
  leaves a truncated file, and an existing file is untouched when processing fails.
- **Overwrite protection:** `-o` refuses to replace an existing file unless `--force`
  (exit 3). Using the input file as `-o` requires `--force` (exit 2 otherwise).

### Batch and overwrite policy

(Task 1092)

- `format`, `minify` and `convert` take **exactly one** input. Passing two is a usage error
  (exit 2). There is no implicit batch write mode, so `-o` can never be combined with multiple
  inputs and output names never need to be invented.
- `validate` takes any number of files because it writes nothing.
- To transform many files, loop in the shell. Output names stay explicit:

  ```bash
  for f in in/*.json; do jsonfmt format "$f" -o "out/$(basename "$f")" || exit; done
  ```
  ```powershell
  Get-ChildItem in\*.json | ForEach-Object { jsonfmt format $_.FullName -o "out\$($_.Name)"; if ($LASTEXITCODE) { break } }
  ```

- Concurrent `jsonfmt` processes are independent; there is no shared state or lock.

## 5. Install locations and PATH

(Task 1084) Every desktop package also contains the CLI. Standalone CLI archives are provided
for servers and CI.

| Install method | GUI launcher | CLI `jsonfmt` location | On PATH? |
|---|---|---|---|
| Windows installer (`…-setup.exe`, per-user) | Start menu "JSON Formatter" → `%LOCALAPPDATA%\JSON Formatter\jsonfmt-gui.exe` | `%LOCALAPPDATA%\JSON Formatter\jsonfmt.exe` | yes: the installer adds the folder to the **user** PATH; new terminals pick it up without sign-out. The uninstaller removes it. |
| WinGet (planned, Task 1051) | same as installer | same | yes |
| macOS `.dmg` | drag *JSON Formatter.app* to Applications | `/Applications/JSON Formatter.app/Contents/MacOS/jsonfmt` | no: add a symlink, e.g. `ln -s "/Applications/JSON Formatter.app/Contents/MacOS/jsonfmt" /usr/local/bin/jsonfmt` |
| Homebrew (planned, Task 1049) | cask `jsonfmt-gui` | formula `jsonfmt` → `$(brew --prefix)/bin/jsonfmt` | yes |
| Linux `.deb` | desktop entry "JSON Formatter" → `/usr/bin/jsonfmt-gui` | `/usr/bin/jsonfmt` | yes |
| Linux AppImage | run the AppImage | not exposed: use the CLI archive | – |
| CLI archive (`jsonfmt-cli-<ver>-<target>.tar.gz` / `.zip`) | – | wherever you extract it | add it yourself (e.g. `~/.local/bin`) |

The executable bit is set in `.tar.gz` archives and `.deb`/`.app` packages. Shell completion is
not provided in v0.1.0.

`jsonfmt-gui FILE` opens FILE in the desktop window. The GUI never runs headless commands; for
example, `jsonfmt-gui format x.json` prints a pointer to `jsonfmt` and exits with code 2.
