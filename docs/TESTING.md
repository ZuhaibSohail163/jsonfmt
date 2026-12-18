# Testing

Everything automated runs with one command (alias `cargo test-all`):

```bash
cargo test --workspace --locked
```

**Verified baseline (2026-12-16, `main` at `cb1954c`, Windows 11 x64, Rust 1.99.1,
`pwsh scripts/check.ps1`): 507 tests pass, 0 fail, 2 ignored** (core 172 unit + 61 integration
+ 9 doctests, CLI 15 + 40, GUI 206 unit + 4 integration; `cargo deny --locked check` clean).
The same commit passed every CI job on Ubuntu, Windows and macOS (run 48825489145). With the
task 1059 JSONPath fix (2026-12-16, Windows 11): **511 passed, 0 failed, 2
ignored** (core unit tests 172 → 176). With tasks 1126 and 1127 (2026-12-16, Windows 11):
**514 passed, 0 failed, 2 ignored** (3 new `release_workflows.rs` tests), and
`pwsh scripts/check.ps1 -Full` passed with no step skipped (details in IMPLEMENTATION_STATUS
1126/1127). The workflow changes have not yet run on GitHub.

**v0.3.0 final acceptance (2026-12-17, Windows 11 x64, Rust 1.99.1, `feature/v0.3.0-development`):
621 passed, 0 failed, 5 ignored** (core 229 unit + 81 integration + 10 doctests, CLI 19 + 49,
GUI 229 unit + 4 integration), after the CI fix below. Before it, 620 / 0 / 5 on Linux in a Docker
container (`rust:1.99.1-bookworm`, Debian 12, `bash scripts/check.sh --full`, also 683 / 0 / 70);
this is a container run, not GitHub-hosted Linux or a desktop. `pwsh scripts/check.ps1 -Full` passed with no step
skipped (clippy `-D warnings`, 2048 property cases with `-D warnings`, rustdoc, MSRV 1.92,
`cargo deny`, the release and install script suites, `install.ps1` under PowerShell 7 and
Windows PowerShell 5.1), and the pinned JSONPath Compliance Test Suite gave **683 passed, 0
failed, 70 skipped**. The 5 ignored tests are the opt-in checks: the JSONPath suite (run by the
gate) and four compile checks in `tests/generation.rs` (TypeScript with Deno 2.9.7, C# with
the .NET SDK 10.0.302, Python 3.12.10 without mypy, Rust), all run and passed the same day on
Windows. **Not run:** `bash scripts/check.sh` on Linux or macOS, CI on GitHub, actionlint and
ShellCheck (not installed).

Earlier results: 505 at the end of the SyntaxDesk modernization (2026-12-11, before the last CI
fixes added 2); 495 after its Phase 4 (v0.3.0 Phase 3 ended at 444 passing; Phase 4 added settings persistence, custom indentation,
XML/YAML/TypeScript highlighting and the Windows resource tests. Earlier: v0.2 Phase 3 ended at 206, Phase 4 at 313; +47 for update checking and the GUI argument fix; +6
regression tests for development-build detection, update steps and the GUI previews/wrapping), across
17 test binaries plus doctests. The 2 ignored tests are opt-in
checks that need external tools (Deno; the downloaded JSONPath compliance suite). Both were run
and passed on 2026-12-02, see below. CI runs the same suite on Ubuntu 24.04, Windows and macOS
(`.github/workflows/ci.yml`). Results from those runners exist only on GitHub and were not
observed in this session. Organization rules are in
[ADR 0008](architecture/decisions/0008-test-organization-and-enforcement.md); commands for
running subsets are in [DEVELOPMENT.md §7](DEVELOPMENT.md#7-testing).

## Test inventory

### `jsonfmt-core`: 229 unit + 86 integration (5 of them opt-in) + 10 doctests

| Level | Where | Count | Covers |
|---|---|---|---|
| Domain unit | `src/domain/mod.rs` | 11 | option defaults; parsing of indent/format/CSV policy; error categories → exit codes; limits; `with_trailing_newline`; domain-import rule (kept from v0.1.0) |
| Error messages | `src/domain/errors.rs` | 3 | exact user-visible text of every `DomainError` variant, I/O error wording, category names, byte formatting |
| Serialization | `src/domain/serialize.rs` | 5 | 2/4/tab indent, recursive sort, input order, escaping, exact numbers, top-level primitives |
| Conversions | `src/domain/convert/{xml,csv,yaml}.rs` | 7 + 8 + 4 | mapping tables, escaping, invalid XML names, unrepresentable characters with JSON path, CSV quoting, sparse rows, formula policies, single-column empty cells, YAML quoting and indentation |
| JSON path | `src/domain/json_path.rs` | 1 | `$`, `.key`, `[i]`, `["odd key"]` |
| Type generation (v0.2.0) | `src/domain/generate/{infer,typescript,schema}.rs` | 4 + 7 + 4 | shape merging (optional fields, unions, integers), TypeScript names/quoting/nullability/determinism, schema types/required/items/unions/sorting |
| JSONPath (v0.2.0) | `src/domain/query/{parse,eval,mod}.rs` | 4 + 4 + 6 | RFC 9535 grammar (accepted and rejected queries with positions, length and nesting limits), slices, indexes, comparison semantics, **RFC 9535 Table 2**, filters/functions, normalized paths, output and step bounds |
| Exact numbers (v0.2.0) | `src/domain/number.rs` | 4 | value equality across spellings (`1` = `1.0` = `1e0`), exact ordering beyond f64, huge exponents |
| Diff (v0.2.0) | `src/domain/diff.rs` | 7 | identical documents, added/removed/changed/nested, null vs missing, type changes, positional arrays, value shortening, JSON Patch, path escaping |
| Outline, tokens (v0.2.0) | `src/domain/{outline,syntax}.rs` | 3 + 4 | windowed children, previews, key labels; every token class, escapes, invalid text, char-boundary ranges |
| XML, YAML, TypeScript tokens (v0.3.0) | `src/domain/syntax/{xml,yaml,typescript}.rs`, `tests/syntax.rs` | 3 + 4 + 3 unit, 3 integration | tags, attributes, entities, comments, declarations; keys, scalars, anchors, comments, block indicators; keywords, types, comments, strings; **malformed, truncated and arbitrary text never panics** and every range lies on a character boundary; the golden XML, YAML and TypeScript outputs tokenize without an invalid span |
| Update rules (v0.2.0) | `src/domain/update/{mod,install,report}.rs`, `src/application/update.rs` | 8 + 7 + 2 + 4 | SemVer 2.0.0 precedence chain, invalid versions, channels (stable/pre-release, drafts never offered), defensive GitHub response parsing (foreign URLs, unsafe tags and asset names, digests, dates, **control characters stripped from notes**, size limit), error kinds and messages; platforms, installation-method classification (installer, portable, deb, app, CLI archive, Homebrew, WinGet, development), **a desktop installation never gets the CLI archive**, asset names, missing assets, manual steps; report and `--json` shape; checker with a fake source incl. configured timeout |
| Update transport (v0.2.0) | `src/infrastructure/update.rs` | 12 | against a **local mock HTTP server**: request carries no cookies, auth or body; 404/403 rate limit/429/500; wrong content type; body over 2 MiB; **timeout**; **refused connection = offline**; non-HTTPS addresses refused; dpkg file lists; layout facts from real files; the test binary is detected as a development build; Cargo output directories recognized in every layout (incl. `build/<pkg>/<hash>/out`) and look-alike folders rejected |
| Use cases with fakes | `src/application/use_cases.rs` | 13 | each use case: success, empty input, parse-error propagation, size limit, converter dispatch, unknown target; fakes record calls |
| Commands, dispatcher | `src/application/{commands,context}.rs` | 1 + 3 | command contracts; `Send + Sync + Clone`, advertised targets, routing |
| Composition | `src/composition.rs` | 1 | `AppContext::new/default/with_limits` wiring |
| Parser | `src/infrastructure/json_parser.rs` | 14 | locations (character columns), duplicate keys (small and hashed objects, escaped spellings), depth/size limits, numbers, escapes, unclosed-construct diagnostics, escaped quote at string end |
| Filesystem | `src/infrastructure/fs.rs` | 6 | decoding (BOM, UTF-16, NUL, invalid UTF-8), bounded and failing streams, file errors, atomic write / no-clobber / permissions |
| Port adapters | `src/infrastructure/adapters.rs` | 3 | adapters forward to the domain functions and report their targets |
| End to end | `tests/engine.rs` | 14 | real `AppContext`: **golden files** for every valid fixture × 8 outputs (incl. `.ts`, `.schema.json`); XML well-formedness (quick-xml); YAML round trip (serde_yaml_ng); CSV parse-back (csv); every invalid fixture → *invalid input*; Phase 1 order regression |
| Edge cases, limits | `tests/edge_cases.rs` | 6 | unicode/escapes across operations, depth boundaries, 1,000,000 `[` without stack overflow, size limit on every command, 29 malformed documents, 10 MB document |
| Properties / fuzzing | `tests/properties.rs` | 13 | format/minify preserve values and are idempotent; `minify(format(x)) == minify(x)`; sort is order-independent; XML always well-formed or a typed error; YAML round-trips; CSV round-trips flat string records exactly; CSV never emits an unescaped formula; arbitrary bytes/strings/mutated documents never panic; **v0.2.0:** a generated schema is meta-valid and accepts its sample; applying the diff's JSON Patch to the left document yields the right one |
| Type generation (v0.2.0) | `tests/generation.rs` | 4 + 1 opt-in | every fixture and sample: schema valid against the draft 2020-12 meta-schema and accepting its sample (independent `jsonschema` crate); schemas reject other shapes; determinism; TypeScript structure. Opt-in: **`deno check`** type-checks every generated file and assigns each sample to its `Root` type |
| JSONPath compliance (v0.2.0) | `tests/jsonpath_cts.rs` | 1 opt-in | the official JSONPath Compliance Test Suite: **672 passed, 0 failed, 66 skipped** (`match`/`search`) on 2026-12-02; against the suite as of 2026-12-11: **681 passed, 2 failed, 70 skipped**: two new cases (whitespace inside a singular-query segment of a filter must be rejected) exposed a parser gap, fixed under task 1059 (2026-12-16): **683 passed, 0 failed, 70 skipped** against the pinned suite (upstream revision `9c3681e0822c4ac3c806c5c9b07c3737bc7d82be`, `cts.json` SHA-256 `9041d15d892e65c6ded600581abed3c2fa988c3987e4dff91db90e5a2eede858`), with regression tests in `domain/query/parse.rs`, `domain/query/mod.rs` and `tests/cli.rs`; a probe that reversed result order produced 140 failures, proving the harness checks results |
| Architecture | `tests/architecture.rs` | 7 | crate rules on the real `cargo metadata` graph (incl. **only the approved HTTP client `ureq` + rustls, only as a dependency of the core**; every other HTTP/TLS crate banned), core layer rules (no network client in domain/application; `ureq` only in `infrastructure/update.rs`; the release source built only in `composition.rs`), **front ends create the update checker only in their update paths**, CI runs the gate on the whole workspace; negative tests prove the checkers fail on violations |
| Update assets (v0.2.0) | `tests/update_assets.rs` | 3 | a response in the exact GitHub API shape (`fixtures/update/github-releases.json`: draft, pre-release, stable with all 12 files) is read correctly; every supported platform × installation method finds its file; asset names equal the BUILD.md "Release assets" table and the patterns in `verify-release-assets.sh` |
| Release workflows (ADR 0013, 0014, 0019) | `tests/release_workflows.rs` | 12 | the workflow files as text (comments ignored): `release.yml` only on tag pushes and by hand, without secrets, environment or write access, tag and `main` checks, attestations only for tag runs; `release-sign.yml` only on completed `Release` runs, empty default permissions, gate conditions, provenance pinned to tag and commit, signing secret used once and only in the `release`-environment `sign` job, draft never published; `publish-release.yml` manual, confirmed, environment-gated; no `pull_request_target`; every action pinned to a full commit SHA; gate requires `ci-passed` and, for final tags, `rc-validated`; verify checks digests and provenance before any extraction; sign and draft check the pinned digest; draft extracts nothing and gets the write token only in its `gh` steps; no cache, `--run` or execution from `dist/`; `.github/CODEOWNERS` covers the release security files; `REQUIRED_CI_JOBS` equals the Gate 0 required checks; the committed `packaging/release-signing/jsonfmt-release-signing.pub.pem` holds a public key only and is the single `.pem` exception in `.gitignore`; no archive or package listing (`tar -t`, `dpkg-deb -c`, …) is piped into `grep -q` or `head`, which fails under `pipefail`; task 1126: no job on `ubuntu-22.04`, both Linux builds (release `build-linux`, CI `packages-linux`) in an `ubuntu:22.04` container on `ubuntu-24.04` with `check-glibc.sh 2.35` on both binaries and the verifier with GUI launch, the Docker-based `.deb` test and `install.sh` end to end on the runner, `assemble` waiting for both Linux jobs, asset names and Depends steps kept; task 1127: CI runs on every pull request and push without a path filter, the required jobs have no job-level `if` or `needs`, the compliance suite weekly and by hand in CI, pinned by revision and SHA-256, and an unconditional `release.yml` `compliance` job that `assemble` needs; `CI result` waits for every CI job and `scripts/ci-result.sh` lists exactly those jobs |
| v0.3.0 domain (Tasks 1128–1136) | `src/domain/{jsonl,repair,patch,redact}.rs`, `convert/jsonl.rs`, `generate/{names,csharp,python,rust}.rs`, `infer.rs` | unit | JSON Lines splitting (LF/CRLF, final newline, blank lines); the four repairs, unterminated constructs, error mapping to the original, columns on one long line; RFC 6902 and RFC 7396 appendix A, atomicity, pointers, bounded copies; redaction depth, case, overlaps, `$`; generator naming, keywords, nullability, wide integers |
| v0.3.0 importers (Tasks 1132, 1133) | `src/infrastructure/{csv_import,yaml_import}.rs` | 6 + 6 | CSV header, types, delimiters, ragged rows and duplicate headers, strict quoting, JSON number grammar, depth; YAML core schema, numbers, tags, keys, documents, anchors and the alias limit, error locations without values |
| v0.3.0 integration | `tests/transformations.rs` | 11 | JSON Lines, repair, patch, redaction, CSV and YAML import, and `supported_sources` through the real `AppContext`. Also in `tests/properties.rs` (now 19): JSON Lines round trip, repair conservative and idempotent, redaction never shows the original values, YAML and CSV import round trips; the diff's JSON Patch is applied by the production patch code. `tests/engine.rs` goldens add `.jsonl`, `.cs`, `.py`, `.rs`; `tests/generation.rs` adds three opt-in compile checks (`dotnet build`, Python, `cargo`) |
| Documentation | `tests/docs.rs` | 2 | every relative Markdown link and `#anchor` in the repository resolves |
| Doctests | `lib.rs`, `composition.rs`, `domain/{mod,entities}.rs`, `domain/query/mod.rs`, `domain/syntax/{mod,xml,yaml,typescript}.rs` | 10 | public API examples compile and run (v0.3.0 added `InputFormat::from_file_name`) |

### `jsonfmt-cli`: 19 unit + 49 integration

| Level | Where | Count | Covers |
|---|---|---|---|
| Unit | `src/{args,run,io,failure,update}.rs` | 3 + 4 + 4 + 1 + 3 | clap consistency, help lists every core format, exit-code table; stdout/stderr separation, terminal-stdin guard; input sources, broken pipe, stdout failure, destination checks; failure → stderr line + exit code |
| Black box | `tests/cli.rs` | 32 | runs the **compiled `jsonfmt`** with `DISPLAY`/`WAYLAND_DISPLAY` removed: help/version, every usage error (exit 2), stdin/file/`-`, options, CRLF, primitives, validate (single, batch, quiet), every invalid fixture (exit 1), BOM/UTF-16/invalid UTF-8, exit codes 1–5, 64 MiB+1 stdin, `-o` create/refuse/`--force`, failed run leaves file intact, input = output conflict, unwritable destination, golden conversions, CSV policies, Phase 1 regression; **v0.2.0:** TypeScript/JSON Schema targets and aliases, `query` (matches, `--paths`, no match, options, files, overwrite protection, invalid queries exit 2 without reading input), `diff` (exit 0/6 with the report on stdout and an empty stderr, text, JSON Patch, stdin, errors naming the file, overwrite and input protection), jq syntax rejected (exit 2) |
| Update command (v0.2.0) | `tests/update.rs` | 7 | the compiled `jsonfmt` against a **local mock of the GitHub API** (debug-only `JSONFMT_UPDATE_URL`; skipped under `--release`): newer version, notes and steps without installing anything, up to date, drafts and pre-releases not offered on stable, `--pre`, `--json` fields, offline/timeout/HTML/non-list/503/403 → exit 3 with stdout empty, **`format`, `minify`, `validate`, `convert`, `query`, `diff`, `--help`, `--version` make no connection**, usage errors exit 2 |
| CLI ↔ core parity | `tests/parity.rs` | 1 (528 cases) | every valid/invalid fixture (24) × 22 option sets (incl. the new targets and three queries): stdout = core output + newline; failures give the same exit code and message |
| v0.3.0 commands | `tests/cli.rs` (9 new), `tests/parity.rs` (4 new option sets) | | `repair` (exit 0/6 with `--check`, report on stderr), `patch` (JSON and Merge Patch, atomic, errors name the patch), `redact` (count only), JSON Lines by extension and flag, `--to jsonl` rules, CSV and YAML import, the C#, Python and Rust goldens and aliases, help lists the new commands |

### `jsonfmt-gui`: 229 unit (binary crate) + 4 integration

| Level | Where | Count | Covers |
|---|---|---|---|
| State machine | `src/app/tests.rs` | 53 | every `Message`; emitted `Effect`s; stale-result protection (edit during run, superseded job, cancel); unsaved-work confirmations; overwrite confirmation; large-file preview; clipboard and toolbar paste (replace, idempotent, confirmation); shortcuts; themes; Phase 1 regression through every input path; **v0.2.0:** query (trimming, options, invalid/empty, no match, stale), tree view (build off-thread, toggle, show more, collapse, pane switch, stale rebuild, never modifies the input), compare (file and clipboard, errors name the document, stale result discarded), output highlighting language |
| Update dialog (v0.2.0) | `src/app/tests.rs` (`updates`) | 8 | no check at start-up; About opens without checking; check runs as an effect (off-thread), one at a time; channel opt-in per dialog and not remembered; offline/timeout/bad response/rate limit/crash shown (a crash is not called a network error); **closing or Esc abandons a running check, stale results ignored**; links open only for release addresses; the dialog is modal |
| Shell (v0.3.0) | `src/app/tests.rs` (`shell`) | 20 | tool switching keeps input, unsaved state, output and a running job; stale results still rejected; cancel; converter tools set the target; search and Enter; collapsible groups; Cmd/Ctrl+K and +B; auto-collapse and narrow sidebar; split ratio clamped to 25–75 %; menus (open, Esc, a shortcut closes them); Settings/shortcuts dialogs are modal; Exit; cursor column counts characters (UTF-8); input statistics; select all |
| Workspaces (v0.3.0) | `src/app/tests.rs` (`workspaces`) | 17 | Validator verdict only after the job finishes, line/column, none after cancel/supersede/crash; Diff/JSON Patch views (patch equals the core's), copy/save/write use the shown view, patch indentation, another operation ends the comparison, stale after edit, failed comparison keeps the output; switching tools keeps verdict, comparison and view; *Tree view* routing and rebuild only on request; converter actions; CSV formula policy unchanged; previous-operation labels; toolbar fit at 1440/1280/1100/640 px; Tools menu opens JSONPath |
| Shell building blocks (v0.3.0) | `src/tools.rs`, `src/ui/{dropdown,icons}.rs`, `src/theme/` | 5 + 2 + 5 + 11 | registry matches the engine, unique tools, search, per-tool options; menu placement stays in the window; icon font; token contrast and styles |
| State values | `src/app/state.rs` | 3 | every confirmation prompt, theme labels, activity labels |
| GUI ↔ core parity | `src/worker.rs` | 3 | the worker produces exactly the golden outputs (incl. TypeScript/JSON Schema) for **every** valid fixture; same error categories as the CLI |
| View | `src/view/tests.rs` | 13 | widget tree builds in every UI state, every shell state and every tool's workspace, toolbar and result panel; primary actions name their output; the More menu holds exactly what the narrow toolbar hides; the Tools menu reaches every workspace action (tools, collapsed and narrow sidebar, menus, dialogs, stacked and compact layouts), incl. query results, comparison, tree view in both themes and scrolled (only the viewport's rows are built); labels; Ctrl+V is a single editor paste |
| Tree state (v0.2.0) | `src/tree.rs` | 7 | expand/collapse, remembered nested expansion, chunks of 500 with show-more, scalar roots, viewport window, label/preview bounds, **1,000,000-element document stays bounded** |
| Highlighting (v0.2.0; XML/YAML/TypeScript in v0.3.0) | `src/highlight.rs` | 7 | **WCAG AA contrast ≥ 4.5:1 for every color on the light and dark editor backgrounds**, distinct colors, JSON/diff/plain and XML/YAML/TypeScript classification, truncated lines safe in every language, bold invalid text, changed-line tracking |
| Task errors (v0.2.0, Task 1100), browser links | `src/effects.rs` | 2 + 1 | a crashed worker is `TaskError::Crashed`, not an I/O error; engine errors keep their category; a real panicking worker thread is reported as a crash |
| Launch, shortcuts | `src/{launch,shortcuts}.rs` | 4 + 6 | `jsonfmt-gui [FILE]` arguments, refusal of **every** CLI subcommand (incl. `query`, `diff`, `update`; regression) with the list checked against the CLI's `CommandArgs`; shortcut table with the platform command key, Cmd/Ctrl+K and +B, no duplicate bindings |
| Preferences (v0.3.0, Phase 4) | `src/preferences.rs`, `src/app/tests.rs` (`persistence`) | 9 + 11 | only the six remembered values are written; tolerant reading (invalid values keep their defaults, partially corrupted files keep every valid line, missing, oversized, unreadable and non-UTF-8 files); a save replaces the file, a failed save keeps the previous one and concurrent saves end with the newest; locations on every platform; one debounced save per burst, save on close, Reset to defaults; responsive auto-collapse is not persisted; documents, file names and clipboard never reach the file |
| Indentation (v0.3.0, Phase 4) | `src/app/tests.rs` (`indentation`) | 6 | defaults unchanged; every width 1–16 formats with that width, widths outside the range ignored; Custom keeps the width and a preset leaves Custom; the width reaches conversion, generation, query and JSON Patch; Custom works inside the Settings dialog (persistence is in the row above) |
| Highlighting language (v0.3.0, Phase 4) | `src/app/tests.rs` (`highlighting`) | 3 | every target is highlighted as what it produces; a conversion keeps its format when the target changes while it runs; a previous operation's output keeps its highlighting |
| v0.3.0 tools and Find/Replace (Tasks 1128–1137) | `src/app/tests.rs` (`transformations`, `find_and_replace`), `src/app/state.rs` (`find_tests`), `src/highlight.rs`, `src/shortcuts.rs`, `src/worker.rs` | 11 + 6 + more | new tools route to the engine; repair *Use as input* with confirmation; patch from file and clipboard; redaction fields validated, count-only status, never persisted; opening `.jsonl`/`.csv`/`.yaml` selects the tool; Find order and wrap, selection as query, Replace and Replace all with the "cannot be undone" confirmation, preview refused, cap at 10,000; matches highlighted bold; Find shortcuts without conflicts; the worker matches the CLI for the new operations |
| Windows resources and icons (v0.3.0, Phases 4–5) | `tests/resources.rs` | 4 | the Windows executable embeds every `icon.ico` image and SyntaxDesk version information (Windows only); window icon RGBA shape; packaging keeps the identifiers (bundle id, binaries, Debian package `json-formatter`, per-user installer) and points at the new icons and the NSIS template; the installer sidebar and header artwork are configured and use the Modern UI bitmap format |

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
on every run. **Commit that file.** It holds two seeds: the single-column CSV case found in
Phase 3, and the diff/patch member-order case found by GitHub CI run #50 (2026-12-17). A coverage-guided `cargo-fuzz` target is not included (it needs nightly Rust).

## Coverage

Measured with `cargo-llvm-cov` 0.9.2 (`cargo llvm-cov --workspace --locked --summary-only`; setup
in [DEVELOPMENT.md](DEVELOPMENT.md#coverage)). Baseline on Windows 11, 2026-11-21:

| Scope | Lines | Regions |
|---|---|---|
| Workspace, start of Phase 3 | 84.93% | 85.65% |
| Workspace, end of Phase 3 | 93.30% | 93.41% |
| Workspace, end of Phase 4 (2026-12-02) | 94.05% | 93.72% |
| **Workspace, v0.2.0 feature freeze (2026-12-04; exact CI command, 360 tests without doctests)** | **94.10%** | **93.97%** |

| Module | Lines | Note |
|---|---|---|
| core: use cases, adapters, composition, limits, JSON path, fakes | 100% | |
| core: errors 99.6%, convert 98–99%, serialize 98.5%, parser 93.8%, entities 93.1% | | |
| core: `infrastructure/fs.rs` | 87.7% | uncovered: failures of temp-file creation, `fsync` and rename, which need a failing disk |
| CLI: all modules | 93–100% | |
| GUI: `app/`, `worker.rs`, `shortcuts.rs`, `launch.rs` | 95–100% | |
| GUI: `view.rs` (v0.2.x; now `view/`, not re-measured) | 89.3% | the `responsive` layout closure runs only at layout time |
| core v0.2.0: `outline`, `syntax`, `number`, TypeScript 100%; diff 98.6%; schema 98.9%; infer 97.1%; query evaluator 92.9%, parser 86.9% (error branches); update rules 95.6%, checker 90.0% | | |
| GUI v0.2.0: `highlight.rs` 100%, `tree.rs` 99.1% | | |
| GUI: `effects.rs` | 22.7% | only `settle` is unit-tested; iced runtime wiring, dialogs and clipboard need a live window |
| GUI: `main.rs` | 0% | iced application wiring; covered by the manual GUI smoke test |

The integration tests that run the CLI binary are included (cargo-llvm-cov instruments spawned
workspace binaries). There is **no coverage threshold** yet. CI uploads an lcov report
(job `coverage`, informational).

## Other automated checks

| Check | Command | Status |
|---|---|---|
| Formatting, lints, tests, build | `scripts/check.sh` / `pwsh scripts/check.ps1` | pass locally (Windows; Git Bash, PowerShell 7) |
| Build storage maintenance | `bash scripts/test-clean-target.sh` and `pwsh scripts/test-clean-target.ps1` (also Windows PowerShell 5.1), both in `check -Full`. Fake repositories in temporary folders, never the real `target/`. Covered: report, summary and warning; usage errors; dry run; confirmation; selective, incremental and `all` cleanup; repeated runs; unknown folders; links and junctions at the top level and nested; the run lock, stale locks, running build tools and held Cargo lock files; folders in use and leftover trash; a missing `target/`. Also `--post-release` with fake `gh`/`git`/verifier: each failing check removes nothing, and a verified release is cleaned. Also `check -Full -CleanAfter`: passed, failed, skipped-step and interrupted runs. The PowerShell suite also checks that both variants plan the same folders | **pass locally (Windows, 2026-12-18)**: Bash 89/89 (Git Bash), PowerShell 7 and 5.1 90/90 each. Linux/macOS behaviour **not run** (no Linux or macOS machine; CI runs ShellCheck and `bash -n` on the scripts only). `-PostRelease v0.3.0 -DryRun` verified the real published release |
| Rustdoc | `cargo doc --workspace --no-deps --locked` with `RUSTDOCFLAGS=-D warnings` | passes locally; CI lint job |
| Supply chain | `cargo deny check advisories bans licenses sources` | CI job `cargo-deny` |
| CLI smoke (Bash) | `RUN_WITHOUT_DISPLAY=1 scripts/smoke-cli.sh target/debug/jsonfmt` | passes locally (Git Bash) |
| CLI smoke (PowerShell) | `scripts/smoke-cli.ps1 -Bin target\debug\jsonfmt.exe` | passes locally in PowerShell 7 **and** Windows PowerShell 5.1 |
| Headless Linux | CI job `headless`: no GUI libraries installed, `cargo tree` boundary, `ldd`, smoke without `DISPLAY` | defined; runs on GitHub |
| MSRV | CI job `msrv` (1.92) | defined; runs on GitHub |
| Coverage | CI job `coverage` (lcov artifact) | runs on GitHub (green on `main`, 2026-12-04); informational |
| Release scripts | CI job `release scripts`: ShellCheck (errors), `test-release-tag.sh` (85 tag/draft/main-ancestry/CI/candidate cases against a fake `gh`: 404 with and without repository access, lightweight/annotated/nested tags, matching and mismatching commits, 401/403/429/500/502, network failure, invalid JSON, malformed ids, JSON error bodies on stdout; `on-main`: ahead/identical accepted, behind/diverged/foreign merge base/unknown status/404/500/network refused; `ci-passed`: all 8 required jobs green (optional job may fail), no run, missing/failed/skipped/running/duplicated/look-alike job, 403, network refused; `rc-validated`: candidate at the commit with a successful run (lightweight, annotated, later rc) accepted, other commit, no candidate, look-alike tag, another candidate's run, no successful run, 500, network, rc tag as final refused), `test-ci-changes.sh` (72 cases, task 1127: a pull request skips the packaging jobs only when every changed file is a listed document that never reaches a build; core, CLI and GUI sources, manifests, assets, packaged documents, scripts, workflows, build configuration and new files run them; an empty or unreadable diff, push, weekly and manual runs always run them; renames count with both paths, via a fake `git`), `test-ci-result.sh` (39 cases for `scripts/ci-result.sh`, the `CI result` job: all green, intended skips, failed required and packaging jobs, cancellations, failed prerequisites with skipped dependants, unexpected skips, missing and unknown jobs), `test-release-verify.sh` (59 cases with fake `hdiutil`, fake GUI programs and, since task 1126, a fake `objdump` for `check-glibc.sh`: highest version up to the 2.35 floor passes, newer versions fail and are named, numeric comparison (2.10 > 2.9), no `GLIBC_` reference, unreadable or missing binary and usage errors fail; `.deb` listings with and without `./`, BSD layout, missing files, wrong modes, symlinks; disk images with and without a licence agreement, failed conversion, corrupt image, failed `hdiutil verify`, detach and cleanup; GUI that keeps running, panics with 101, or exits at once; `package-dmg.sh` with fake `codesign`/`ditto`/`hdiutil`: first-try success, two failures then success, a permanent failure after exactly 3 attempts with no partial image left, the attempt limit, other output files untouched; also run on macOS by `test (macos-latest)`, where the Linux-only `timeout` launch mode is a visible SKIP), `test-installer-smoke-lib.ps1` (11 cases, Windows PowerShell 5.1 and 7: exit codes with and without output on stdout/stderr; run by `test (windows-latest)`), `check-version.sh`, `release-notes.sh`, Linux CLI archive → `checksums.sh` → `verify-release-assets.sh --run` | defined; runs on GitHub. The scripts were run locally in Git Bash (below) |
| Installation scripts and release signing (ADR 0013) | `bash scripts/test-install.sh` (99 cases for `install.sh` with fake `uname`/`getconf`/`sysctl`/`id`/`hdiutil`/`ditto`/`xattr`/`ldconfig`, a temporary `HOME` and throwaway keys: Linux and macOS layouts, the 0.2.1 asset names, upgrade, failed upgrade keeps the old version, mode switch refused, uninstall removes only managed files and keeps user files and folders that are not JSON Formatter, foreign files not replaced, tar entries that would escape the install folder (`..`, absolute paths, symbolic links) refused before extraction, tampered package, edited `SHA256SUMS`, other key, missing/empty signature, wrong version, unconfigured key, key override without a test source refused, old glibc, musl, arm64 Linux, root, missing Linux GUI libraries reported with `apt`/`dnf` commands and nothing installed (`--cli-only` unaffected), the library list equal to the `.deb` Depends, quarantine kept/removed only for the installed app and not implied by `--yes`, Rosetta); `bash scripts/test-release-signing.sh` (59 cases: key script refuses paths inside the repository, also with different letter case, inside any Git working tree, and overwrites; owner-only permissions; embeds the key preserving LF/CRLF; `sign-release.sh` refuses missing/garbage/foreign keys and malformed `SHA256SUMS`, never prints the key, removes its temporary key file after failure and success; the asset contract: unsigned 12-file and signed 14-file sets, extra, duplicate, malformed, empty entries, foreign signature, foreign attached key, manifest platform field, Windows SKIP of the extracted executable bit; install with the embedded key); `scripts/test-install.ps1` (54 cases in Windows PowerShell 5.1 and PowerShell 7: CNG verification of openssl signatures incl. 64 fresh signatures, malformed/RSA keys, PATH helpers (case, trailing `\`, `%VAR%`, duplicates, idempotent add/remove), refusals before any change, unsafe zip entries, **session isolation**: run with `iex` inside a caller session, a failure is reported but does not end the session, and the caller's `$ErrorActionPreference`, strict mode, `$ProgressPreference`, variables, functions and `[Net.ServicePointManager]::SecurityProtocol` are unchanged; on GitHub runners also a real `-CliOnly` install/reinstall/uninstall with PATH checks) | **pass locally 2026-12-06** (Windows 11: Git Bash with bash and with dash as `sh`; Windows PowerShell 5.1 and PowerShell 7.7; the PATH-writing cycle is skipped off CI). CI: `release scripts`, `test (macos-latest)`, `test (windows-latest)`; not yet run on GitHub |
| Installation scripts end to end | `release.yml` build job: `scripts/test-install-e2e.sh` (macOS, Linux) and `scripts/test-install-e2e.ps1` (Windows) with the target's real packages | defined; **never run** (needs a manual `Release` run) |
| Linux glibc floor (task 1126) | `release.yml` `build-linux` and CI `packages (x86_64-unknown-linux-gnu)`: both binaries are built in an `ubuntu:22.04` container and `scripts/check-glibc.sh 2.35` fails on any newer `GLIBC_` symbol version | rehearsed locally in Docker (2026-12-16, see IMPLEMENTATION_STATUS 1126); **not yet run on GitHub** |
| Linux `.deb` on a clean system | `release.yml` `linux-host-checks` (and CI `packages (Linux runner checks, …)` since task 1126): `scripts/test-deb-clean.sh` installs the `.deb` in a clean `ubuntu:22.04` container with only its declared Depends, checks linked and `dlopen` libraries and starts the GUI under Xvfb | defined; **never run** (needs Docker on a Linux runner; not run locally) |
| Release assets (Windows x64) | the `release.yml` steps run by hand: `package-cli.sh`, `package-portable.sh`, cargo-packager NSIS, `checksums.sh`, `verify-release-assets.sh --run --gui` | **passed locally 2026-12-03**: 22 checks, 2 SKIP (installer contents need 7z; checksums before generation), then checksums OK (also via PowerShell `Get-FileHash`). Negative runs: extra file, tampered asset and wrong-architecture binary are all reported as FAIL |
| Release assets (Linux, macOS) | `release.yml` `build` + `assemble` | defined; **never run**: needs a manual `Release` run |
| Installer smoke | `release.yml`: Windows `scripts/smoke-installer-windows.ps1`, Linux `.deb` + Xvfb GUI launch; macOS `.dmg` mounted and run by the verifier | defined; runs in the manual `Release` workflow (not yet run). Not run locally: it changes the user PATH |
| Windows installer migration (v0.3.0, ADR 0016) | CI job `installer-windows`: `scripts/test-installer-migration-windows.ps1` against the published v0.2.1 setup, downloaded and checked against the signed `SHA256SUMS` with the repository key: fresh install (files, uninstall entry, Start menu and desktop shortcuts, `jsonfmt` on PATH once, first launch writes no settings, uninstall), `/NS` without shortcuts, upgrade from v0.2.1 (old install removed, unrelated folder and uninstall entry kept), unexpected folder or publisher, missing or failing old uninstaller, incomplete new install (a locked file: v0.2.1 kept, warning, second run completes), reinstall, uninstall keeps preferences; then `scripts/capture-installed-branding-windows.ps1` (screenshots, review artifact, informational) | defined; **not yet run** (needs the branch on GitHub). The NSIS error-flag behaviour it relies on was checked locally with a minimal installer |
| Desktop packages (v0.3.0) | CI job `packages`: the `.deb` and both macOS `.app`/`.dmg` built with the release scripts, `verify-release-assets.sh --run --gui`, Debian package name, desktop file `Name`/`Icon`, hicolor icons, Linux portable icon, `.deb` install/launch/remove under Xvfb, macOS bundle id, bundle name, `.icns`, DMG volume name. Unsigned, nothing uploaded | defined; **not yet run** |
| WinGet manifests | `winget validate` | rendered manifests validated locally (winget 1.30) |
| Homebrew | `packaging.yml`: local-tap install, `brew test`, cask install/uninstall | defined; needs a published release |

## Benchmarks

See [BENCHMARKS.md](BENCHMARKS.md): `cargo run --release -p jsonfmt-core --example bench`.

## Manual GUI smoke test

GUI rendering is not automated: there is no reliable headless GUI automation. Before a release,
run the procedure below on each platform **with the release candidate's downloaded packages**
(not a local build) and fill in a copy of [RC_TEST_RECORD.md](RC_TEST_RECORD.md). Gate 3 of
[RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md) refers to these steps.

**Platforms:** Windows 10 or 11 x64 · Ubuntu 22.04 or newer (or Debian 12+), once in an X11 and
once in a Wayland session · macOS on Apple Silicon · macOS on Intel (if a machine is
available; otherwise record it as not tested).

**Test data:** `fixtures/valid/people.json` and `fixtures/invalid/` from the repository (or
the release's source archive). Large file (about 7 MB, a 1,000,000-element array):
`{ printf '['; seq -s, 1 1000000; printf ']'; } > big.json` (Linux/macOS) or
`'[' + ((1..1000000) -join ',') + ']' | Set-Content -NoNewline big.json` (PowerShell).

### Installation and first launch (I1–I6)

| ID | Step | Expected |
|---|---|---|
| I1 | Download the package and `SHA256SUMS`; verify the checksum and run `gh attestation verify <file> --repo ZuhaibSohail163/jsonfmt` | checksum `OK`; attestation verified, signer workflow `.github/workflows/release.yml` |
| I2 | Install: Windows `…-win-x64-setup.exe`; Linux `sudo apt install ./….deb` (on a minimal Ubuntu 22.04 or Debian 12 too: `apt` must pull in every library the app needs); macOS open the `.dmg`, drag the app to *Applications* | installs without errors; Windows needs no administrator prompt |
| I3 | First launch | the documented warning appears and the documented procedure allows the app ([TROUBLESHOOTING.md](TROUBLESHOOTING.md#installation)): SmartScreen *More info → Run anyway*; macOS *Privacy & Security → Open Anyway*. Record the exact wording of the warning |
| I4 | Versions: `jsonfmt --version` in a **new** terminal (macOS: the path inside the app), and *Help → About JSON Formatter* | both report `0.2.0`; on Windows and Linux `jsonfmt` is found on PATH |
| I5 | Portable archive (Windows, Linux) and CLI-only archive (every platform): extract, run `jsonfmt-gui` / `jsonfmt --version` from the extracted folder | starts; version `0.2.0`; macOS CLI from a browser download needs the documented step |
| I7 | From v0.2.1, installation script on each OS ([INSTALL.md](INSTALL.md)): download and read the script, run it interactively, then `jsonfmt --version` in a new terminal and start the app; run it again (upgrade path); `--uninstall` / `-Uninstall`. Also: `--cli-only` / `-CliOnly`; an upgrade from a 0.2.0 install; Windows: the one-step `irm … | iex` form in an open PowerShell 5.1 and 7 window, with a deliberate failure (for example `-Version 0.0.1`), after which the window stays open and usable; Linux: the app mode on a system without `libxkbcommon-x11-0` (lists the missing packages, installs nothing), X11 and Wayland sessions. macOS also: download the `.dmg` with a **browser**, open it, copy the app and start it | signature and checksum reported as verified; app and CLI work; no duplicate PATH entry; uninstall removes them. macOS browser download: no "damaged" message, *Open Anyway* is offered (record the wording). Windows: the error is shown and the session continues; record whether SmartScreen appears for the script-run installer. Linux: the `apt`/`dnf` command lists exactly the missing packages |
| I6 | Uninstall: Windows *Settings → Apps*; Linux `sudo apt remove json-formatter` (the published package name); macOS move the app to the Trash | program and Start-menu/desktop entry removed; on Windows the PATH entry is gone in a new terminal; on Linux `command -v jsonfmt` finds nothing |

### CLI (C1–C3)

| ID | Step | Expected |
|---|---|---|
| C1 | `scripts/smoke-cli.sh jsonfmt` (Linux, macOS) or `pwsh scripts/smoke-cli.ps1` (Windows, new terminal after installing) | "CLI smoke test passed" |
| C2 | `jsonfmt update --check` and `jsonfmt update --check --json` (needs network; the repository must be public) | exit 0; reports the newest published release ("No release has been published yet" before the first one); never downloads or installs anything |
| C3 | Linux only: in a session without a display (`env -u DISPLAY -u WAYLAND_DISPLAY`), run `jsonfmt format` on a file | works; no display error |

### Desktop app (steps 1–16)

1. `jsonfmt-gui fixtures/valid/people.json`: the window opens, input is filled, and the title is `people.json — JSON Formatter`.
2. Cmd/Ctrl+Shift+F → formatted output, green "Format done". Cmd/Ctrl+Shift+M → minified output. Open a file from `fixtures/invalid/`, then Cmd/Ctrl+Shift+L (Validate) → red error with line and column.
3. Convert *to XML* and *to YAML* → output appears. Select CSV, choose "CSV formulas: reject", Convert → red error naming `$[2].name`.
4. Type in the input → output header shows "out of date"; the title shows "•".
5. Cmd/Ctrl+O → "Discard them?" dialog → Cancel keeps the text.
6. Save output → choose an existing file → "Replace it?" → Replace → the file contains the output and a trailing newline.
7. Copy output and paste it into another app. **Paste (replace)** replaces the whole input (after a confirmation if there are unsaved edits); Cmd/Ctrl+V in the editor inserts at the cursor.
8. Theme picker: System / Light / Dark are all readable; resize below 760 px → panes stack, and at the minimum width (480 px) every toolbar and tools button, the JSONPath box and *Dismiss* stay visible (rows wrap). Paste compact JSON (one long line without spaces) → it wraps inside the pane; nothing is hidden at the right edge.
9. Open `big.json` (above 2 MiB) → "Large file" notice saying the first 1 MiB is shown; the preview ends there; Format works; Save writes the full output.
10. Close the window with unsaved edits → confirmation → Cancel keeps the window.
11. Type `$[*].name` in the JSONPath box with `people.json` loaded → Enter → three names, "Query found 3 matches". Type `$[` → red error with position; nothing runs.
12. Convert *to TypeScript* and *to JSON Schema* → output appears; *Save output…* suggests `people.ts` / `people.schema.json`.
13. Copy a modified version of the input, then *Compare with clipboard* → colored `+`/`-`/`~` lines and a summary. *Compare with file…* with an invalid file → the error names the file.
14. *Tree view* → expand and collapse nodes; open `big.json` → *Show 500 more*; scrolling stays smooth; edit the input → "out of date".
15. Highlighting is readable in the System, Light and Dark themes; selection, cursor movement, copy and paste in the input behave normally.
16. *Help → Check for updates…* (with network): the dialog shows the installed version and, within 10 s, the result. While checking, the window stays responsive and *Cancel* closes the dialog. With the network off: a "could not connect" message and *Try again*. When an update exists: notes, the file for this installation type, *Download* opens the browser, *Copy link* works. *Help → About* does not contact the network. `jsonfmt-gui update` refuses with a pointer to the CLI and the Help menu.

### What GitHub Actions covers, and what needs a person

| Automated in the `Release` workflow (each native runner) | Needs an interactive desktop |
|---|---|
| release-profile tests; `--version` of both binaries; archive contents, permissions and extraction; architecture and Windows subsystem; `.deb`/`.dmg` metadata | the warning text and allow procedure (I3) |
| CLI smoke from every archive and package; GUI process starts and stays up for a few seconds (Linux under Xvfb) | everything the GUI draws or reacts to (steps 1–16), light and dark themes |
| Windows NSIS: silent install, PATH in a new shell, GUI start, reinstall, uninstall; Linux `.deb` install, GUI start under Xvfb, removal | Wayland and real X11 sessions; native file dialogs; clipboard |
| `SHA256SUMS`, `manifest.json`, exact 12-file set (14 with the signature files from v0.2.1), `SHA256SUMS.sig` against the committed key, provenance attestations; install scripts with the real packages (install, reinstall, uninstall; macOS code signature and quarantine) | Gatekeeper's behavior for a browser-downloaded, ad-hoc signed app (I7) | `gh attestation verify` from a user's machine (I1); the real update check (C2, step 16) |

### Results so far (local development builds, not release packages)

| OS | Result |
|---|---|
| Windows 11 x64 | Steps 1–2 verified by screenshot on 2026-11-21 (dark system theme). In Phase 3, `cargo run-gui -- <file>` opened the window with the file loaded (title checked). On 2026-12-02 the v0.2.0 window was launched with `people.json` and with an invalid fixture and captured (window only): the tools row, the Text/Tree switch and JSON highlighting in the dark system theme render correctly. A window-targeted interaction attempt (messages posted only to the test window, no global input) confirmed one click: Format produced highlighted output. Further clicks and all typed text did not take effect (iced ignores keyboard input in a window without real focus). **Steps 3–15 are therefore not verified by hand**; they are covered by automated state and view tests. The light theme was not viewed. |
| macOS | not yet run by hand (automated in the v0.2.0 release runs: disk image mounted, app run and GUI start on `macos-15` and `macos-15-intel`) |
| Linux | not yet run by hand (automated in the v0.2.0 release runs: GUI start under Xvfb and the `.deb` install test passed on `ubuntu-22.04`) |

**v0.2.0 release packages (published 2026-12-05):** no manual step I1–I6, C1–C3 or 1–16 has
been recorded on any OS yet. The only check with a published package: the Windows CLI archive
(extracted, not installed) printed `jsonfmt 0.2.0`, passed `scripts/smoke-cli.ps1` and ran
`jsonfmt update --check` against the live API (part of C1/C2; Windows only).

## Documentation examples

The commands in [CLI.md §1](CLI.md#1-quickstart) were run against `target/release/jsonfmt` on
2026-11-21 in Git Bash and in PowerShell 7 (Windows 11), excluding the `curl` and CI snippets.
The v0.2.0 examples (`convert --to typescript/json-schema`, `query`, `diff`) were run against a
debug build on 2026-12-02 in Git Bash, PowerShell 7 and Windows PowerShell 5.1.
The diagnostic examples in CLI.md are copied from real output. `tests/docs.rs` keeps the
repository's relative links and anchors valid.

## Known gaps

- No `cargo-fuzz`/libFuzzer target (needs nightly). Property-based fuzzing covers the same entry points.
- GUI rendering, focus behavior and real clipboard/dialog integration are verified manually only
  (`effects.rs`, `main.rs` have 0% automated coverage).
- macOS and Linux have not been tested on a physical machine. CI covers build, tests and smoke runs.
- Layer rules inside the core are checked by source scanning (no module-level metadata exists in Rust).
- The TypeScript compile check and the JSONPath compliance suite are opt-in (they need Deno and
  a downloaded file), so CI does not run them.
- Update checking (Task 1063) is tested against local mock servers and a realistic fixture.
  The real GitHub API was contacted on 2026-12-03 (debug and release CLI): TLS and HTTP
  worked, but the answer was **HTTP 404 because the repository was still private**. After the
  v0.2.0 publication (2026-12-05) the released Windows CLI archive's `jsonfmt update --check`
  and `--json` succeeded against the real API ("up to date", exit 0). Not yet observed: macOS,
  Linux, installed packages, an available update (first possible with the next release) and
  `--pre`. The GUI update dialog is covered by state and view tests only; it has not been
  operated by hand.
- The installer upgrade test reinstalls the same version. A true N-1 → N upgrade (0.2.0 → next)
  can run from the next release on.
- v0.2.0 passed the automated release validation on native runners for all four targets
  (RELEASE_CHECKLIST.md, "v0.2.0 release record"), but the
  [manual steps](#manual-gui-smoke-test) (I1–I6, C1–C3, 1–16) were **not** performed before
  publication and remain outstanding.
- `packaging.yml` assumes `winget` is present on the `windows-latest` runner image. If it is
  not, install it in that job first.
