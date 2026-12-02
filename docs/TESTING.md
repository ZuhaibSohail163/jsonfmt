# Testing

Everything automated runs with one command (alias `cargo test-all`):

```bash
cargo test --workspace --locked
```

**Current result (2026-11-21, Windows 11 x64, Rust 1.99.1): 206 tests pass, 0 fail, 0 ignored**,
across 10 test binaries plus doctests. CI runs the same suite on Ubuntu 24.04, Windows and macOS
(`.github/workflows/ci.yml`). Results from those runners exist only on GitHub and were not
observed in this session. Organization rules are in
[ADR 0008](architecture/decisions/0008-test-organization-and-enforcement.md); commands for
running subsets are in [DEVELOPMENT.md §7](DEVELOPMENT.md#7-testing).

## Test inventory

### `jsonfmt-core`: 77 unit + 39 integration + 4 doctests

| Level | Where | Count | Covers |
|---|---|---|---|
| Domain unit | `src/domain/mod.rs` | 11 | option defaults; parsing of indent/format/CSV policy; error categories → exit codes; limits; `with_trailing_newline`; domain-import rule (kept from v0.1.0) |
| Error messages | `src/domain/errors.rs` | 3 | exact user-visible text of every `DomainError` variant, I/O error wording, category names, byte formatting |
| Serialization | `src/domain/serialize.rs` | 5 | 2/4/tab indent, recursive sort, input order, escaping, exact numbers, top-level primitives |
| Conversions | `src/domain/convert/{xml,csv,yaml}.rs` | 7 + 8 + 4 | mapping tables, escaping, invalid XML names, unrepresentable characters with JSON path, CSV quoting, sparse rows, formula policies, single-column empty cells, YAML quoting and indentation |
| JSON path | `src/domain/json_path.rs` | 1 | `$`, `.key`, `[i]`, `["odd key"]` |
| Use cases with fakes | `src/application/use_cases.rs` | 11 | each use case: success, empty input, parse-error propagation, size limit, converter dispatch, unknown target; fakes record calls |
| Commands, dispatcher | `src/application/{commands,context}.rs` | 1 + 3 | command contracts; `Send + Sync + Clone`, advertised targets, routing |
| Composition | `src/composition.rs` | 1 | `AppContext::new/default/with_limits` wiring |
| Parser | `src/infrastructure/json_parser.rs` | 14 | locations (character columns), duplicate keys (small and hashed objects, escaped spellings), depth/size limits, numbers, escapes, unclosed-construct diagnostics, escaped quote at string end |
| Filesystem | `src/infrastructure/fs.rs` | 6 | decoding (BOM, UTF-16, NUL, invalid UTF-8), bounded and failing streams, file errors, atomic write / no-clobber / permissions |
| Port adapters | `src/infrastructure/adapters.rs` | 2 | adapters forward to the domain functions and report their targets |
| End to end | `tests/engine.rs` | 14 | real `AppContext`: **golden files** for every valid fixture × 6 outputs; XML well-formedness (quick-xml); YAML round trip (serde_yaml_ng); CSV parse-back (csv); every invalid fixture → *invalid input*; Phase 1 order regression |
| Edge cases, limits | `tests/edge_cases.rs` | 6 | unicode/escapes across operations, depth boundaries, 1,000,000 `[` without stack overflow, size limit on every command, 29 malformed documents, 10 MB document |
| Properties / fuzzing | `tests/properties.rs` | 11 | format/minify preserve values and are idempotent; `minify(format(x)) == minify(x)`; sort is order-independent; XML always well-formed or a typed error; YAML round-trips; CSV round-trips flat string records exactly; CSV never emits an unescaped formula; arbitrary bytes/strings/mutated documents never panic |
| Architecture | `tests/architecture.rs` | 6 | crate rules on the real `cargo metadata` graph, core layer rules, CI runs the gate on the whole workspace; negative tests prove the checkers fail on violations |
| Documentation | `tests/docs.rs` | 2 | every relative Markdown link and `#anchor` in the repository resolves |
| Doctests | `lib.rs`, `composition.rs`, `domain/mod.rs` | 4 | public API examples compile and run |

### `jsonfmt-cli`: 12 unit + 22 integration

| Level | Where | Count | Covers |
|---|---|---|---|
| Unit | `src/{args,run,io,failure}.rs` | 3 + 4 + 4 + 1 | clap consistency, help lists every core format, exit-code table; stdout/stderr separation, terminal-stdin guard; input sources, broken pipe, stdout failure, destination checks; failure → stderr line + exit code |
| Black box | `tests/cli.rs` | 21 | runs the **compiled `jsonfmt`** with `DISPLAY`/`WAYLAND_DISPLAY` removed: help/version, every usage error (exit 2), stdin/file/`-`, options, CRLF, primitives, validate (single, batch, quiet), every invalid fixture (exit 1), BOM/UTF-16/invalid UTF-8, exit codes 1–5, 64 MiB+1 stdin, `-o` create/refuse/`--force`, failed run leaves file intact, input = output conflict, unwritable destination, golden conversions, CSV policies, Phase 1 regression |
| CLI ↔ core parity | `tests/parity.rs` | 1 (≈375 cases) | every valid/invalid fixture × 15 option sets: stdout = core output + newline; failures give the same exit code and message |

### `jsonfmt-gui`: 52 unit (binary crate)

| Level | Where | Count | Covers |
|---|---|---|---|
| State machine | `src/app/tests.rs` | 38 | every `Message`; emitted `Effect`s; stale-result protection (edit during run, superseded job, cancel); unsaved-work confirmations; overwrite confirmation; large-file preview; clipboard and toolbar paste (replace, idempotent, confirmation); shortcuts; themes; Phase 1 regression through every input path |
| State values | `src/app/state.rs` | 2 | every confirmation prompt, theme labels |
| GUI ↔ core parity | `src/worker.rs` | 3 | the worker produces exactly the golden outputs for **every** valid fixture; same error categories as the CLI |
| View | `src/view.rs` | 3 | widget tree builds in every UI state (no window needed); labels; Ctrl+V is a single editor paste |
| Launch, shortcuts | `src/{launch,shortcuts}.rs` | 2 + 4 | `jsonfmt-gui [FILE]` arguments, refusal of CLI subcommands; shortcut table with the platform command key |

The **cross-interface parity** argument (task 1089) works by transitivity. The CLI binary is
compared with the core for every fixture and option set, the GUI worker is compared with the
same golden files, and both front ends call the same `AppContext::dispatch`.

## Fixtures

Byte-exact files in `fixtures/` (`valid/`, `invalid/`, `expected/`, `regression/`), catalogued
by category in [fixtures/README.md](../fixtures/README.md). Adding a file to `valid/` or
`invalid/` adds it to the golden, parity and invalid-input suites automatically. After an
**intentional** output change, regenerate the goldens and review the diff:

```bash
UPDATE_GOLDEN=1 cargo test -p jsonfmt-core --test engine golden
git diff fixtures/expected
```

## Property tests and crash corpus

Property tests run 256 cases per property locally and 2,048 in CI (`PROPTEST_CASES=2048`). A failing input is shrunk and its seed appended to
`crates/jsonfmt-core/tests/properties.proptest-regressions`, which is replayed before new cases
on every run. **Commit that file.** It currently holds one seed: the single-column CSV case found
in Phase 3. A coverage-guided `cargo-fuzz` target is not included (it needs nightly Rust).

## Coverage

Measured with `cargo-llvm-cov` 0.9.2 (`cargo llvm-cov --workspace --locked --summary-only`; setup
in [DEVELOPMENT.md](DEVELOPMENT.md#coverage)). Baseline on Windows 11, 2026-11-21:

| Scope | Lines | Regions |
|---|---|---|
| Workspace, start of Phase 3 | 84.93% | 85.65% |
| **Workspace, end of Phase 3** | **93.30%** | **93.41%** |

| Module | Lines | Note |
|---|---|---|
| core: use cases, adapters, composition, limits, JSON path, fakes | 100% | |
| core: errors 99.6%, convert 98–99%, serialize 98.5%, parser 93.8%, entities 93.1% | | |
| core: `infrastructure/fs.rs` | 87.7% | uncovered: failures of temp-file creation, `fsync` and rename, which need a failing disk |
| CLI: all modules | 93–100% | |
| GUI: `app/`, `worker.rs`, `shortcuts.rs`, `launch.rs` | 95–100% | |
| GUI: `view.rs` | 89.3% | the `responsive` layout closure runs only at layout time |
| GUI: `effects.rs`, `main.rs` | 0% | iced runtime wiring, dialogs and clipboard need a live window; covered by the manual GUI smoke test |

The integration tests that run the CLI binary are included (cargo-llvm-cov instruments spawned
workspace binaries). There is **no coverage threshold** yet. CI uploads an lcov report
(job `coverage`, informational).

## Other automated checks

| Check | Command | Status |
|---|---|---|
| Formatting, lints, tests, build | `scripts/check.sh` / `pwsh scripts/check.ps1` | pass locally (Windows; Git Bash, PowerShell 7) |
| Rustdoc | `cargo doc --workspace --no-deps --locked` with `RUSTDOCFLAGS=-D warnings` | passes locally; CI lint job |
| Supply chain | `cargo deny check advisories bans licenses sources` | CI job `cargo-deny` |
| CLI smoke (Bash) | `RUN_WITHOUT_DISPLAY=1 scripts/smoke-cli.sh target/debug/jsonfmt` | passes locally (Git Bash) |
| CLI smoke (PowerShell) | `scripts/smoke-cli.ps1 -Bin target\debug\jsonfmt.exe` | passes locally in PowerShell 7 **and** Windows PowerShell 5.1 |
| Headless Linux | CI job `headless`: no GUI libraries installed, `cargo tree` boundary, `ldd`, smoke without `DISPLAY` | defined; runs on GitHub |
| MSRV | CI job `msrv` (1.92) | defined; runs on GitHub |
| Coverage | CI job `coverage` (lcov artifact) | defined; runs on GitHub |
| Installer smoke | `release.yml`: Windows `scripts/smoke-installer-windows.ps1`, Linux `.deb` + Xvfb GUI launch, macOS `.app` | defined; runs on tag/dry run |
| WinGet manifests | `winget validate` | rendered manifests validated locally (winget 1.30) |
| Homebrew | `packaging.yml`: local-tap install, `brew test`, cask install/uninstall | defined; needs a published release |

## Benchmarks

See [BENCHMARKS.md](BENCHMARKS.md): `cargo run --release -p jsonfmt-core --example bench`.

## Manual GUI smoke test

GUI rendering is not automated: there is no reliable headless GUI automation. Run this on each
OS before a release and record the result in [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md):

1. `jsonfmt-gui fixtures/valid/people.json`: the window opens, input is filled, and the title is `people.json — JSON Formatter`.
2. Cmd/Ctrl+Shift+F → formatted output, green "Format done".
3. Select CSV, choose "CSV formulas: reject", Convert → red error naming `$[2].name`.
4. Type in the input → output header shows "out of date"; the title shows "•".
5. Cmd/Ctrl+O → "Discard them?" dialog → Cancel keeps the text.
6. Save output → choose an existing file → "Replace it?" → Replace → the file contains the output and a trailing newline.
7. Copy output and paste it into another app. **Paste (replace)** replaces the whole input (after a confirmation if there are unsaved edits); Cmd/Ctrl+V in the editor inserts at the cursor.
8. Theme picker: System / Light / Dark are all readable; resize below 760 px → panes stack.
9. Open a >2 MiB file → "Large file" notice; Format works; Save writes the full output.
10. Close the window with unsaved edits → confirmation → Cancel keeps the window.

| OS | Result |
|---|---|
| Windows 11 x64 | Steps 1–2 verified by screenshot on 2026-11-21 (dark system theme). In Phase 3, `cargo run-gui -- <file>` opened the window with the file loaded (title checked). Steps 3–10 are covered by unit tests but not yet clicked through by hand. |
| macOS | not yet run |
| Linux | not yet run (CI launches the GUI under Xvfb in `release.yml`) |

## Documentation examples

The commands in [CLI.md §1](CLI.md#1-quickstart) were run against `target/release/jsonfmt` on
2026-11-21 in Git Bash and in PowerShell 7 (Windows 11), excluding the `curl` and CI snippets.
The diagnostic examples in CLI.md are copied from real output. `tests/docs.rs` keeps the
repository's relative links and anchors valid.

## Known gaps

- No `cargo-fuzz`/libFuzzer target (needs nightly). Property-based fuzzing covers the same entry points.
- GUI rendering, focus behavior and real clipboard/dialog integration are verified manually only
  (`effects.rs`, `main.rs` have 0% automated coverage).
- macOS and Linux have not been tested on a physical machine. CI covers build, tests and smoke runs.
- Layer rules inside the core are checked by source scanning (no module-level metadata exists in Rust).
- The installer upgrade test reinstalls the same version. A true N-1 → N upgrade can only run
  after a first public release.
- `packaging.yml` assumes `winget` is present on the `windows-latest` runner image. If it is
  not, install it in that job first.
