# Development guide

Everything a contributor needs to build, run, test and lint JSON Formatter. All commands use
native Cargo: no Make, npm or Python. The short forms (`cargo run-gui`, `cargo lint`, …) are
Cargo aliases defined in [`.cargo/config.toml`](../.cargo/config.toml). Each one expands to
exactly the long form shown next to it.

> Verification: every command in this guide was run on **Windows 11** (PowerShell 7, Windows
> PowerShell 5.1 and Git Bash) on 2026-11-21. Linux and macOS use the same Cargo commands and the
> same `scripts/check.sh`. They are exercised by CI (`.github/workflows/ci.yml`) but were not run
> by hand on those systems.

## 1. Toolchain setup

| Requirement | Notes |
|---|---|
| Rust **1.92+** (stable) via [rustup](https://rustup.rs) | `rustup update stable`; `rustfmt` and `clippy` come with the default profile (`rustup component add rustfmt clippy` otherwise) |
| Git | any recent version; line endings are handled by `.gitattributes` (§9) |
| **Linux only**, for the GUI | `sudo apt-get install pkg-config libxkbcommon-dev libwayland-dev libx11-dev libxi-dev libxcursor-dev libxrandr-dev libdbus-1-dev` (Debian/Ubuntu names; the CLI alone needs none of these) |
| macOS | Xcode Command Line Tools (`xcode-select --install`) |
| Windows | MSVC build tools (installed by rustup's "Desktop development with C++" prompt) |

Check: `rustc --version` (≥ 1.92) and `cargo --version`.

## 2. Workspace overview

| Cargo package (`-p`) | Directory | Kind | Executable produced |
|---|---|---|---|
| `jsonfmt-core` | `crates/jsonfmt-core` | library | none (shared engine) |
| `jsonfmt-cli` | `crates/jsonfmt-cli` | binary | **`jsonfmt`** |
| `jsonfmt-gui` | `crates/jsonfmt-gui` | binary | **`jsonfmt-gui`** |

The **package** name is what you pass to `-p`. The **binary** name is the file you run, so
`cargo run -p jsonfmt-cli` builds and runs the executable called `jsonfmt`. The architecture is
described in [ARCHITECTURE.md](ARCHITECTURE.md).

## 3. Everyday commands

| Purpose | Short form | Equivalent long form |
|---|---|---|
| Run the GUI | `cargo run-gui` | `cargo run -p jsonfmt-gui` |
| Run the GUI with a file | `cargo run-gui -- data.json` | `cargo run -p jsonfmt-gui -- data.json` |
| Run the CLI | `cargo run-cli --help` | `cargo run -p jsonfmt-cli -- --help` |
| Format code | – | `cargo fmt --all` |
| Check formatting | `cargo fmt-check` | `cargo fmt --all -- --check` |
| Lint | `cargo lint` | `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| Test | `cargo test-all` | `cargo test --workspace --locked` |
| Build (debug) | `cargo build-all` | `cargo build --workspace --locked` |
| Build (release) | – | `cargo build --workspace --release --locked` |
| **Full local gate** | `scripts/check.sh` · `pwsh scripts/check.ps1` | fmt check → lint → test → build (§8) |

## 4. Running the GUI

```bash
cargo run-gui                                  # empty window
cargo run-gui -- fixtures/valid/people.json    # open a file (only one FILE is accepted)
cargo run-gui -- "path with spaces/data.json"  # quoting is preserved
cargo run-gui --release -- data.json           # Cargo flags BEFORE --, program args AFTER
cargo run-gui -- --help                        # usage and keyboard shortcuts, then exit
```

`run-gui` does not end with `--`, so you can add Cargo flags such as `--release`. Arguments for
`jsonfmt-gui` itself always go after `--`. The GUI accepts only an optional `FILE`, `--help` and
`--version`. It refuses CLI subcommands like `format` and points you to `jsonfmt`
([GUI.md](GUI.md)).

## 5. Running the CLI

`run-cli` already ends with `--`, so **everything after it goes to `jsonfmt`**:

```bash
cargo run-cli --help
cargo run-cli --version
cargo run-cli format fixtures/valid/people.json                      # file input → stdout
cargo run-cli format --indent 4 --sort-keys fixtures/valid/config.json
cat fixtures/valid/people.json | cargo run-cli minify                # stdin → stdout
cargo run-cli validate fixtures/valid/*.json                         # several files
cargo run-cli validate -q fixtures/invalid/trailing_comma.json; echo $?   # exit code 1
cargo run-cli convert --to csv fixtures/valid/people.json -o scratch/people.csv   # file output
cargo run-cli convert --to yaml "scratch/my file.json"               # spaces are fine
```

PowerShell is the same, except for piping and exit codes:

```powershell
Get-Content fixtures\valid\people.json -Raw | cargo run-cli minify
cargo run-cli validate -q fixtures\valid\config.json; $LASTEXITCODE
```

Things to know:

- To pass Cargo flags (e.g. `--release`), use the long form:
  `cargo run --release -p jsonfmt-cli -- format data.json`.
- Cargo prints its own `Compiling…`/`Running…` lines and, on a nonzero exit, an extra
  `error: process didn't exit successfully …` line. **All of this goes to stderr**, and stdout
  carries only jsonfmt's output. The exit code is propagated.
- For scripts and benchmarks, call the built binary directly (`target/debug/jsonfmt`); that
  avoids Cargo's extra output and build-check latency.
- The full command reference and exit codes are in [CLI.md](CLI.md).

## 6. Building

```bash
cargo build --workspace --locked             # debug   (= cargo build-all)
cargo build --workspace --release --locked   # release (optimized, symbols stripped)
cargo build -p jsonfmt-cli --locked          # just the CLI (no GUI system libraries needed)
```

| | Windows | Linux / macOS |
|---|---|---|
| Debug CLI | `target\debug\jsonfmt.exe` | `target/debug/jsonfmt` |
| Debug GUI | `target\debug\jsonfmt-gui.exe` | `target/debug/jsonfmt-gui` |
| Release CLI | `target\release\jsonfmt.exe` | `target/release/jsonfmt` |
| Release GUI | `target\release\jsonfmt-gui.exe` | `target/release/jsonfmt-gui` |

Measured on Windows: the debug CLI is about 2.3 MB and the release CLI about 0.9 MB; the debug
GUI is about 28 MB and the release GUI about 11 MB. Release GUI builds on Windows are
GUI-subsystem programs (no console window), so `jsonfmt-gui --help` prints nothing visible
there; use the debug build to see it.

`--locked` makes Cargo fail instead of silently updating `Cargo.lock`. Always use it, as CI does.
Installers and release packaging are separate; see [BUILD.md](../BUILD.md).

## 7. Testing

| What | Command |
|---|---|
| Everything | `cargo test-all` (= `cargo test --workspace --locked`) |
| One crate | `cargo test -p jsonfmt-core` / `-p jsonfmt-cli` / `-p jsonfmt-gui` |
| Unit tests of a crate only | `cargo test -p jsonfmt-core --lib` |
| One integration-test file | `cargo test -p jsonfmt-core --test engine` (files in `crates/*/tests/`) |
| Tests whose name contains a string | `cargo test -p jsonfmt-gui toolbar_paste` |
| One exact test | `cargo test -p jsonfmt-core --test engine key_order_policy -- --exact` |
| CLI black-box tests (run the compiled `jsonfmt`) | `cargo test -p jsonfmt-cli --test cli` |
| CLI ↔ core parity | `cargo test -p jsonfmt-cli --test parity` |
| Show `println!` output | append `-- --nocapture` |
| Ignored tests | `cargo test-all -- --ignored` (none exist today; the command is valid) |
| More property-test cases | `PROPTEST_CASES=2048 cargo test -p jsonfmt-core --test properties` (PowerShell: `$env:PROPTEST_CASES=2048`) |
| Regenerate golden files after an intended output change | `UPDATE_GOLDEN=1 cargo test -p jsonfmt-core --test engine golden`, then review `git diff fixtures/expected` |

Smoke tests against a built binary: `scripts/smoke-cli.sh target/debug/jsonfmt` (Bash) or
`pwsh scripts/smoke-cli.ps1 -Bin target\debug\jsonfmt.exe`. The test inventory and fixtures are
described in [TESTING.md](TESTING.md).

## 8. Formatting, linting and the local quality gate

```bash
cargo fmt --all          # apply rustfmt (config: rustfmt.toml)
cargo fmt-check          # = cargo fmt --all -- --check
cargo lint               # = cargo clippy --workspace --all-targets --locked -- -D warnings
```

Lint levels live in `[workspace.lints]` in the root `Cargo.toml`, with options in `clippy.toml`.
Warnings fail the build: fix them rather than adding `#[allow]`. If an `allow` is genuinely
needed, scope it narrowly and explain why in a comment.

The **local quality gate** runs the same four commands as CI, in order, and stops at the first
failure with that step's nonzero exit code:

```bash
scripts/check.sh           # Linux, macOS, Git Bash
```
```powershell
pwsh scripts/check.ps1     # PowerShell 7; Windows PowerShell: powershell -ExecutionPolicy Bypass -File scripts/check.ps1
```

CI additionally runs the test matrix on Ubuntu, Windows and macOS, a headless Linux smoke test,
an MSRV build and `cargo deny` (supply chain; install with `cargo install cargo-deny --locked`,
run with `cargo deny check`).

## 9. Line endings (Git)

The policy lives in [`.gitattributes`](../.gitattributes) and applies to everyone, whatever
their `core.autocrlf` setting:

| Files | Stored in Git | Working copy |
|---|---|---|
| Rust, TOML, `Cargo.lock`, JSON, Markdown, YAML, shell scripts, other text | LF | LF (also on Windows) |
| `*.ps1`, `*.bat`, `*.cmd` | LF | CRLF |
| `*.csv` and everything under `fixtures/` | **exact bytes** (no conversion) | same |
| Images, icons, archives, installers, `.xlsx` | binary | binary |

- Configure your editor to write LF (the repository's `.editorconfig` already says so).
  RustRover/IntelliJ and VS Code respect `.editorconfig`.
- The warning `in the working copy of 'X', CRLF will be replaced by LF the next time Git touches
  it` means a tool (Notepad, PowerShell `Set-Content`/`>`, some editors) wrote a CRLF file.
  It is harmless: Git stores LF on the next `git add`. To fix the working copy too, re-save the
  file with LF, or run `git add X` and then `git restore X`.
- **Do not** change `core.autocrlf` globally to fix this; the attributes already override it
  for this repository.
- Fixtures are byte-exact on purpose (UTF-16, invalid UTF-8, CRLF and no-final-newline cases
  are tests). Never "fix" their line endings or encodings.
- Put ad-hoc test files in `scratch/` (git-ignored), not in the repository root.

## 10. Troubleshooting

| Problem | Fix |
|---|---|
| `error: no such command: run-gui` (or another alias) | run Cargo from inside the repository; aliases come from `.cargo/config.toml` |
| `error: the lock file … needs to be updated but --locked was passed` | a dependency changed. Run `cargo update -p <crate>` deliberately and commit `Cargo.lock` |
| Linux: the GUI build fails mentioning `xkbcommon`, `wayland`, `x11` or `pkg-config` | install the GUI packages from §1, or build only the CLI with `-p jsonfmt-cli` |
| `cargo fmt-check` fails | run `cargo fmt --all`, then commit the result |
| `cargo lint` fails on code you did not touch | it is new in the toolchain; fix it in a separate commit, or mention it in the PR |
| `scripts/check.sh: Permission denied` | `chmod +x scripts/*.sh`, or run `bash scripts/check.sh` |
| PowerShell: "running scripts is disabled on this system" | `powershell -ExecutionPolicy Bypass -File scripts/check.ps1`, or use `pwsh` |
| Golden test fails after an intentional output change | regenerate with `UPDATE_GOLDEN=1` (§7) and review the diff |
| GUI window does not open on Linux | needs an X11 or Wayland session; check the terminal output |

User-facing problems (error messages, encodings, installation) are covered in
[TROUBLESHOOTING.md](TROUBLESHOOTING.md).

## 11. Before opening a pull request

1. `cargo fmt --all`
2. `scripts/check.sh` (or `pwsh scripts/check.ps1`) passes locally.
3. New behavior has tests; bug fixes have a regression test.
4. User-visible changes are reflected in the docs (CLI.md, GUI.md, SPEC.md, …).
5. `git status` shows no stray files (scratch inputs, build output, secrets).
6. `git diff --check` reports no whitespace errors.

See [CONTRIBUTING.md](../CONTRIBUTING.md) for branch, commit and review conventions.
