# JSON Formatter (`jsonfmt`)

Format, minify, validate and convert JSON with a **desktop app** or a **headless command-line
tool**. Both are written in Rust and share one engine, so they always give the same results.

| | Desktop app | Command line |
|---|---|---|
| Command | `jsonfmt-gui [FILE]` | `jsonfmt <format\|minify\|validate\|convert> …` |
| Needs a display | yes (iced) | **no**: works over SSH, in containers and in CI |
| Docs | [docs/GUI.md](docs/GUI.md) | [docs/CLI.md](docs/CLI.md) |

**Features**
- **Format**: pretty-print with 1–16 spaces or tabs, optional recursive key sorting.
- **Minify**: strip all insignificant whitespace.
- **Validate**: clear errors with line and column (`invalid JSON at line 3, column 1: trailing comma`).
- **Convert**: JSON → XML, CSV (with spreadsheet formula-injection protection) or YAML.
- **Faithful**: numbers keep every digit (no float rounding), input key order is kept, and
  duplicate keys are reported instead of silently dropped.
- **Safe files**: atomic writes, no overwrite without confirmation or `--force`, bounded memory
  for huge or hostile input.
- **Private**: 100% offline. No network access, no telemetry ([docs/PRIVACY.md](docs/PRIVACY.md)).

Exact behavior, including every conversion rule and lossy case, is specified in
[docs/SPEC.md](docs/SPEC.md).

## Quick start (CLI)

```bash
jsonfmt format data.json                      # pretty-print to stdout
cat data.json | jsonfmt minify > data.min.json
jsonfmt validate *.json && echo "all valid"   # exit status 0 = valid
jsonfmt convert --to csv users.json -o users.csv
jsonfmt convert --to yaml --sort-keys config.json
```

Exit codes: `0` ok · `1` invalid JSON · `2` usage · `3` I/O · `4` conversion · `5` limit.
See [docs/CLI.md](docs/CLI.md) for PowerShell examples, options and install locations, and
[docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md) when something goes wrong.

## Install

Release assets are published on the GitHub Releases page with `SHA256SUMS` and `manifest.json`.

| Platform | Desktop + CLI | CLI only |
|---|---|---|
| Windows 10/11 x64 | `jsonfmt-gui-<ver>-x86_64-pc-windows-msvc-setup.exe` (per-user; adds `jsonfmt` to PATH) | `jsonfmt-cli-<ver>-x86_64-pc-windows-msvc.zip` |
| macOS 11+ (Apple Silicon / Intel) | `jsonfmt-gui-<ver>-<arch>-apple-darwin.dmg` | `jsonfmt-cli-<ver>-<arch>-apple-darwin.tar.gz` |
| Linux x86_64 (glibc 2.35+) | `.deb` (installs `/usr/bin/jsonfmt` and `/usr/bin/jsonfmt-gui`) or `.AppImage` | `jsonfmt-cli-<ver>-x86_64-unknown-linux-gnu.tar.gz` |

Verify a download: `sha256sum --check --ignore-missing SHA256SUMS` (Linux/macOS: `shasum -a 256 -c`),
or on Windows compare against `(Get-FileHash FILE -Algorithm SHA256).Hash`.

Homebrew (`brew install zuhaibsohail163/jsonfmt/jsonfmt`, `brew install --cask zuhaibsohail163/jsonfmt/jsonfmt-gui`) and WinGet
(`winget install ZuhaibSohail.JSONFormatter`) are prepared but **not yet published**. See
[docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md).

> **Unsigned builds:** until code signing is set up, Windows SmartScreen and macOS Gatekeeper
> will warn on first launch. See [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md#installation).

## Build from source

Requires Rust 1.92+ (`rustup`). Linux also needs the X11/Wayland development packages listed in
[BUILD.md](BUILD.md).

```bash
cargo build --release --locked          # target/release/jsonfmt and jsonfmt-gui
cargo run -p jsonfmt-cli -- --help      # CLI
cargo run -p jsonfmt-gui                # desktop app
cargo test --workspace --locked         # all tests
```

## Project layout

```
crates/jsonfmt-core   shared engine: domain, ports, adapters, AppContext (no UI dependencies)
crates/jsonfmt-cli    `jsonfmt` headless CLI (clap)
crates/jsonfmt-gui    `jsonfmt-gui` desktop app (iced 0.14)
fixtures/             shared test inputs and golden outputs
scripts/              smoke tests, packaging and checksum helpers
assets/icons/         application icons (png, ico, icns)
docs/                 SPEC, CLI, GUI, ARCHITECTURE, TESTING, BENCHMARKS, RELEASE_CHECKLIST, …
packaging/            Homebrew and WinGet templates
```

Contributors: start with [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md),
[docs/TESTING.md](docs/TESTING.md) and [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md).

## License

MIT, see [LICENSE](LICENSE). Third-party licenses are listed in `THIRD-PARTY-NOTICES.html`,
which ships in every release package and is generated with `cargo about` ([BUILD.md](BUILD.md)).
