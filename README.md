# JSON Formatter (`jsonfmt`)

Format, minify, validate and convert JSON with a **desktop app** or a **headless command-line
tool**. Both are written in Rust and share one engine, so they always give the same results.

| | Desktop app | Command line |
|---|---|---|
| Command | `jsonfmt-gui [FILE]` | `jsonfmt <format\|minify\|validate\|convert\|query\|diff> …` |
| Built with | [iced](https://iced.rs) 0.14 | [clap](https://docs.rs/clap) 4 |
| Needs a display | yes | **no**: works over SSH, in containers and in CI |
| Docs | [docs/GUI.md](docs/GUI.md) | [docs/CLI.md](docs/CLI.md) |

## Release status

**v0.1.0: feature-complete, not yet released.** No release has been tagged or published, so
there are no downloadable binaries yet; build from source (below). The remaining release gates
(clean-machine installer tests, macOS/Linux manual checks, code signing, store publication) are
tracked in [docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md) and
[docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md).

**v0.2.0: merged into `main`, being prepared as the first public release; not tagged or
released yet.** It adds TypeScript/JSON Schema generation, JSONPath queries, structural diff,
tree view and syntax highlighting, and an update check you start yourself (`jsonfmt update`,
*Help → Check for updates…*) that shows the right download but never installs anything. Release builds are produced by a manually started workflow and published only after
review. Status: the v0.2.0 section of the release checklist.

## Features

- **Format**: pretty-print with 1–16 spaces or tabs, optional recursive key sorting.
- **Minify**: strip all insignificant whitespace.
- **Validate**: clear errors with line and column, e.g.
  `invalid JSON at line 3, column 1: trailing comma`, or for incomplete input
  `… the object opened at line 1, column 1 is not closed`.
- **Convert**: JSON → XML, CSV (with spreadsheet formula-injection protection) or YAML.
- **Generate types** (v0.2.0): TypeScript declarations or a JSON Schema (draft 2020-12) inferred
  from a sample document.
- **Query** (v0.2.0): RFC 9535 JSONPath, e.g. `$.store.book[?@.price < 10].title`.
- **Diff** (v0.2.0): structural comparison of two documents (formatting and member order
  ignored), as readable text or RFC 6902 JSON Patch.
- **Tree view and syntax highlighting** (v0.2.0, desktop app): a read-only expandable tree that
  stays fast on large documents, and colored JSON in both themes.
- **Faithful**: numbers keep every digit (no float rounding), input key order is kept, and
  duplicate keys are reported instead of silently dropped.
- **Safe files**: atomic writes, no overwrite without confirmation or `--force`, bounded memory
  for huge or hostile input (64 MiB / nesting depth 100).
- **Update check** (v0.2.0): `jsonfmt update --check` or *Help → Check for updates…* compares
  your version with the newest GitHub release and shows the matching download and steps. It
  runs only when you ask, and never downloads or installs anything by itself.
- **Private**: works offline. The only network request is the update check you start; no
  telemetry, and documents never leave your computer ([docs/PRIVACY.md](docs/PRIVACY.md)).

Exact behavior, including every conversion rule and lossy case, is specified in
[docs/SPEC.md](docs/SPEC.md).

## Supported platforms

| Platform | Target | Status |
|---|---|---|
| Windows 10/11 x64 | `x86_64-pc-windows-msvc` | developed and tested locally (Windows 11) |
| Linux x86_64, glibc 2.35+ | `x86_64-unknown-linux-gnu` | in the CI build + test matrix; not manually verified |
| macOS 11+ Apple Silicon | `aarch64-apple-darwin` | in the CI build + test matrix; not manually verified |
| macOS 11+ Intel | `x86_64-apple-darwin` | built and tested on a native Intel runner by the release workflow; not manually verified |

## Quick start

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
jsonfmt update --check                          # newer release? (contacts GitHub)
```

Exit codes: `0` ok · `1` invalid JSON · `2` usage · `3` I/O · `4` conversion · `5` limit ·
`6` documents differ (`diff` only).
PowerShell examples, every option, and install locations are in [docs/CLI.md](docs/CLI.md);
error messages are explained in [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md).

### Desktop app

Paste, type or open JSON on the left, and pick an action from the toolbar (or press
Cmd/Ctrl+Shift+F/M/L/E). The result appears on the right; save or copy it from there. Work
runs off the UI thread, unsaved edits are protected, and large files open in a read-only
preview. See [docs/GUI.md](docs/GUI.md).

## Installation (after the first release)

Release builds will be published on the GitHub Releases page with `SHA256SUMS` and
`manifest.json`. Every desktop download also contains the `jsonfmt` CLI:

| Platform | Desktop + CLI | CLI only |
|---|---|---|
| Windows x64 | `jsonfmt-gui-<ver>-x86_64-pc-windows-msvc-setup.exe` (per-user; adds `jsonfmt` to PATH) or `…-portable.zip` | `jsonfmt-cli-<ver>-x86_64-pc-windows-msvc.zip` |
| macOS (`aarch64` or `x86_64`) | `jsonfmt-gui-<ver>-<arch>-apple-darwin.dmg` | `jsonfmt-cli-<ver>-<arch>-apple-darwin.tar.gz` |
| Linux x86_64 | `.deb` (installs `/usr/bin/jsonfmt` and `/usr/bin/jsonfmt-gui`) or `…-portable.tar.gz` | `jsonfmt-cli-<ver>-x86_64-unknown-linux-gnu.tar.gz` |

The exact file names are in [BUILD.md](BUILD.md#release-assets).

Homebrew and WinGet packages are prepared ([packaging/](packaging/)) but not published.
Builds are not code-signed yet, so Windows SmartScreen and macOS Gatekeeper will warn
([TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md#installation)).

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
