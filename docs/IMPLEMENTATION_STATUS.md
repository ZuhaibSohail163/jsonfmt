# Implementation status

Source of truth for scope: `JSON_Formatter_Revised_Project_Release_Plan.xlsx` (93 tasks; sheets
"Project Release Plan-Grid view", "Release Dashboard", "Revision Notes"), plus the v0.2.0
preparation tasks 1113–1116 (Phase 2) and 1094–1110 (Phase 3), which are tracked here and in the
workbook. This file maps every task ID to its implementation and evidence. It is updated with
each change.

**History:** v0.1.0 implemented 2026-11-21 on `impl/v0.1.0` and merged to `main` (PR #2) ·
Phase 1 fix `b74bedd`/`552d68c` · Phase 2 `401038b` · Phase 3 (this update): branch
`feature/v0.2.0` @ `401038b`, **uncommitted**. All verification: Windows 11 x64, Rust 1.99.1.

**Overall:** the v0.1.0 code (core, CLI, GUI), tests, CI/release automation, packaging
configuration and documentation are implemented and merged. v0.1.0 is **not yet
release-ready**:

- the commit history (`72e65fc`, `aa07354`, `80e7f12`: CI fixes) shows the CI workflow ran on
  GitHub, but its results were not observed in these sessions, so CI-dependent tasks stay
  NEEDS REVIEW;
- macOS/Linux have not been exercised on real machines;
- signing needs certificates;
- distribution needs a published release plus approval.

No tag or release exists.

## Status legend

| Status | Meaning |
|---|---|
| COMPLETE | implemented and acceptance criteria verified (evidence column) |
| PARTIAL | implemented in part; the missing part is listed |
| NEEDS REVIEW | implemented, but verification requires an environment not available here (GitHub CI, macOS, Linux, a release) |
| BLOCKED | needs an external resource, credential, approval or decision |
| NOT STARTED | no implementation (v0.2.0 backlog only, by rule) |

## Summary

| Release | Tasks | COMPLETE | PARTIAL | NEEDS REVIEW | BLOCKED | NOT STARTED |
|---|---|---|---|---|---|---|
| v0.0.1 Foundation | 16 | 12 | 1 | 3 | 0 | 0 |
| v0.0.2 Core Engine + CLI | 27 | 25 | 0 | 2 | 0 | 0 |
| v0.0.3 Desktop GUI | 15 | 9 | 3 | 3 | 0 | 0 |
| v0.1.0-rc Packaging | 16 | 6 | 2 | 8 | 0 | 0 |
| v0.1.0 Distribution | 13 | 4 | 1 | 1 | 7 | 0 |
| v0.2.0 Future | 6 | 0 | 0 | 0 | 0 | 6 |
| Phase 2: repository standardization | 4 | 3 | 0 | 1 | 0 | 0 |
| Phase 3: architecture, testing, documentation | 17 | 15 | 1 | 1 | 0 | 0 |
| **Total** | **114** | **74** | **8** | **19** | **7** | **6** |

Before this work: 1 task was complete (1001), 5 were partial (workspace scaffold, hello window,
repo, CI skeleton, docs), and the rest had not started.

## Task audit

Paths are relative to the repository root. "core" = `crates/jsonfmt-core`, "cli" =
`crates/jsonfmt-cli`, "gui" = `crates/jsonfmt-gui`.

### v0.0.1: Foundation

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1001 | Install toolchain | rustup stable | COMPLETE | – | `rustc 1.99.1`, `cargo 1.99.1` |
| 1002 | Scaffold workspace (core, GUI, CLI) | `Cargo.toml` (3 members, shared `[workspace.package]`, lints, profile) | COMPLETE | – | `cargo build --workspace --locked` OK; `cargo tree`: core has no iced/clap, CLI has no iced/winit/wgpu/rfd |
| 1003 | iced dependency & hello window | iced `0.14` in `Cargo.toml`, `0.14.0` locked; full app in gui | COMPLETE | other OSes: see 1032 | window launched on Windows 11 (screenshot); API documented in docs/ARCHITECTURE.md |
| 1004 | Create GitHub repo | `origin` = `ZuhaibSohail163/jsonfmt`; `main` and `first-branch` on the remote | PARTIAL | branch protection not verifiable from here (needs repo admin; Gate 0) | `git branch -a` shows remote branches |
| 1005 | Linters & formatters | `rustfmt.toml`, `clippy.toml`, `.editorconfig`, `.gitattributes`, `[workspace.lints]` | COMPLETE | – | `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass |
| 1006 | CI quality gates | `.github/workflows/ci.yml`: fmt, clippy, tests on Ubuntu/Windows/macOS, headless, MSRV, cargo-deny | NEEDS REVIEW | not yet run on GitHub; "failed checks block merge" needs branch protection (1004) | workflow reviewed; each step's command passes locally |
| 1007 | Project docs | README.md, BUILD.md, docs/ARCHITECTURE.md (moved from root), docs/CLI.md, docs/GUI.md, docs/SPEC.md | COMPLETE | – | docs cover crates, local usage, formats, GUI vs CLI |
| 1008 | App name & identifier | "JSON Formatter", `jsonfmt`, `jsonfmt-gui`, `io.github.zuhaibsohail163.jsonfmt`, publisher "Zuhaib Sohail", WinGet id `ZuhaibSohail.JSONFormatter` (BUILD.md "Identity") | NEEDS REVIEW | the workbook marks binary names "proposal, confirm before publish" (decision D1) | consistent across packager config, packaging templates and README; no placeholders |
| 1009 | Domain entities | core `src/domain/entities.rs` | COMPLETE | – | compiles; dependency-rule test |
| 1010 | Domain commands | core `src/domain/commands.rs` | COMPLETE | – | `command_contracts` test |
| 1011 | DomainError enum | core `src/domain/errors.rs` (`DomainError`, `ErrorCategory::exit_code`, `safe_snippet`) | COMPLETE | – | `error_categories_and_exit_codes_are_stable`, parser location tests; property tests prove no panics |
| 1012 | Domain unit tests | core `src/domain/mod.rs` tests (11) | COMPLETE | – | pass |
| 1013 | Dependency-rule review | automated `domain_has_no_outward_imports` test + crate boundaries + CI `cargo tree` | COMPLETE | – | test passes; manual review of `domain/` imports: serde_json only |
| 1065 | Headless CLI crate | cli crate, binary `jsonfmt`, clap, no iced | COMPLETE | Linux run without a display server happens in CI (1091) | `cargo tree -p jsonfmt-cli` has no GUI crates; black-box tests run with `DISPLAY` removed |
| 1066 | GUI/CLI contract & v0.1.0 scope | docs/SPEC.md §1, §5, §9 | COMPLETE | YAML inclusion and OS list are decisions D2/D3 | scope matrix, OS/CPU list, binary names written down |
| 1069 | Dependency, license, supply-chain checks | `deny.toml`, `.github/dependabot.yml`, SHA-pinned actions, `Cargo.lock` committed and `--locked` everywhere, `about.toml` | NEEDS REVIEW | CI job not yet run | `cargo deny check advisories bans licenses sources` **passes locally**. It found 2 quick-xml advisories and 2 yanked crates, which were fixed (see "Defects found") |

### v0.0.2: Core Engine + CLI

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1014 | Ports | core `application/ports.rs` (`JsonParser`, `JsonSerializer`, `FormatConverter`) | COMPLETE | – | used by fakes and by per-target converter registration |
| 1015 | handle_format_json | core `application/use_cases.rs` | COMPLETE | – | handler tests + golden files incl. top-level primitives |
| 1016 | handle_minify_json | same | COMPLETE | – | round-trip, idempotence and property tests |
| 1017 | handle_validate_json | same | COMPLETE | – | all 6 top-level kinds; diagnostics with locations |
| 1018 | handle_convert_json | same | COMPLETE | – | unknown target → `UnsupportedFormat`; converter dispatch tests |
| 1019 | AppContext + dispatcher | core `application/context.rs` (+ `composition.rs`) | COMPLETE | – | CLI `run.rs` and GUI `worker.rs` both call `dispatch`; parity tests |
| 1020 | Fake ports | core `application/fakes.rs` | COMPLETE | – | fakes record calls, asserted in handler tests |
| 1021 | Handler test suite | 11 tests | COMPLETE | – | success / empty / parse error / limit / dispatch per handler |
| 1022 | SerdeJsonParser | core `infrastructure/json_parser.rs` | COMPLETE | – | line/column (character-based) tests |
| 1023 | Pretty serializer | core `domain/serialize.rs` | COMPLETE | – | 2/4/tab, recursive sort, stable output, golden files |
| 1024 | Compact serializer | same | COMPLETE | – | unicode, nesting, booleans, null, numeric edge cases |
| 1025 | XmlConverter | core `domain/convert/xml.rs` | COMPLETE | – | goldens, quick-xml well-formedness on fixtures and properties, lossy cases in SPEC §4.2 |
| 1026 | CsvConverter | core `domain/convert/csv.rs` | COMPLETE | – | quotes, commas, multiline, header order, sparse rows, formula cells; csv-crate parse-back |
| 1027 | YamlConverter | core `domain/convert/yaml.rs` (in-house emitter; `serde_yaml_ng` only for tests) | COMPLETE | scope decision D2 | round trip on fixtures and properties; ambiguous-string test. Maintenance review: no runtime YAML dependency; `serde_yaml` is archived |
| 1028 | Adapter edge-case tests | core `tests/edge_cases.rs`, `tests/properties.rs` | COMPLETE | – | unicode, escapes, large integers, deep nesting, malformed docs, limits |
| 1029 | Integration tests | core `tests/engine.rs`; cli `tests/parity.rs` | COMPLETE | – | 13 end-to-end tests; parity over ~270 cases |
| 1064 | Headless CLI commands | cli `src/args.rs`, `src/run.rs`, `src/main.rs` | COMPLETE | – | `jsonfmt --help` lists commands/options; every operation goes through the dispatcher |
| 1067 | Conversion semantics doc | docs/SPEC.md §4 | COMPLETE | – | examples and rejected cases per format; GUI and CLI reference it |
| 1068 | Number & key-order policy | SPEC §2; `arbitrary_precision` + `preserve_order` | COMPLETE | exponent marker normalization (`1E5`→`1e+5`) documented as an accepted, value-preserving change | `number_policy_fixtures` (u64::MAX, >u64, high-precision decimal, exponents), `key_order_policy` |
| 1070 | Size limits & resource handling | core `domain/limits.rs`, depth pre-scan, bounded reads | COMPLETE | peak memory ≈ 11–13× input (BENCHMARKS.md) | 64 MiB+1 stdin → exit 5; 10⁶ `[` → `NestingTooDeep`; same `Limits` in GUI and CLI |
| 1071 | CSV formula-injection protection | `CsvFormulaPolicy` (escape default / reject / off), CLI `--csv-formula`, GUI picker | COMPLETE | – | unit, integration, CLI and property tests |
| 1072 | Fuzz & property tests | core `tests/properties.rs` (11 properties incl. arbitrary bytes and mutations; 3 added in Phase 3); corpus `tests/properties.proptest-regressions` | NEEDS REVIEW | CI run at `PROPTEST_CASES=2048` not observed here; no cargo-fuzz target (needs nightly) | all pass locally at 256 **and** 2,048 cases/property; a Phase 3 property found a real CSV defect (fixed) and its seed is replayed from the corpus |
| 1080 | Stable exit codes & diagnostics | `ErrorCategory::exit_code`; `--help` table; docs/CLI.md §3 | COMPLETE | – | tests for every code 0–5; stderr-only diagnostics |
| 1081 | stdin/stdout & file I/O | cli `run.rs`/`io.rs`, core `infrastructure/fs.rs` | COMPLETE | – | stdout has only data; atomic `-o`; failed run leaves the file intact; UTF-8/BOM/UTF-16; PowerShell 5.1 + 7 pipes |
| 1082 | CLI flags | `--indent`, `--sort-keys`, `--to`, `--csv-formula`, `-o`, `--force`, `-q` | COMPLETE | – | incompatible combinations → exit 2 (tested) |
| 1083 | CLI black-box tests across platforms | cli `tests/cli.rs` (20), `tests/parity.rs` | NEEDS REVIEW | executed on Windows only; Linux/macOS via the CI matrix | all pass locally against the built binary without `DISPLAY` |
| 1092 | Batch & overwrite policy | docs/CLI.md "Batch and overwrite policy"; single input for transforms, multi-file `validate` | COMPLETE | – | `format a b` → exit 2; overwrite tests |

### v0.0.3: Desktop GUI

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1030 | App state & Message | gui `src/app/` | COMPLETE | – | every interaction is a `Message`; tests |
| 1031 | update() wired to dispatcher | `App::update` → `Effect`; `worker.rs` → `AppContext::dispatch` | COMPLETE | – | no JSON logic in the GUI; effect assertions; stale-result tests |
| 1032 | Split-pane layout | gui `src/view.rs` (`responsive`: side by side ≥ 760 px, stacked below) | COMPLETE | stacked layout not yet seen on screen | screenshot (Windows): two panes resize with the window; typing updates state (tests) |
| 1033 | Toolbar | `view.rs` toolbar | COMPLETE | – | every control maps to core behavior; format list comes from `supported_targets()` |
| 1034 | Error banner | status bar in `view.rs` | COMPLETE | – | tests: location shown, cleared on edit, no success after failure |
| 1035 | Clipboard | Copy output / Paste (`iced::clipboard`) | NEEDS REVIEW | real clipboard not exercised on any OS yet | state tests: empty output, unreadable clipboard |
| 1036 | File open/save dialogs | rfd 0.18 async dialogs; core atomic write | NEEDS REVIEW | native dialogs not clicked through yet; duplicate-name handling = suggested name never equals the input | state tests; core write tests; launching with a file argument verified |
| 1037 | Keyboard shortcuts | gui `src/shortcuts.rs`, editor key bindings, `keyboard::listen` | NEEDS REVIEW | macOS/Linux manual checks pending | unit tests with platform modifier; Ctrl+Shift+F verified on Windows (screenshot) |
| 1038 | Light/dark theme | `ThemeChoice` (System/Light/Dark); iced's built-in OS detection replaces the `dark-light` crate | COMPLETE | Light/Dark forced modes and macOS/Linux not yet seen on screen | System → dark on Windows (screenshot); fallback is iced's light theme |
| 1039 | update() unit tests | gui `src/app/tests.rs` (28) | COMPLETE | – | every Message variant; job identity; old work never overwrites |
| 1040 | Large-file handling | off-thread work; 2 MiB editable / 64 KiB preview; 1 MiB output preview; shared limits | PARTIAL | GUI responsiveness with a 10 MB file not measured on screen; no percentage progress (indeterminate "in progress" + Cancel) | engine/CLI memory benchmarked; preview-mode tests |
| 1073 | Async cancellation & stale results | job ids + input revisions in `app/mod.rs` | COMPLETE | cancellation is cooperative: the worker finishes, its result is dropped | 4 dedicated tests |
| 1074 | Safe save & unsaved work | confirmations for open/new/close; overwrite dialog; atomic write | COMPLETE | possible double overwrite prompt with native dialogs (documented) | tests: cancel preserves edits; failed save leaves the file; overwrite needs confirmation |
| 1075 | Keyboard accessibility & screen readers | shortcuts for all primary tasks; text labels on statuses | PARTIAL | iced 0.14 has no screen-reader support and no Tab focus for buttons/pick-lists (toolkit limit) | documented in GUI.md; contrast fixed after screenshot review |
| 1076 | Benchmark core + GUI + CLI | core `examples/bench.rs`; docs/BENCHMARKS.md with thresholds | PARTIAL | macOS/Linux numbers missing; GUI measured by design (no UI-thread work), not by instrumentation | Windows engine + CLI results recorded; thresholds pass |

### v0.1.0-rc: Packaging

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1041 | GUI file argument | gui `main.rs::parse_args` | COMPLETE | – | `jsonfmt-gui fixtures/valid/config.json` opened with the file (window title checked); `jsonfmt-gui format x` refuses (test) |
| 1042 | Single-instance guard | decision D4: none in v0.1.0; each launch is a new window | COMPLETE | – | documented in GUI.md; CLI invocations independent by construction |
| 1043 | Icons & metadata | `assets/icons/*` (png, ico, icns, rgba), packager identifier | COMPLETE | icon artwork is a generated placeholder-quality design (D5) | files generated and inspected; identifier matches BUILD.md/README |
| 1044 | cargo-packager setup | `[package.metadata.packager]` in gui `Cargo.toml` (both binaries, notices, NSIS PATH) | PARTIAL | `.app/.dmg/.deb/.AppImage` built only in CI (not yet run) | Windows NSIS installer **built locally** with cargo-packager 0.11.8; generated script contains `jsonfmt.exe` + PATH sections |
| 1045 | Release workflow | `.github/workflows/release.yml` | NEEDS REVIEW | needs a `v0.1.0-rc.N` tag run | reviewed; scripts it calls tested locally |
| 1046 | Verify all artifacts | `scripts/checksums.sh`, version check, smoke tests in workflow | NEEDS REVIEW | real artifacts only exist after a workflow run | checksum/manifest script verified on local Windows assets |
| 1047 | Installer smoke tests | `scripts/smoke-installer-windows.ps1`; `.deb` and `.app` steps | NEEDS REVIEW | not executed (they modify the machine; designed for clean CI runners) | script reviewed |
| 1048 | Windows PATH & CLI command | NSIS `AddToPath` / `un.RemoveFromPath` (user PATH, REG_EXPAND_SZ, WM_SETTINGCHANGE) | PARTIAL | never installed on a real machine yet; verified by the CI installer test | generated NSIS script inspected; `scripts/smoke-cli.ps1` passes in PS 5.1 and 7 |
| 1084 | CLI install locations & alias | docs/CLI.md §5 install matrix | COMPLETE | shell completion not provided (documented) | – |
| 1085 | CLI build/release target matrix | release.yml matrix (4 declared targets), ci.yml | NEEDS REVIEW | needs a workflow run | – |
| 1086 | Checksums & artifact manifest | `SHA256SUMS`, `manifest.json`, re-verification | NEEDS REVIEW | needs a workflow run | script tested locally |
| 1087 | CLI install/update/uninstall/PATH tests | installer smoke scripts (reinstall, uninstall, new shell) | NEEDS REVIEW | true N-1→N upgrade only possible after the first release | – |
| 1089 | Cross-interface parity suite | cli `tests/parity.rs`, gui `worker.rs` tests, shared goldens; SPEC §9 differences | COMPLETE | – | all pass |
| 1090 | CLI standalone archives | `scripts/package-cli.sh` | NEEDS REVIEW | headless-host run happens in CI | zip and tar.gz built locally; contents = binary, LICENSE, README, CLI.md, notices |
| 1091 | CI headless smoke on Linux | ci.yml job `headless` (no GUI libs, `ldd`, `env -u DISPLAY`) | NEEDS REVIEW | needs a CI run | smoke script passes locally |
| 1093 | Release gates & go/no-go | docs/RELEASE_CHECKLIST.md | COMPLETE | gates themselves still open | – |

### v0.1.0: Distribution

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1049 | Homebrew tap + cask | `packaging/homebrew/jsonfmt.rb` (formula, CLI) + `jsonfmt-gui.rb` (cask, GUI + CLI links) | BLOCKED | tap repo `ZuhaibSohail163/homebrew-jsonfmt` must be created; needs a published release | templates render with real checksums (local test) |
| 1050 | Verify brew install | `packaging.yml` job `homebrew` | BLOCKED | needs release + macOS runner run | – |
| 1051 | WinGet manifests | `packaging/winget/*.yaml` (nullsoft, user scope, `Commands: jsonfmt, jsonfmt-gui`) | PARTIAL | real URLs/hashes after release; "signed installer" depends on 1055 | rendered manifests pass `winget validate` (winget 1.30) |
| 1052 | winget-pkgs PR | – | BLOCKED | external submission, needs release + approval | – |
| 1053 | Verify winget install | – | BLOCKED | after the winget-pkgs merge | – |
| 1054 | macOS signing + notarization | hooks prepared (commented env in release.yml) | BLOCKED | Apple Developer ID certificate + account | – |
| 1055 | Windows Authenticode | – | BLOCKED | code-signing certificate or Azure Trusted Signing | – |
| 1056 | Automate tap sha256 bump | `scripts/render-packaging.sh`, `packaging.yml` (renders, tests, uploads for review; no push by design) | NEEDS REVIEW | needs a release to run against | render tested locally |
| 1057 | Publish v0.1.0 GUI + CLI | draft-only release automation | BLOCKED | gates open; publication needs explicit approval | – |
| 1077 | License, privacy, notices | LICENSE (MIT), docs/PRIVACY.md, `about.toml`/`about.hbs` → THIRD-PARTY-NOTICES.html in every package | COMPLETE | – | notices generated locally (cargo-about 0.9.3, 150 license entries) |
| 1078 | Troubleshooting | docs/TROUBLESHOOTING.md | COMPLETE | – | messages copied from real output |
| 1079 | Rollback & hotfix protocol | docs/RELEASE_CHECKLIST.md | COMPLETE | dry-run procedure documented, not yet exercised | – |
| 1088 | CLI quickstart & shell examples | docs/CLI.md §1 | COMPLETE | macOS/Linux shells not run (the Bash syntax was run in Git Bash) | commands run in Git Bash, PowerShell 7 and 5.1 |

### v0.2.0: Future (not started by rule)

| ID | Task | Status |
|---|---|---|
| 1058 | JSON → TypeScript/Schema | NOT STARTED |
| 1059 | JSONPath query pane | NOT STARTED |
| 1060 | JSON diff view | NOT STARTED |
| 1061 | Tree view | NOT STARTED |
| 1062 | Syntax highlighting | NOT STARTED |
| 1063 | Auto-update check | NOT STARTED (would add network access; must be opt-in) |

### Phase 2: Repository standardization (v0.2.0 preparation)

No application behavior, architecture, CLI contract or release configuration was changed in
this phase. Everything below was verified on Windows 11 (PowerShell 7, Windows PowerShell 5.1,
Git Bash). Linux/macOS use the same Cargo commands and `scripts/check.sh`, but were not run by hand.

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1113 | Standardize Git line-ending policy | `.gitattributes` rewritten: LF for source/config/docs/shell; CRLF working copy for `.ps1/.bat/.cmd`; `-text` for `*.csv` and `fixtures/**`; explicit binary types (incl. `.rgba`, `.icns`, installers) | COMPLETE | – (`sample.json`, an unreferenced manual-test artifact in the repository root, was removed) | temporary-index `git add --renormalize`: **0 files change in the repository**; `git check-attr` per file type; `.ps1` now `i/lf w/crlf`; no binary changed; CRLF warning reproduced and explained |
| 1114 | Standardize GUI and CLI run commands | `.cargo/config.toml` aliases `run-gui`, `run-cli` | COMPLETE | the CLI alias cannot take Cargo flags (use the long form for `--release`) | `cargo run-gui -- "path with spaces"` opened the window with that file; `cargo run-cli` with `--help`, `--version`, file, stdin, `-o`, a path with spaces, exit codes 0/1/2, in Bash and PowerShell |
| 1115 | Standardize formatting and lint commands | aliases `fmt-check`, `lint`, `test-all`, `build-all`; `scripts/check.sh` + `scripts/check.ps1` (fail-fast gate) | COMPLETE | – | each alias run, exit 0; gate success path run end to end; failure path proven with a failing `cargo` stub (exit 7, stops at step 1) in Bash, PS 5.1 and PS 7 |
| 1116 | Document and verify developer workflow | docs/DEVELOPMENT.md (new), CONTRIBUTING.md (new), README "Development", BUILD.md cross-link, `.gitignore` review | NEEDS REVIEW | commands not yet run by hand on Linux/macOS (CI runs the same Cargo commands there) | every documented command executed on Windows; `git diff --check` clean |

### Phase 3: Clean architecture, testing standards, documentation (v0.2.0 preparation)

IDs 1094–1110 were confirmed unused in this file and in the workbook before assignment. The
earlier proposal text for these IDs was not available, so the titles were derived from the
Phase 3 milestones. They were reviewed against the Phase 3 requirements on 2026-11-21 (D15):
titles and descriptions kept; in the workbook, completed tasks 1101, 1105 and 1107 now depend
on 1097–1099 instead of the PARTIAL task 1100, and the acceptance criteria of 1100, 1106 and
1108 state what "done" means rather than the current status. No v0.2.0 product feature was
started. The baseline before Phase 3 was 176 tests passing (Windows).

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1094 | Architecture audit and refactoring plan | docs/architecture/REFACTORING_PLAN.md | COMPLETE | – | written before refactoring; outcome section updated |
| 1095 | Domain layer boundaries | `domain/`: model, errors, limits, `is_json_blank` (deduplicated), `with_trailing_newline`, pure `serialize.rs`, `convert/{xml,csv,yaml}.rs`, `json_path.rs` | COMPLETE | `serde_json::Value` as domain model (ADR 0006) | architecture test: no outward imports, no I/O APIs; all golden files byte-identical |
| 1096 | Application layer: commands, ports, use cases | `application/{commands,ports,use_cases,context,fakes}.rs`; `AppContext` no longer imports adapters | COMPLETE | – | 11 use-case tests with fakes; live probe (infrastructure import) made the architecture test fail |
| 1097 | Infrastructure layer and composition root | `infrastructure/{json_parser,fs,adapters}.rs`; `composition.rs` (`AppContext::new`) | COMPLETE | – | adapter and composition tests; CLI/GUI use `infrastructure::fs` |
| 1098 | CLI presentation separation | cli `run.rs` (workflows), `io.rs` (sources/streams/destination checks), `failure.rs` (stderr + exit code) | COMPLETE | – | 21 black-box tests and parity unchanged and passing; 4 new unit tests; headless (0 GUI crates) |
| 1099 | GUI presentation separation | gui `app/{mod,state,message}.rs`, `launch.rs`, `effects.rs`; `mod.rs` convention | COMPLETE | `effects.rs`/`main.rs` remain manual-test only | 52 GUI tests pass; `cargo run-gui -- <file>` opened the window with the file (title checked) |
| 1100 | Visibility, error handling, module conventions | narrowed visibility (use cases `pub(crate)`, CSV helpers private); `mod.rs` everywhere; one error type (ADR 0005) | PARTIAL | GUI still maps a crashed worker to `DomainError::Io`; the GUI error type of ADR 0010 (Proposed) is not implemented | clippy `-D warnings` clean; rustdoc `-D warnings` clean |
| 1101 | Unit test standards and gaps | coverage-driven tests: error messages, composition, fs stream errors, GUI state values, view smoke test | COMPLETE | – | +12 tests; coverage 84.9% → 93.3% lines |
| 1102 | Integration tests and regression fixtures | 7 new fixtures (escapes, CRLF, nested, escaped duplicate key, unterminated string, NBSP, truncated document), goldens, fixtures/README.md catalog; GUI parity over every fixture | COMPLETE | fixtures not moved (directory-driven tests) | existing goldens unchanged; CLI parity now ≈375 cases |
| 1103 | Property-based tests | 3 new properties (minify∘format, sort order independence, lossless flat-string CSV) | COMPLETE | – | pass at 256 and 2,048 cases; found and fixed a CSV defect (single-column empty row) |
| 1104 | Code coverage | cargo-llvm-cov documented (DEVELOPMENT.md, TESTING.md); CI `coverage` job (lcov artifact, no threshold) | COMPLETE | CI job not yet run | measured locally: 93.30% lines / 93.41% regions |
| 1105 | Architecture enforcement | `crates/jsonfmt-core/tests/architecture.rs` (cargo metadata crate rules, layer rules, CI coverage) | COMPLETE | layer rules use source scanning (ADR 0008) | 6 tests; negative tests; live probes (`iced` in CLI, infrastructure import in application) failed as expected |
| 1106 | CI quality coverage | ci.yml: rustdoc `-D warnings` step, `coverage` job; architecture/doc tests run inside `cargo test` | NEEDS REVIEW | not yet run on GitHub | YAML parses; each command passes locally |
| 1107 | README and architecture documentation | README (status, platforms, architecture, structure, docs map); docs/ARCHITECTURE.md rewritten with Mermaid diagrams | COMPLETE | – | doc link test passes |
| 1108 | Architecture decision records | docs/architecture/decisions/ 0001–0010 + template + index | COMPLETE | ADR 0010 stays *Proposed* until implemented (see 1100) | statuses reviewed by the maintainer (D14): 0003 and 0008 Accepted after their wording was checked against the code |
| 1109 | CLAUDE.md and developer guides | root CLAUDE.md; DEVELOPMENT.md §7 (architecture, docs, coverage) and §12 (extending); CONTRIBUTING/TESTING corrections | COMPLETE | – | every command in CLAUDE.md verified |
| 1110 | Rustdoc and documentation consistency | `#![warn(missing_docs)]` in core (82 items documented, 4 doctests); `tests/docs.rs` link/anchor checker | COMPLETE | – | found and fixed a broken SPEC anchor (GUI.md) and missing files; rustdoc `-D warnings` clean |

**Externally visible change in Phase 3** (the only one): CSV output with exactly one column now
writes an empty cell as `""` instead of a blank line, because CSV readers skip blank lines and
silently lost the row. Multi-column CSV is unchanged. See SPEC.md §4.3 and ADR 0004.

**Status reconciliation (Phase 3):** no existing status was changed. The evidence was rechecked
for CI-dependent tasks (1006, 1069, 1072, 1083, 1085, 1091): CI demonstrably ran (fix commits),
but no run result was observable, so they stay NEEDS REVIEW. Task 1072's evidence was updated
(11 properties, corpus file, 2,048-case local run). Module paths in the v0.1.0 rows were updated
to the Phase 3 layout.

## Decisions to confirm

Minor, reversible defaults chosen during implementation. Each is documented where it applies.

| # | Decision | Where | How to change |
|---|---|---|---|
| D1 | Names: CLI `jsonfmt`, GUI `jsonfmt-gui`, display "JSON Formatter", bundle id `io.github.zuhaibsohail163.jsonfmt`, WinGet `ZuhaibSohail.JSONFormatter` | BUILD.md | packager config + packaging templates |
| D2 | **YAML is included in v0.1.0** (in-house emitter) | SPEC §1, §4.4 | remove `YamlConverter` from `AppContext`; both UIs follow automatically |
| D3 | Supported targets: Windows x64, macOS arm64 + x64 (11+), Linux x64 glibc 2.35+ | SPEC §1 | release.yml matrix |
| D4 | No single-instance forwarding | GUI.md | – |
| D5 | Generated icon artwork | assets/icons | replace the files; keep the names |
| D6 | Duplicate keys are rejected (not last-wins) | SPEC §2.3 | parser |
| D7 | Default CSV formula policy `escape`; CRLF line endings | SPEC §4.3 | `CsvFormulaPolicy::default` |
| D8 | Limits 64 MiB / depth 100 (not user-configurable in v0.1.0) | SPEC §7 | `Limits::default` |
| D9 | `-o` refuses to overwrite without `--force` | CLI.md §4 | cli `run.rs` |
| D10 | GUI large-file read-only mode above 2 MiB | GUI.md | `EDITOR_MAX_BYTES` |
| D11 | Windows installer is per-user NSIS (no MSI in v0.1.0) | BUILD.md | packager `formats` / `installer-mode` |
| D12 | MSRV 1.92 (required by rfd 0.18) | Cargo.toml | – |
| D13 | **Approved 2026-11-21.** Single-column CSV writes empty cells as `""` (Phase 3 fix) | SPEC.md §4.3 | `domain/convert/csv.rs` |
| D14 | **Decided 2026-11-21.** ADR 0003 (layers) and 0008 (test organization) Accepted; 0010 (GUI error type) stays Proposed until implemented | docs/architecture/decisions/ | ADR status field |
| D15 | **Reviewed 2026-11-21.** Phase 3 tasks 1094–1110: titles kept, dependencies and acceptance criteria corrected (see Phase 3 above) | this file, workbook | workbook rows 95–111 |

## Contradictions and ambiguities in the plan

1. **Signing vs. release gate.** Task 1057 depends on 1054/1055, which need paid certificates,
   while the Revision Notes say package stores must not block the GitHub release.
   *Recommendation:* allow an unsigned v0.1.0 GitHub release with a documented waiver (README
   + TROUBLESHOOTING already explain the warnings), and require signing for store submissions.
   **Needs your decision.**
2. **1051 requires a "signed GUI installer"**, but WinGet accepts unsigned installers, and 1051
   depends on 1055. *Recommendation:* submit to WinGet only after signing (same decision as #1).
3. **1006 "failed checks block merge"** can only be met with branch protection (1004), which
   is a repository setting outside the code. Listed as Gate 0.
4. **1037/1035/1036 "tested on all supported desktop OSes"** needs manual testing on macOS and
   Linux machines. The automated part is done; the manual part is listed in TESTING.md.
5. **1027 marked optional (p3), but 1033 depends on it and 1082 lists `--to yaml`.** Resolved by
   D2: include YAML, behind one registration point.
6. **The original README/BUILD.md described the GUI binary as the CLI** (`jsonfmt file.json`
   opens a window). The revised plan (1041, 1048, 1084) separates them. The docs were rewritten.
7. **1040 "10 MB fixtures do not block event handling"** and editing 10 MB in iced's text editor
   conflict in practice. Resolved by D10 (read-only preview above 2 MiB). Confirm this is acceptable.
8. **1075 accessibility**: "status/errors exposed accessibly where toolkit permits". iced 0.14
   permits little; recorded as PARTIAL rather than complete.

## Defects found and fixed during the audit

| Defect | Fix |
|---|---|
| Workspace `version/edition` (0.0.1/2021) not inherited by crates (0.1.0/2024) | single `[workspace.package]`, inherited everywhere |
| `release.yml` used the retired `macos-13` runner, built only the GUI, no checksums | rewritten (task 1045) |
| CI was Linux-only, without `--all-targets`/`--locked`, actions unpinned | rewritten (task 1006) |
| Duplicate keys silently dropped values (serde_json default) | rejected with a location (D6) |
| Validation ran at about 10 MB/s (allocations in the duplicate-key pass) | borrowed keys + small-object scan → about 39 MB/s |
| `quick-xml` advisories RUSTSEC-2026-0194/0195 (test dependency + `wayland-scanner` build dependency) | dev-dependency → 0.42; `wayland-scanner` → 0.31.11 (quick-xml 0.41) |
| Yanked `async-executor` 1.14.0, `clipboard-win` 5.4.1 | updated in `Cargo.lock` |
| Low-contrast success text in the dark theme (found by screenshot) | status bar uses semantic container styles |
| *Phase 3:* single-column CSV row with an empty value written as a blank line; readers skip it and the row is lost (found by a new property test) | written as `""`; regression unit test + corpus seed |
| *Phase 3:* GUI.md linked to a SPEC.md anchor that never existed (`…-gui-and-cli` vs `…-task-1089`) | fixed; `tests/docs.rs` now checks all links and anchors |
| *Phase 3:* TESTING/CONTRIBUTING/.gitignore named a `proptest-regressions/` directory; proptest actually writes `tests/properties.proptest-regressions` | docs corrected; the file is committed |
| *Phase 3:* README said release assets "are published" although no release exists; listed Intel macOS as CI-tested | README states the real release and platform status |
| *Phase 3:* the GUI parity test covered 4 hard-coded fixtures | now iterates every valid fixture |

## Release-by-release summary

- **v0.0.1 Foundation:** done, except items that need GitHub itself: running CI and branch
  protection (1004, 1006, 1069) and confirming names (1008).
- **v0.0.2 Core Engine + CLI:** done and verified on Windows. Cross-platform runs of the
  black-box/property suites wait for CI (1072, 1083).
- **v0.0.3 Desktop GUI:** functionally complete and unit-tested. Manual click-through on all
  OSes is pending (1035–1037); accessibility is limited by iced (1075); large-file GUI
  responsiveness is designed but not instrumented (1040, 1076).
- **v0.1.0-rc Packaging:** all automation written; the Windows installer built locally.
  Everything else verifies on the first `v0.1.0-rc.1` workflow run.
- **v0.1.0 Distribution:** documentation complete. Store manifests prepared and validated
  (WinGet). Publication, tap creation, signing and store submissions are blocked on credentials
  and your approval.

## Handoff: next steps in order

1. Review and commit Phase 3 (suggested groups below), push `feature/v0.2.0`, open a PR, and
   check the CI run, including the new `coverage` job and the rustdoc step.
2. Decide the earlier D1–D12 (D13–D15 were decided on 2026-11-21), and ADR 0010 when GUI
   error handling is next changed (completes task 1100).
3. Enable branch protection with the required checks (RELEASE_CHECKLIST Gate 0) if not done.
4. Release path for v0.1.0 is unchanged: tag `v0.1.0-rc.1` → review the draft release and
   installer smoke results → manual GUI smoke on Windows/macOS/Linux → signing decision →
   publish (approval) → packaging manifests.
5. Then the v0.2.0 product features (tasks 1058–1063).

## Suggested commits

v0.1.0 was committed as `a39d2e0` (merged in PR #2), Phase 1 as `b74bedd`/`552d68c`, and
Phase 2 as `401038b`. Phase 3 is suggested as two commits, because the core module moves,
the CLI/GUI import paths and the tests only compile together. Each commit's tree was checked
on its own with the full local gate. `scripts/check.sh` has a pre-existing mode-only change
that is not part of Phase 3; the path lists below leave it out.

```bash
git add -- crates ':!crates/jsonfmt-core/tests/docs.rs' fixtures .github/workflows/ci.yml \
  .gitattributes .gitignore docs/SPEC.md
git commit -m "refactor: establish clean architecture boundaries and enforce them in tests"
git add -- crates/jsonfmt-core/tests/docs.rs README.md CLAUDE.md CONTRIBUTING.md docs \
  JSON_Formatter_Revised_Project_Release_Plan.xlsx
git commit -m "docs: establish architecture and development standards"
```
