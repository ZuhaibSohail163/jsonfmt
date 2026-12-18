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
| Update checking (never uses the internet) | `cargo test -p jsonfmt-core update` and `cargo test -p jsonfmt-cli --test update`. Tests use local mock servers. **Debug builds only** read `JSONFMT_UPDATE_URL` (a `http://127.0.0.1:<port>/…` test server) and `JSONFMT_UPDATE_TIMEOUT_MS`; release builds ignore both, so the CLI update tests skip themselves under `--release` |
| Show `println!` output | append `-- --nocapture` |
| Ignored (opt-in) tests | `cargo test-all -- --ignored`. Five exist, all needing external tools: four compile checks in `--test generation` (TypeScript: [Deno](https://deno.com); C#: the .NET SDK 8 or later; Python: 3.11 or later, plus mypy if installed; Rust: serde and serde_json in the local cargo registry cache, no network) and the JSONPath compliance suite (`--test jsonpath_cts`, needs `JSONFMT_CTS=path/to/cts.json`, see the file header) |
| Generated types compile | `cargo test -p jsonfmt-core --test generation -- --ignored` (all four; filter with a test name, e.g. `csharp`, to run one). A missing tool fails that test with a message naming it |
| JSONPath Compliance Test Suite | `JSONFMT_CTS=cts.json cargo test -p jsonfmt-core --test jsonpath_cts -- --ignored --nocapture` |
| More property-test cases | `PROPTEST_CASES=2048 cargo test -p jsonfmt-core --test properties` (PowerShell: `$env:PROPTEST_CASES=2048`) |
| Regenerate golden files after an intended output change | `UPDATE_GOLDEN=1 cargo test -p jsonfmt-core --test engine golden`, then review `git diff fixtures/expected` |
| Architecture rules (crate graph, core layers, CI coverage) | `cargo test -p jsonfmt-core --test architecture` (also part of `cargo test-all`) |
| Documentation links and anchors | `cargo test -p jsonfmt-core --test docs` (also part of `cargo test-all`) |
| Rustdoc builds without warnings | `cargo doc --workspace --no-deps --locked` with `RUSTDOCFLAGS=-D warnings` (CI lint job) |

Smoke tests against a built binary: `scripts/smoke-cli.sh target/debug/jsonfmt` (Bash) or
`pwsh scripts/smoke-cli.ps1 -Bin target\debug\jsonfmt.exe`. The test inventory and fixtures are
described in [TESTING.md](TESTING.md) and [fixtures/README.md](../fixtures/README.md).

### Coverage

```bash
rustup component add llvm-tools-preview      # once
cargo install cargo-llvm-cov --locked        # once
cargo llvm-cov --workspace --locked --summary-only     # per-file table
cargo llvm-cov --workspace --locked --html             # browsable report: target/llvm-cov/html/
```

The output goes under `target/` (git-ignored). Do not commit coverage reports. There is no
threshold yet; the baseline and known gaps are in [TESTING.md](TESTING.md#coverage). The
coverage build takes about 8 GiB in `target/llvm-cov-target`. After the run, save the report
you need outside `target/`, then remove it: `clean-target -Clean coverage`
([Build storage and cleanup](#build-storage-and-cleanup)).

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

The **full mode** comes closer to CI (task 1127). It adds, after the four steps: the workspace
tests with CI's `RUSTFLAGS=-D warnings` and `PROPTEST_CASES=2048` (in `target/full-check`, so
the normal build cache stays valid), rustdoc with `-D warnings`, the MSRV build
(`cargo +1.92`), `cargo deny --locked check`, the release and install script suites
(`test-release-verify.sh`, `test-release-tag.sh`, `test-install.sh`, `test-release-signing.sh`;
on Windows also `test-install.ps1` in PowerShell 7 and 5.1 and `test-installer-smoke-lib.ps1`)
and, when `JSONFMT_CTS` names a downloaded `cts.json`, the JSONPath Compliance Test Suite at the
pinned revision (`scripts/jsonpath-cts.sh` checks its SHA-256). A step whose tool is missing
(the 1.92 toolchain, `cargo-deny`, Git Bash) is reported as **SKIPPED** and listed at the end,
never counted as passed. It still checks only the local platform (below).

```bash
scripts/check.sh --full
```
```powershell
pwsh scripts/check.ps1 -Full
```

Every run ends with a read-only line on the size of `target/`. With `-Full -CleanAfter`
(`--full --clean-after`), a run in which every step passed then removes the full gate's own
build folders ([Build storage and cleanup](#build-storage-and-cleanup)).
The full mode also runs the cleanup script's tests (`test-clean-target.sh`, and on Windows
`test-clean-target.ps1` in PowerShell 7 and 5.1).

### Build storage and cleanup

Cargo never deletes old build output. Every change of compiler, flags, features or dependency
versions writes new copies next to the old ones, so `target/` keeps growing (in December 2026 it
reached 78 GiB, mostly superseded copies in `target/debug`). The gate and coverage commands use
separate target folders on purpose (different flags or compilers; sharing a folder would make
them invalidate each other), so merging them saves nothing.

This is **local workstation** maintenance only. GitHub-hosted runners start empty for every job
(the CI build cache is managed by `rust-cache` on GitHub), and publishing a release on GitHub
never cleans this machine.

`scripts/clean-target.ps1` (Windows) and `scripts/clean-target.sh` (Linux, macOS) have the same
options and behaviour. With no option they only report. The
30 GiB threshold (`-WarnGiB` / `--warn-gib`, or `JSONFMT_TARGET_WARN_GIB`) only prints a warning;
nothing is ever deleted because of it, and it is not a size limit. Every `check.ps1`/`check.sh`
run ends with the same read-only one-line summary.

| Category | Folders | Clean when | Next build afterwards |
|---|---|---|---|
| `debug` | `target/debug` | after a release is published and verified, after a Rust toolchain update, or when the warning appears. Never after ordinary commands | first build and test rebuild everything (5–10 min) |
| `incremental` | the `incremental/` caches inside the folders of the other categories | now and then (compiled dependencies are kept); after releases (included in `debug`) | workspace crates recompile (1–2 min) |
| `gate` | `target/full-check`, `target/full-check-msrv` | after a release is published and verified, or by `check -Full -CleanAfter` after a fully passing run | the next full gate rebuilds them |
| `coverage` | `target/llvm-cov-target` | after a coverage run, once the report you need is saved outside `target/` (`--lcov --output-path lcov.info`, or a copy of the HTML report) | the next coverage run rebuilds everything |
| `release` | `target/release`, `target/packager` | after a release is published and verified, or after a local packaging rehearsal was verified | about 2 min for a local release build |
| `cross` | `target/<target-triple>/` | after a cross-target build or rehearsal was verified | only if you repeat it |
| `oneoff` | `target/msrv`, `target/docs-check`, `target/doc`, `target/tmp` | after the one-off MSRV, documentation or other check | only if you repeat it |

Any other folder in `target/` is reported as **unknown** and never removed by a category. Remove
one with `-Unknown <name>` / `--unknown <name>`, which also checks that it is Cargo output
(`CACHEDIR.TAG` or a `.fingerprint` folder). Files directly in `target/`, links and anything
outside `target/` are never removed.

```powershell
pwsh scripts/clean-target.ps1                              # report (read-only)
pwsh scripts/clean-target.ps1 -Clean debug,coverage -DryRun   # what would be removed
pwsh scripts/clean-target.ps1 -Clean debug,coverage        # asks before removing
pwsh scripts/clean-target.ps1 -Clean incremental -Yes      # no question (scripts, no console)
pwsh scripts/clean-target.ps1 -Unknown old-build           # a folder of no category
pwsh scripts/clean-target.ps1 -PostRelease v0.4.0          # after a published release (RELEASE_CHECKLIST.md)
pwsh scripts/check.ps1 -Full -CleanAfter                   # full gate, then remove its build folders
```
```bash
bash scripts/clean-target.sh                               # Linux, macOS: same options in long form
bash scripts/clean-target.sh --clean debug,coverage --dry-run
bash scripts/clean-target.sh --post-release v0.4.0
bash scripts/check.sh --full --clean-after
```

**`-PostRelease` / `--post-release <tag>`** removes `debug`, `gate`, `coverage`, `release`,
`cross` and `oneoff`, but only after verifying the published release with the checks
`publish-release.yml` runs before publishing. If any check fails, nothing is removed. It reports
each check separately:

- **publication:** GitHub reports a published release (not a draft) of exactly that tag, built
  from a full commit SHA, and `release-tag.sh check` confirms the tag points at it;
- **verifier:** this checkout's `verify-release-assets.sh`, its helpers and the release public
  key are the released commit's. The expected asset set therefore comes from that release's own
  configuration, and is not a fixed count;
- **assets:** all assets are downloaded to a temporary folder and
  `verify-release-assets.sh --complete` passes: the exact set, `SHA256SUMS` and `manifest.json`;
- **signature:** `SHA256SUMS.sig` verifies with the committed public key;
- **provenance:** `gh attestation verify` succeeds for every package in `SHA256SUMS`, for
  `release.yml` at that tag and commit.

The downloaded files' checksums are verified. Contents this host cannot open (on Windows: the
`.deb`, the `.dmg` disk images, the NSIS installer and Unix file modes) are listed as **not
inspected**; that inspection is Gate 3's job. Both variants use one verification, in
`clean-target.sh` (the PowerShell variant runs it in Git Bash). It needs `gh`
(authenticated), `openssl` and Git Bash on Windows.

**`-CleanAfter` / `--clean-after`** (with `-Full` only, off by default) removes the `gate` folders
when every step ran and passed. A failed, cancelled or interrupted run removes nothing, and
neither does a run with skipped steps. Gate folders are not used by packaging or releases. If
that cleanup cannot run (for example, a build is still running), the gate still reports its
result and prints a warning.

**Safety and limits.** Each folder is checked before anything is removed:

- It must be on the allowlist, sit directly inside `target/`, and contain no link or junction at
  any depth.
- The script takes its own lock (`target/.clean-target.lock`) and refuses while a build tool runs
  (`cargo`, `rustc`, `clippy-driver`, `rustdoc`, `cargo-llvm-cov`, `cargo-packager`, `makensis`)
  or while a Cargo lock file inside the folder is held.
- It then renames the folder into `target/.clean-target-trash/` and deletes it from there.

On **Windows** that rename fails while any process has a file open in the folder, so a running
build cannot lose its folder. On **Linux and macOS** a rename succeeds even then: the process and
lock checks make a collision unlikely but cannot rule it out. So **clean only when no build, test,
coverage, packaging or release step is running** (close the IDE's build too).

A folder that could not be fully deleted stays in the trash folder, and the next cleaning run
removes it. Running a cleanup again is always safe.

Exit status: 0 done, 1 a check or removal failed, 2 usage error or no confirmation, 3 a build or
another cleanup is running.

The report shows two sizes. **Logical** counts each hard-link name. **Unique** (Windows, by file
ID) or **allocated** (Linux/macOS, `du`) counts hard links once. The amount recovered is measured
as the change in free space. The PowerShell summary line uses the logical size, which is fast but
can over-report.

### When CI jobs run (task 1127)

| Jobs | Pull request | Push to `main`, weekly run (Mondays), "Run workflow" |
|---|---|---|
| Required checks: `fmt + clippy`, `test` (3 OS), `headless CLI smoke (Linux)`, `release scripts (Linux CLI archive)`, `MSRV (1.92) build`, `cargo-deny` | always | always |
| `installer (Windows)`, `packages` (macOS ×2, Linux in an `ubuntu:22.04` container, Linux runner checks) | after `fmt + clippy` passed, unless **every** changed file is a document that never reaches a build or package (`scripts/ci-changes.sh`: the workbook, `BUILD.md`, `CLAUDE.md`, `CONTRIBUTING.md`, the `docs/` plan and design documents; not `README.md`, `LICENSE`, `CHANGELOG.md`, `docs/CLI.md` or `docs/GUI.md`, which are packaged or used by release scripts). Any source file (core library included), manifest, asset, script, workflow, build configuration, new or unknown file runs them, and so does a pull request whose changed files cannot be read | always (after `fmt + clippy`) |
| `coverage (informational)` | no | always (after `fmt + clippy`) |
| `JSONPath compliance suite (pinned)` | no | weekly and "Run workflow" only (it downloads the suite); also a required step of every `Release` run (`release.yml` `compliance`, before `assemble`) |
| `CI result` (not a required check) | always (`scripts/ci-result.sh`): passes only when every job has its expected result; intended skips are the rows above, while a failure, a cancellation or an unexpected skip (for example a packaging job skipped because `fmt + clippy` or `changes` failed) fails it | always |

The required checks have no condition and no path filter, so they always report. A skipped job
shows as skipped, never as passed or pending. A release tag needs a green CI push run on `main`
for its commit (`scripts/release-tag.sh ci-passed`), and runs on `main` include every packaging
job, so nothing a pull request skipped reaches a release unchecked. The Rust build cache is saved
only by runs on `main`; pull requests restore it. Superseded pull-request runs are cancelled;
runs on `main` always finish.

### What the local gate does not prove

The gate checks the code **for the platform it runs on**. On Windows, code behind
`#[cfg(unix)]`, Linux-only dependencies (for example the Wayland stack under `winit`, which
pulls in `sctk-adwaita` and `ab_glyph`) and macOS-only code are never compiled. Every recurring
CI failure so far was of this kind (CI history up to PR #14, `docs/IMPLEMENTATION_STATUS.md`
SD5.12–SD5.13):

- code or test helpers used only on one platform, which become dead code (`-D warnings`)
  elsewhere: put platform-only tests and their helpers in one `#[cfg(...)] mod`;
- `Cargo.lock` changes: `cargo update` resolves every platform, but only the local one is
  built, so an incompatible Linux-only crate passes locally;
- crates yanked after the fact: `cargo deny` locally uses a cached index;
- platform behaviour in tests, packaging scripts and CI steps that cannot run locally.

So report results as **"Windows-verified"** (or whichever platform ran them) and treat these
changes as **needing CI** before they count as verified: dependency and lockfile changes,
platform-specific code, workflow changes and packaging or installer scripts. For larger
cross-platform work, open a draft pull request early and push at the end of each phase, so CI
runs on all three platforms while the change is still small, instead of only at the end. CI
cancels superseded runs of the same pull request. A pull request skips the packaging jobs
when it changes documentation only; to run them anyway, use "Run workflow" on the
branch.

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
| `target/` uses tens of GiB, or the gate warns about it | old build copies accumulate; `pwsh scripts/clean-target.ps1` (or `bash scripts/clean-target.sh`) reports them, and [Build storage and cleanup](#build-storage-and-cleanup) explains what to remove |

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

## 12. Extending the code

Layer rules are in [ARCHITECTURE.md §2](ARCHITECTURE.md#2-layer-boundaries-and-dependency-direction):
JSON behavior goes in `jsonfmt-core`, and the front ends only translate input and present
output. `tests/architecture.rs` fails if a change crosses a boundary.

### A new conversion format

1. `domain/convert/<fmt>.rs`: `pub(crate) fn to_<fmt>(value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError>`.
   It must be pure. Fail with `DomainError::UnsupportedConversion` and a JSON path
   (`domain::json_path`) for anything the format cannot hold. Add unit tests in the same file.
2. Re-export it from `domain/convert/mod.rs`, and add a variant to `OutputFormat` (`ALL`,
   `as_str`, `display_name`, `file_extension`, `FromStr`).
3. `infrastructure/adapters.rs`: a `FormatConverter` adapter that forwards to the function.
4. `composition.rs`: register the adapter in `AppContext::with_limits`. Both UIs pick it up
   from `supported_targets()`; the CLI's `--to` help text in `cli/src/args.rs` must list it
   (a test checks this).
5. Specify the mapping and its lossy cases in [SPEC.md §4](SPEC.md#4-conversions-task-1067).
   Add golden files (`UPDATE_GOLDEN=1 …`) and, if a parser exists, a round-trip test with it
   as a dev-dependency.

### A new application use case (command)

1. `application/commands.rs`: an input struct and a `Command` variant (+ `name()`, `From`).
2. `application/use_cases.rs`: `handle_<x>` (check limits and emptiness, parse through the
   port, execute). Unit-test it with the fakes in `application/fakes.rs`.
3. `application/context.rs`: route it in `dispatch` and add a typed helper.
4. Integration test through `AppContext` in `crates/jsonfmt-core/tests/engine.rs`.

### A new CLI command or flag

1. `crates/jsonfmt-cli/src/args.rs`: clap definition with doc comments (these become `--help`).
2. `run.rs`: build the core `Command` and reuse `transform`/`validate` patterns. Reject
   option combinations that would silently do nothing with `Failure::Usage` (exit 2).
3. Black-box tests in `crates/jsonfmt-cli/tests/cli.rs` (stdout, stderr, exit code, file
   output), plus a case in `tests/parity.rs` if the output comes from the core.
4. Document it in [CLI.md](CLI.md). Exit codes and existing flags are a public contract.

### A new GUI feature

1. `app/message.rs`: a `Message` (and an `Effect` if it needs I/O, dialogs or the clipboard).
2. `app/mod.rs`: the transition in `App::update`. It must stay pure and must not call the core
   directly; work goes through `Effect::Process` → `worker`.
3. `effects.rs`: execute any new `Effect` (blocking work in `worker::off_thread`).
4. `view/` (widgets; a new tool also needs an entry in `tools.rs`), `shortcuts.rs` (+ `shortcuts::TABLE` and [GUI.md](GUI.md)).
5. State-transition tests in `app/tests.rs`; extend `view::tests::view_builds_in_every_ui_state`
   if the view gains a new state.

### Tests and fixtures

- **Unit test:** a `#[cfg(test)] mod tests` at the bottom of the file under test.
- **Integration test:** a file in the crate's `tests/` that uses only public APIs (core) or runs
  the binary (`env!("CARGO_BIN_EXE_jsonfmt")`, CLI). Use `tempfile::tempdir()` for any file
  I/O, never files in the repository.
- **Regression fixture:** add the exact input to `fixtures/regression/<incident>.json`, or to
  `valid/`/`invalid/` if it should join the automatic suites, and list it in
  [fixtures/README.md](../fixtures/README.md). Write it with a tool that does not alter bytes:
  fixtures are byte-exact and never normalized.
- **Property test:** `crates/jsonfmt-core/tests/properties.rs`, only for invariants the spec
  guarantees. Commit any update to `tests/properties.proptest-regressions`.
