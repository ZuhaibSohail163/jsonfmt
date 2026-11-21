# Testing

Everything automated runs with:

```bash
cargo test --workspace --locked
```

**Current result (2026-11-21, Windows 11 x64, Rust 1.99.1): 160 tests pass, 0 fail.** CI runs the
same suite on Ubuntu 24.04, Windows and macOS (`.github/workflows/ci.yml`). Results from those
runners only exist after the workflow has run on GitHub; it has not run yet for this branch.

## Test inventory

| Level | Where | Count | Covers |
|---|---|---|---|
| Domain unit | `jsonfmt-core/src/domain/mod.rs` | 11 | option defaults, parsing of indent/format/policy, error categories → exit codes, limits, command contracts, **dependency rule** (domain imports no other layer, iced or clap) |
| Adapter unit | `jsonfmt-core/src/adapters/*` (+1 in `lib.rs`) | 40 (+1) | parser locations (char columns), duplicate keys (small and hashed objects), depth/size limits, number text, escapes; serializer indent/sort/escaping; XML/CSV/YAML mapping, escaping, rejection paths, formula policies; bounded reads, encoding detection, atomic write / no-clobber / permissions |
| Handler tests with fakes | `jsonfmt-core/src/service_layer/handlers.rs` | 11 | each handler: success, empty input, parse-error propagation, size limit, converter dispatch, unknown target; fakes record calls |
| Dispatcher | `service_layer/context.rs` | 3 | `Send + Sync + Clone`, advertised targets, routing |
| Core integration | `jsonfmt-core/tests/engine.rs` | 13 | real `AppContext` end to end; **golden files** for every valid fixture × (pretty, sorted 4-space, minify, XML, YAML, CSV); XML well-formedness via quick-xml; YAML round trip via serde_yaml_ng; CSV parse-back via the csv crate; every invalid fixture → category *invalid input* |
| Edge cases / limits | `jsonfmt-core/tests/edge_cases.rs` | 6 | unicode and escapes across all operations, depth boundaries, 1,000,000 `[` and 100,000 `{"a":` without stack overflow, size limit on every command, 29 malformed documents, 10 MB document |
| Property / fuzz | `jsonfmt-core/tests/properties.rs` | 8 properties | format/minify preserve value and are idempotent; XML always well-formed or a typed error; YAML round-trips; CSV never emits an unescaped formula cell; arbitrary strings, arbitrary bytes and mutated documents never panic |
| CLI unit | `jsonfmt-cli/src/*.rs` | 8 | clap definition consistency, help lists every core format, exit-code table matches core, stdout/stderr separation, terminal-stdin guard, broken pipe |
| CLI black box | `jsonfmt-cli/tests/cli.rs` | 20 | runs the **compiled binary** with `DISPLAY`/`WAYLAND_DISPLAY` removed: help/version, every invalid-argument case (exit 2), stdin/file/`-` input, options, CRLF input, top-level primitives, validate (single, batch, quiet), every invalid fixture (exit 1), BOM/UTF-16/invalid UTF-8, every exit code 1–5, 64 MiB+1 stdin, `-o` create/refuse/`--force`, failed run leaves file intact, input = output conflict, unwritable destination, golden conversions, CSV policies |
| CLI ↔ core parity | `jsonfmt-cli/tests/parity.rs` | 1 (≈270 cases) | every fixture × 15 option sets: CLI stdout = core output + newline; failures map to the same exit code and message |
| GUI state machine | `jsonfmt-gui/src/app/tests.rs` | 28 | every `Message` variant; emitted `Effect`s; stale-result protection (edit during run, superseded job, cancel); unsaved-work confirmations for open/new/close; overwrite confirmation; large-file preview mode; clipboard; shortcuts; themes; targets come from the core |
| GUI ↔ core parity | `jsonfmt-gui/src/worker.rs` | 3 | the GUI worker produces exactly the golden outputs the CLI is tested against; same error categories |
| GUI misc | `shortcuts.rs`, `view.rs`, `main.rs` | 7 | shortcut table incl. platform modifier, labels, `jsonfmt-gui` argument handling (never runs CLI commands) |

The **cross-interface parity** argument (Task 1089) works by transitivity: the CLI binary is
compared with the core for every fixture and option set, the GUI worker is compared with the
same golden files, and both front ends call the same `AppContext::dispatch`.

### Fixtures

`fixtures/valid/*.json` (people, config, numbers, unicode), `fixtures/invalid/*.json` (14 cases:
trailing comma, duplicate key, comments, NaN, leading zero, lone surrogate, UTF-16, bad UTF-8,
empty, whitespace-only, …) and `fixtures/expected/*` (golden outputs). Fixtures are byte-exact
(`.gitattributes` marks them `-text`). After an **intentional** change in output, regenerate
the goldens and review the diff:

```bash
UPDATE_GOLDEN=1 cargo test -p jsonfmt-core --test engine golden
git diff fixtures/expected
```

### Fuzzing budget and crash corpus

Property tests run 256 cases per property locally and 2,048 in CI (`PROPTEST_CASES`). A failing
input is shrunk and written to `crates/jsonfmt-core/proptest-regressions/`. Commit that file: it
is the crash regression corpus and is replayed on every run. A coverage-guided `cargo-fuzz`
target is not included (it needs nightly Rust); see "Known gaps".

## Other automated checks

| Check | Command | Status |
|---|---|---|
| Formatting | `cargo fmt --all -- --check` | passes locally |
| Lints | `cargo clippy --workspace --all-targets --locked -- -D warnings` | passes locally |
| Build | `cargo build --workspace --locked` | passes locally (Windows) |
| Supply chain | `cargo deny check advisories bans licenses sources` | passes locally (cargo-deny 0.22) |
| CLI smoke (Bash) | `scripts/smoke-cli.sh target/release/jsonfmt` | passes locally (Git Bash) |
| CLI smoke (PowerShell) | `scripts/smoke-cli.ps1 -Bin target\release\jsonfmt.exe` | passes locally in PowerShell 7 **and** Windows PowerShell 5.1 |
| Headless Linux | CI job `headless`: no GUI libraries installed, `cargo tree` boundary, `ldd`, smoke without `DISPLAY` | defined; runs on GitHub |
| MSRV | CI job `msrv` (1.92) | defined; runs on GitHub |
| Installer smoke | `release.yml`: Windows `scripts/smoke-installer-windows.ps1`, Linux `.deb` + Xvfb GUI launch, macOS `.app` | defined; runs on tag/dry run |
| WinGet manifests | `winget validate` | rendered manifests validated locally (winget 1.30) |
| Homebrew | `packaging.yml`: local-tap install, `brew test`, cask install/uninstall | defined; needs a published release |

## Benchmarks

See [BENCHMARKS.md](BENCHMARKS.md): `cargo run --release -p jsonfmt-core --example bench`.

## Manual GUI smoke test

GUI rendering is not automated (no reliable headless GUI automation). Run this on each OS
before a release and record the result in [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md):

1. `jsonfmt-gui fixtures/valid/people.json`: the window opens, input is filled, and the title is `people.json — JSON Formatter`.
2. Cmd/Ctrl+Shift+F → formatted output, green "Format done".
3. Select CSV, choose "CSV formulas: reject", Convert → red error naming `$[2].name`.
4. Type in the input → output header shows "out of date"; the title shows "•".
5. Cmd/Ctrl+O → "Discard them?" dialog → Cancel keeps the text.
6. Save output → choose an existing file → "Replace it?" → Replace → the file contains the output and a trailing newline.
7. Copy output, paste into another app; Paste button inserts clipboard text.
8. Theme picker: System / Light / Dark are all readable; resize below 760 px → panes stack.
9. Open a >2 MiB file → "Large file" notice; Format works; Save writes the full output.
10. Close the window with unsaved edits → confirmation → Cancel keeps the window.

| OS | Result |
|---|---|
| Windows 11 x64 | Steps 1–2 verified by screenshot on 2026-11-21 (dark system theme). Steps 3–10 are covered by unit tests but not yet clicked through by hand. |
| macOS | not yet run |
| Linux | not yet run (CI launches the GUI under Xvfb in `release.yml`) |

## Documentation examples

The commands in [CLI.md §1](CLI.md#1-quickstart) were run against `target/release/jsonfmt` on
2026-11-21 in Git Bash and in PowerShell 7 (Windows 11), excluding the `curl` and CI snippets.
The diagnostic examples in CLI.md are copied from real output.

## Known gaps

- No `cargo-fuzz`/libFuzzer target (needs nightly). Property-based fuzzing covers the same entry points.
- GUI rendering, focus behavior and real clipboard/dialog integration are verified manually only.
- macOS and Linux have not been tested on a physical machine. CI covers build, unit tests and smoke runs.
- The installer upgrade test reinstalls the same version. A true N-1 → N upgrade can only run
  after a first public release.
- `packaging.yml` assumes `winget` is present on the `windows-latest` runner image. If it is
  not, install it in that job first.
