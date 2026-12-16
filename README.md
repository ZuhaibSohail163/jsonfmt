# SyntaxDesk (`jsonfmt`)

Format, minify, validate and convert JSON with a **desktop app** or a **headless command-line
tool**. The desktop app is called **SyntaxDesk** from v0.3.0; releases up to v0.2.x were
published as *JSON Formatter*. The commands `jsonfmt` and `jsonfmt-gui` keep their names. Both are written in Rust and share one engine, so they always give the same results.

| | Desktop app | Command line |
|---|---|---|
| Command | `jsonfmt-gui [FILE]` | `jsonfmt <format\|minify\|validate\|convert\|query\|diff> …` |
| Built with | [iced](https://iced.rs) 0.14 | [clap](https://docs.rs/clap) 4 |
| Needs a display | yes | **no**: works over SSH, in containers and in CI |
| Docs | [docs/GUI.md](docs/GUI.md) | [docs/CLI.md](docs/CLI.md) |

**Latest release: [v0.2.1](https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v0.2.1)**
(2026-12-06), a packaging release with signed checksums and installation scripts. The first
public release, with the first pre-built packages, was
[v0.2.0](https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v0.2.0) (2026-12-05; earlier
versions were source-only). Changes are listed in [CHANGELOG.md](CHANGELOG.md).

## Features

- **Format**: pretty-print with 1–16 spaces or tabs, optional recursive key sorting.
- **Minify**: strip all insignificant whitespace.
- **Validate**: clear errors with line and column, e.g.
  `invalid JSON at line 3, column 1: trailing comma`, or for incomplete input
  `… the object opened at line 1, column 1 is not closed`.
- **Convert**: JSON → XML, CSV (with spreadsheet formula-injection protection), YAML or JSON
  Lines, and JSON Lines, CSV or YAML → JSON (strict: ambiguous input is an error, not a guess).
- **Generate types**: TypeScript declarations, a JSON Schema (draft 2020-12), C# records
  (System.Text.Json), Python `TypedDict`s or Rust serde structs inferred from a sample document.
- **JSON Lines / NDJSON**: validate and minify record by record, with errors on the right line.
- **Query**: RFC 9535 JSONPath, e.g. `$.store.book[?@.price < 10].title`.
- **Diff**: structural comparison of two documents (formatting and member order ignored), as
  readable text or RFC 6902 JSON Patch.
- **Repair**: fixes trailing commas, comments, single quotes and unquoted keys, lists every
  repair by line and column, and never guesses beyond that. Valid JSON comes back unchanged.
- **Patch**: apply an RFC 6902 JSON Patch (atomic) or an RFC 7396 Merge Patch.
- **Redact**: replace values by key name or JSONPath with `[REDACTED]`; only the count is
  reported, never the values.
- **Find and Replace** in the desktop app's input editor (Cmd/Ctrl+F, Ctrl+H or Cmd+Option+F).
- **Tree view and syntax highlighting** (desktop app): a read-only expandable tree that stays
  fast on large documents, and colored JSON in the light and dark themes.
- **Faithful**: numbers keep every digit (no float rounding), input key order is kept, and
  duplicate keys are reported instead of silently dropped.
- **Safe files**: atomic writes, no overwrite without confirmation or `--force`, bounded memory
  for huge or hostile input (64 MiB / nesting depth 100).
- **Update check**: `jsonfmt update --check` or *Help → Check for updates…* compares your
  version with the newest GitHub release and shows the matching download and steps. It runs
  only when you ask, and never downloads or installs anything by itself.
- **Private**: works offline. The only network request is the update check you start; no
  telemetry, and documents never leave your computer ([docs/PRIVACY.md](docs/PRIVACY.md)).

Exact behavior, including every conversion rule and lossy case, is specified in
[docs/SPEC.md](docs/SPEC.md).

## Supported platforms

| Platform | Minimum | Rust target | Desktop app + CLI | CLI only |
|---|---|---|---|---|
| Windows x64 | Windows 10 | `x86_64-pc-windows-msvc` | installer, portable `.zip` | `.zip` |
| Linux x86_64 | glibc 2.35 (e.g. Ubuntu 22.04, Debian 12) | `x86_64-unknown-linux-gnu` | `.deb`, portable `.tar.gz` | `.tar.gz` |
| macOS Apple Silicon | macOS 11 | `aarch64-apple-darwin` | `.dmg` | `.tar.gz` |
| macOS Intel | macOS 11 | `x86_64-apple-darwin` | `.dmg` | `.tar.gz` |

Each package is built and tested on a native GitHub-hosted runner for its platform. Other
platforms (ARM Linux or Windows, Linux without glibc) can build from source.

## Installation

### With the installation script (from v0.2.1)

The scripts install the desktop app and the `jsonfmt` command for your user account (no
administrator rights), or only the command with `--cli-only` / `-CliOnly`. They check the
release signature and the SHA-256 before installing anything. Download and read the script
first:

```sh
# macOS, Linux
curl -fsSLO https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.sh
less install.sh && sh install.sh
```

```powershell
# Windows (PowerShell)
Invoke-WebRequest https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.ps1 -OutFile install.ps1
notepad install.ps1; powershell -ExecutionPolicy Bypass -File .\install.ps1
```

[docs/INSTALL.md](docs/INSTALL.md) covers the one-step forms, unattended installs, upgrades,
uninstalling, macOS quarantine handling and how to verify downloads by hand. The scripts can
install v0.2.1 and later only; v0.2.0 has no signed checksums.

### Manual download

Download the package for your platform from the
[v0.2.1 release page](https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v0.2.1) (newer
versions: [latest release](https://github.com/ZuhaibSohail163/jsonfmt/releases/latest)),
together with [`SHA256SUMS`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/SHA256SUMS)
and its signature [`SHA256SUMS.sig`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/SHA256SUMS.sig).
Direct v0.2.1 downloads:

| Platform | Desktop app + CLI | CLI only |
|---|---|---|
| Windows 10/11 x64 | [installer (`setup.exe`)](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-0.2.1-win-x64-setup.exe) · [portable `.zip`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-0.2.1-win-x64-portable.zip) | [`.zip`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-cli-0.2.1-win-x64.zip) |
| Linux x86_64 | [`.deb`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-0.2.1-linux-x64.deb) · [portable `.tar.gz`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-0.2.1-linux-x64-portable.tar.gz) | [`.tar.gz`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-cli-0.2.1-linux-x64.tar.gz) |
| macOS Apple Silicon | [`.dmg`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-0.2.1-osx-arm64.dmg) | [`.tar.gz`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-cli-0.2.1-osx-arm64.tar.gz) |
| macOS Intel | [`.dmg`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-0.2.1-osx-x64.dmg) | [`.tar.gz`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/jsonfmt-cli-0.2.1-osx-x64.tar.gz) |

[`manifest.json`](https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.2.1/manifest.json)
lists every file with its size and SHA-256. v0.2.1 is published as *JSON Formatter*: its
packages install "JSON Formatter", which the SyntaxDesk installer replaces from v0.3.0. Since
v0.2.1 file names are
`jsonfmt-<version>-<platform>…` (desktop app, always with the CLI included) and
`jsonfmt-cli-<version>-<platform>…` (CLI only), with the platform `win-x64`, `linux-x64`,
`osx-arm64` or `osx-x64`; v0.2.0 used the target triple instead (`jsonfmt-gui-0.2.0-x86_64-pc-windows-msvc…`).
See [BUILD.md](BUILD.md#release-assets).

**1. Verify the download** before opening it:

```bash
sha256sum --check --ignore-missing SHA256SUMS        # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS    # macOS
```

```powershell
(Get-FileHash .\<file> -Algorithm SHA256).Hash.ToLower()   # Windows: compare with SHA256SUMS
```

From v0.2.1, check first that `SHA256SUMS` itself is genuine: its signature `SHA256SUMS.sig`
must verify with the public key **from this repository**
([`packaging/release-signing/`](packaging/release-signing/); `openssl dgst -sha256 -verify
jsonfmt-release-signing.pub.pem -signature SHA256SUMS.sig SHA256SUMS` prints `Verified OK`).
A matching checksum shows the file is intact. To check that it was built from this repository
by the release workflow, verify its signed build provenance with the
[GitHub CLI](https://cli.github.com):
`gh attestation verify <file> --repo ZuhaibSohail163/jsonfmt`.

**2. Install.**

| Platform | Desktop app + CLI | CLI only |
|---|---|---|
| Windows | Run `…-win-x64-setup.exe` (v0.2.0: `…-x86_64-pc-windows-msvc-setup.exe`): a per-user install (no administrator rights) to `%LOCALAPPDATA%\SyntaxDesk` (v0.2.x: `%LOCALAPPDATA%\JSON Formatter`, which the SyntaxDesk installer replaces) with a Start-menu entry; it adds `jsonfmt` to your user PATH (open a new terminal). Or extract `…-portable.zip` and run `jsonfmt-gui.exe`; `jsonfmt.exe` is in the same folder. | Extract `jsonfmt-cli-…-win-x64.zip` and put `jsonfmt.exe` on your PATH. |
| Linux | `sudo apt install ./jsonfmt-<version>-linux-x64.deb` (v0.2.0: `jsonfmt-gui-0.2.0-x86_64-unknown-linux-gnu.deb`) installs `/usr/bin/jsonfmt-gui` (with a desktop entry) and `/usr/bin/jsonfmt`. Or extract `…-portable.tar.gz` and run `./jsonfmt-gui` (needs an X11 or Wayland desktop). | `tar -xzf jsonfmt-cli-<version>-linux-x64.tar.gz` and copy `jsonfmt` to e.g. `~/.local/bin`. Needs no display or GUI libraries. |
| macOS | Open `…-osx-arm64.dmg` (Apple Silicon) or `…-osx-x64.dmg` (Intel; v0.2.0: `…-aarch64-apple-darwin.dmg` / `…-x86_64-apple-darwin.dmg`) and drag *SyntaxDesk* to *Applications* (v0.2.x: *JSON Formatter*). The CLI is inside the app; to use it from a terminal: `ln -s "/Applications/SyntaxDesk.app/Contents/MacOS/jsonfmt" /usr/local/bin/jsonfmt`. | `tar -xzf jsonfmt-cli-<version>-osx-arm64.tar.gz` (Intel: `osx-x64`) and copy `jsonfmt` to a directory on your PATH. |

**3. First launch.** The packages are not yet code-signed (Windows) or notarized (macOS), so
Windows SmartScreen and macOS Gatekeeper warn on first launch. On macOS 15 and later,
Control-click → *Open* no longer works: open the app once, then use *System Settings → Privacy &
Security → Open Anyway*. Only do this for a file whose checksum you verified, and never turn
these protections off globally. Step-by-step instructions for every platform, including the CLI:
[TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md#installation).

**Uninstall:** installed with a script: `sh install.sh --uninstall` / `.\install.ps1 -Uninstall`
([docs/INSTALL.md](docs/INSTALL.md#uninstall)). Windows: *Settings → Apps → SyntaxDesk* (v0.2.x: *JSON Formatter*). Linux: `sudo apt remove json-formatter` (the package name of every release).
macOS: move the app to the Trash (and delete the symlink, if you made one). Portable and CLI
archives: delete the extracted files.

**Updates:** run `jsonfmt update --check` or choose *Help → Check for updates…* in the app. It
asks GitHub for the newest release only when you request it. The CLI shows the download that
fits your installation, its SHA-256 and the steps; the app shows the installed and latest
versions, a link to the release page, and the update command or steps for your installation. Nothing is downloaded or installed automatically;
install the new version the same way as above ([CLI.md](docs/CLI.md),
[PRIVACY.md](docs/PRIVACY.md)).

Homebrew and WinGet packages are prepared ([packaging/](packaging/)) but not yet published.

## Build from source

Requires Rust 1.92+ via [rustup](https://rustup.rs). On Linux the GUI also needs the X11/Wayland
development packages listed in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#1-toolchain-setup); the
CLI does not.

```bash
git clone https://github.com/ZuhaibSohail163/jsonfmt && cd jsonfmt
cargo run-gui                                   # desktop app
cargo run-gui -- fixtures/valid/people.json     # …with a file
cargo run-cli --help                            # CLI (everything after run-cli goes to jsonfmt)
cargo build --workspace --release --locked      # target/release/jsonfmt and jsonfmt-gui
```

### CLI examples

```bash
jsonfmt format data.json                        # pretty-print to stdout
cat data.json | jsonfmt minify > data.min.json  # stdin → stdout
jsonfmt validate *.json && echo "all valid"     # exit status 0 = valid
jsonfmt convert --to csv users.json -o users.csv
jsonfmt convert --to yaml --sort-keys config.json
jsonfmt convert --to typescript sample.json -o types.ts
jsonfmt query '$.items[*].id' data.json
jsonfmt diff old.json new.json                  # exit 0 = equal, 6 = different
jsonfmt repair almost.json > fixed.json         # repairs listed on stderr
jsonfmt patch doc.json changes.patch.json       # RFC 6902; --merge for RFC 7396
jsonfmt redact -k password -k token data.json   # prints only a count to stderr
jsonfmt convert --to json events.jsonl          # also .csv, .yaml
jsonfmt update --check                          # newer release? (contacts GitHub)
```

Exit codes: `0` ok · `1` invalid JSON · `2` usage · `3` I/O · `4` conversion · `5` limit ·
`6` documents differ (`diff`) or repairs needed (`repair --check`).
PowerShell examples, every option, and install locations are in [docs/CLI.md](docs/CLI.md);
error messages are explained in [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md).

### Desktop app

Paste, type or open JSON on the left, and pick an action from the toolbar (or press
Cmd/Ctrl+Shift+F/M/L/E). The result appears on the right; save or copy it from there. Work
runs off the UI thread, unsaved edits are protected, and large files open in a read-only
preview. See [docs/GUI.md](docs/GUI.md).

## Development

| Task | Command | Long form |
|---|---|---|
| Run the desktop app | `cargo run-gui` | `cargo run -p jsonfmt-gui` |
| Run the CLI | `cargo run-cli --help` | `cargo run -p jsonfmt-cli -- --help` |
| Format code | `cargo fmt --all` | |
| Check formatting | `cargo fmt-check` | `cargo fmt --all -- --check` |
| Lint | `cargo lint` | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Test | `cargo test-all` | `cargo test --workspace --locked` |
| Build | `cargo build-all` | `cargo build --workspace --locked` |
| All local checks | `scripts/check.sh` · `pwsh scripts/check.ps1` | fmt check → lint → test → build, stops at the first failure |

The short forms are Cargo aliases from [`.cargo/config.toml`](.cargo/config.toml). The Cargo
package `jsonfmt-cli` builds the executable `jsonfmt`; `jsonfmt-gui` builds `jsonfmt-gui`.
Testing, coverage and extension how-tos are in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Architecture

A Cargo workspace with one shared engine and two independent front ends:

```mermaid
flowchart LR
    CLI["jsonfmt-cli<br/>(bin: jsonfmt, clap)"] --> CORE
    GUI["jsonfmt-gui<br/>(bin: jsonfmt-gui, iced)"] --> CORE
    subgraph CORE["jsonfmt-core"]
        direction TB
        INF[infrastructure] --> APP[application] --> DOM[domain]
        INF --> DOM
    end
```

`jsonfmt-core` holds all JSON behavior (domain rules, use cases, serde_json and filesystem
adapters) and depends on neither iced nor clap. The CLI links no GUI library. These boundaries
are enforced by tests ([architecture.rs](crates/jsonfmt-core/tests/architecture.rs)). Details:
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and the
[architecture decision records](docs/architecture/decisions/).

## Repository structure

```
crates/jsonfmt-core/   shared engine: domain/, application/, infrastructure/ (+ tests/)
crates/jsonfmt-cli/    `jsonfmt` headless CLI (+ black-box tests in tests/)
crates/jsonfmt-gui/    `jsonfmt-gui` desktop app (state machine tests in src/app/tests.rs)
fixtures/              shared byte-exact test inputs and golden outputs (see fixtures/README.md)
docs/                  specification, guides, architecture, ADRs, testing, release process
scripts/               local quality gate, smoke tests, packaging and checksum helpers
packaging/             Homebrew formula/cask and WinGet manifest templates
assets/icons/          application icons
.github/workflows/     CI, release and packaging pipelines
```

## Documentation

| Topic | Document |
|---|---|
| Installation scripts, upgrade, uninstall, verifying downloads | [docs/INSTALL.md](docs/INSTALL.md) |
| Behavior contract (formats, numbers, limits, errors) | [docs/SPEC.md](docs/SPEC.md) |
| CLI reference | [docs/CLI.md](docs/CLI.md) |
| Desktop app | [docs/GUI.md](docs/GUI.md) |
| Architecture, ADRs | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [docs/architecture/](docs/architecture/) |
| Changes per version | [CHANGELOG.md](CHANGELOG.md) |
| Development workflow and extension guide | [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) |
| Testing and coverage | [docs/TESTING.md](docs/TESTING.md) |
| Building, packaging, releasing | [BUILD.md](BUILD.md), [docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md) |
| Performance | [docs/BENCHMARKS.md](docs/BENCHMARKS.md) |
| Troubleshooting, privacy | [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md), [docs/PRIVACY.md](docs/PRIVACY.md) |
| Task status | [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md) |
| Rules for AI-assisted development | [CLAUDE.md](CLAUDE.md) |

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) (branches, commit messages, tests, pull requests) and
run `scripts/check.sh` or `pwsh scripts/check.ps1` before opening a pull request.

## License

MIT, see [LICENSE](LICENSE). Third-party licenses are listed in `THIRD-PARTY-NOTICES.html`,
which is generated with `cargo about` and shipped in every release package ([BUILD.md](BUILD.md)).
