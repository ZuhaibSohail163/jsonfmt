# Implementation status

Source of truth for scope: `JSON_Formatter_Revised_Project_Release_Plan.xlsx` (93 tasks; sheets
"Project Release Plan-Grid view", "Release Dashboard", "Revision Notes"), plus Phase 2 tasks
1113–1116 (repository standardization, v0.2.0 preparation), which are tracked here and in the workbook.
This file maps every task ID to its implementation and evidence. It is updated with each change.

**Last updated:** 2026-11-21 · branch `impl/v0.1.0` (from `first-branch` @ `d9ff60c`) ·
verified on Windows 11 x64, Rust 1.99.1.
Phase 2 update: 2026-11-21 · branch `feature/v0.2.0` @ `552d68c` (uncommitted changes) · Windows 11.

**Overall:** the v0.1.0 *code* (core, CLI, GUI), tests, CI/release automation, packaging
configuration and documentation are implemented. v0.1.0 is **not yet release-ready**: CI has
not run on GitHub yet, macOS/Linux have not been exercised on real machines, signing needs
certificates, and the distribution steps need a published release plus approval. Nothing has
been published, pushed or committed.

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
| **Total** | **97** | **59** | **7** | **18** | **7** | **6** |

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
| 1014 | Ports | core `src/ports.rs` (`JsonParser`, `JsonSerializer`, `FormatConverter`) | COMPLETE | – | used by fakes and by per-target converter registration |
| 1015 | handle_format_json | core `service_layer/handlers.rs` | COMPLETE | – | handler tests + golden files incl. top-level primitives |
| 1016 | handle_minify_json | same | COMPLETE | – | round-trip, idempotence and property tests |
| 1017 | handle_validate_json | same | COMPLETE | – | all 6 top-level kinds; diagnostics with locations |
| 1018 | handle_convert_json | same | COMPLETE | – | unknown target → `UnsupportedFormat`; converter dispatch tests |
| 1019 | AppContext + dispatcher | core `service_layer/context.rs` | COMPLETE | – | CLI `run.rs` and GUI `worker.rs` both call `dispatch`; parity tests |
| 1020 | Fake ports | core `service_layer/fakes.rs` | COMPLETE | – | fakes record calls, asserted in handler tests |
| 1021 | Handler test suite | 11 tests | COMPLETE | – | success / empty / parse error / limit / dispatch per handler |
| 1022 | SerdeJsonParser | core `adapters/json_parser.rs` | COMPLETE | – | line/column (character-based) tests |
| 1023 | Pretty serializer | core `adapters/serializer.rs` | COMPLETE | – | 2/4/tab, recursive sort, stable output, golden files |
| 1024 | Compact serializer | same | COMPLETE | – | unicode, nesting, booleans, null, numeric edge cases |
| 1025 | XmlConverter | core `adapters/xml.rs` | COMPLETE | – | goldens, quick-xml well-formedness on fixtures and properties, lossy cases in SPEC §4.2 |
| 1026 | CsvConverter | core `adapters/csv.rs` | COMPLETE | – | quotes, commas, multiline, header order, sparse rows, formula cells; csv-crate parse-back |
| 1027 | YamlConverter | core `adapters/yaml.rs` (in-house emitter; `serde_yaml_ng` only for tests) | COMPLETE | scope decision D2 | round trip on fixtures and properties; ambiguous-string test. Maintenance review: no runtime YAML dependency; `serde_yaml` is archived |
| 1028 | Adapter edge-case tests | core `tests/edge_cases.rs`, `tests/properties.rs` | COMPLETE | – | unicode, escapes, large integers, deep nesting, malformed docs, limits |
| 1029 | Integration tests | core `tests/engine.rs`; cli `tests/parity.rs` | COMPLETE | – | 13 end-to-end tests; parity over ~270 cases |
| 1064 | Headless CLI commands | cli `src/args.rs`, `src/run.rs`, `src/main.rs` | COMPLETE | – | `jsonfmt --help` lists commands/options; every operation goes through the dispatcher |
| 1067 | Conversion semantics doc | docs/SPEC.md §4 | COMPLETE | – | examples and rejected cases per format; GUI and CLI reference it |
| 1068 | Number & key-order policy | SPEC §2; `arbitrary_precision` + `preserve_order` | COMPLETE | exponent marker normalization (`1E5`→`1e+5`) documented as an accepted, value-preserving change | `number_policy_fixtures` (u64::MAX, >u64, high-precision decimal, exponents), `key_order_policy` |
| 1070 | Size limits & resource handling | core `domain/limits.rs`, depth pre-scan, bounded reads | COMPLETE | peak memory ≈ 11–13× input (BENCHMARKS.md) | 64 MiB+1 stdin → exit 5; 10⁶ `[` → `NestingTooDeep`; same `Limits` in GUI and CLI |
| 1071 | CSV formula-injection protection | `CsvFormulaPolicy` (escape default / reject / off), CLI `--csv-formula`, GUI picker | COMPLETE | – | unit, integration, CLI and property tests |
| 1072 | Fuzz & property tests | core `tests/properties.rs` (8 properties incl. arbitrary bytes and mutations); `proptest-regressions/` corpus | NEEDS REVIEW | runs in CI with `PROPTEST_CASES=2048` once CI runs; no cargo-fuzz target (needs nightly) | 256 cases/property locally, all pass |
| 1080 | Stable exit codes & diagnostics | `ErrorCategory::exit_code`; `--help` table; docs/CLI.md §3 | COMPLETE | – | tests for every code 0–5; stderr-only diagnostics |
| 1081 | stdin/stdout & file I/O | cli `run.rs`, core `adapters/fs.rs` | COMPLETE | – | stdout has only data; atomic `-o`; failed run leaves the file intact; UTF-8/BOM/UTF-16; PowerShell 5.1 + 7 pipes |
| 1082 | CLI flags | `--indent`, `--sort-keys`, `--to`, `--csv-formula`, `-o`, `--force`, `-q` | COMPLETE | – | incompatible combinations → exit 2 (tested) |
| 1083 | CLI black-box tests across platforms | cli `tests/cli.rs` (20), `tests/parity.rs` | NEEDS REVIEW | executed on Windows only; Linux/macOS via the CI matrix | all pass locally against the built binary without `DISPLAY` |
| 1092 | Batch & overwrite policy | docs/CLI.md "Batch and overwrite policy"; single input for transforms, multi-file `validate` | COMPLETE | – | `format a b` → exit 2; overwrite tests |

### v0.0.3: Desktop GUI

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1030 | App state & Message | gui `src/app.rs` | COMPLETE | – | every interaction is a `Message`; tests |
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
| 1073 | Async cancellation & stale results | job ids + input revisions in `app.rs` | COMPLETE | cancellation is cooperative: the worker finishes, its result is dropped | 4 dedicated tests |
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

1. Review the changes and commit them (suggested grouping below). Then push `impl/v0.1.0` and
   open a PR to `main`. Watch the first CI run and fix anything platform-specific.
2. Enable branch protection with the required checks (RELEASE_CHECKLIST Gate 0).
3. Confirm decisions D1–D12, and contradiction #1 (unsigned v0.1.0 allowed?).
4. Tag `v0.1.0-rc.1` → review the draft release and the installer smoke results; download and
   spot-check assets.
5. Manual GUI smoke tests on Windows (steps 3–10), macOS and Linux; record them in TESTING.md;
   add macOS/Linux benchmark numbers.
6. Signing (if required by the decision in step 3), then tag `v0.1.0`, publish the draft
   (approval), run "Packaging manifests", create the tap, and submit to WinGet.

## Suggested commits

Nothing has been committed. Suggested logical groups (run from the repo root):

```bash
git add Cargo.toml Cargo.lock rustfmt.toml clippy.toml .editorconfig .gitattributes .gitignore \
        crates/jsonfmt-core fixtures
git commit -m "Add shared JSON engine: domain, ports, adapters, AppContext and tests

Tasks 1002, 1005, 1009-1029, 1067-1072. Exact-number/key-order policy, duplicate-key
rejection, XML/CSV/YAML converters, CSV formula protection, size/depth limits,
atomic file writes; unit, integration, golden, edge-case and property tests."

git add crates/jsonfmt-cli scripts/smoke-cli.sh scripts/smoke-cli.ps1
git commit -m "Add headless jsonfmt CLI with stable exit codes and black-box tests

Tasks 1064, 1065, 1080-1083, 1089, 1092."

git add crates/jsonfmt-gui assets
git commit -m "Build iced desktop app on the shared engine

Tasks 1003, 1030-1043, 1073-1075: async processing with stale-result protection,
unsaved-work and overwrite confirmations, clipboard, shortcuts, themes, icons."

git add .github deny.toml about.toml about.hbs LICENSE packaging scripts
git commit -m "Add CI, supply-chain checks, release and packaging automation

Tasks 1006, 1044-1048, 1056, 1069, 1084-1087, 1090, 1091."

git add README.md BUILD.md docs
git commit -m "Document spec, CLI, GUI, testing, benchmarks and release process

Tasks 1007, 1066-1068, 1076-1079, 1088, 1093."
```

The workbook `JSON_Formatter_Revised_Project_Release_Plan.xlsx` is untracked and was left
untouched. Commit it only if you want it versioned.
