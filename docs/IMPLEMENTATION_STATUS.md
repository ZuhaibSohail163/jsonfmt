# Implementation status

Source of truth for scope: `JSON_Formatter_Revised_Project_Release_Plan.xlsx` (93 tasks; sheets
"Project Release Plan-Grid view", "Release Dashboard", "Revision Notes"), plus the v0.2.0
preparation tasks 1113–1116 (Phase 2) and 1094–1110 (Phase 3), which are tracked here and in the
workbook. This file maps every task ID to its implementation and evidence. It is updated with
each change. `jsonfmt-airtable.csv` is a historical export (imported in the scaffold commit
`2df6134`) and is not kept in sync; the workbook is the current project plan.

**History:** v0.1.0 implemented 2026-11-21 on `impl/v0.1.0` and merged to `main` (PR #2) ·
Phase 1 fix `b74bedd`/`552d68c` · Phase 2 `401038b` · Phase 3 `9efd622`/`f7ced0c` · Phase 4 and
the v0.2.0 closeout `364fc51`/`8a498c8`, merged to `main` in PR #4 (`0974791`) · v0.2.0
release preparation and update support (`5432193`…`a348a6f`), merged in PR #6 (`66948e3`; all 9 CI
checks green on `main` as reported by the maintainer, 2026-12-04) · release-candidate readiness
pass (2026-12-04) · release pipeline fixes, PR #9 (`f6b9950`) and PR #10 (`d08946b`) ·
**v0.2.0 published 2026-12-05** at `d08946b` · post-release reconciliation, PR #11
(`95fd450`) · v0.2.1 installation scripts and release signing (tasks 1118–1120, ADR 0013;
this update, 2026-12-05): **uncommitted**. Local verification: Windows 11 x64, Rust 1.99.1.

**Overall:** **v0.2.0 is released**: the first public release, tag `v0.2.0` →
`d08946b053a789a1c6ba7758d85530bf5e2a9ec9`,
[release page](https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v0.2.0), 12 assets with
checksums and build provenance (evidence: RELEASE_CHECKLIST.md,
["v0.2.0 release record"](RELEASE_CHECKLIST.md#v020-release-record-published-2026-12-05)).
v0.1.0 was never published and is included in v0.2.0. The release passed the automated
cross-platform validation on native runners for all four targets (installer tests on Windows
and Linux, disk images on both macOS architectures). Still open after the release:

- **Gate 3 manual tests were not performed** before publication: the GUI has not been operated
  by hand on macOS or Linux, and only partly on Windows; the installed packages have not been
  checked by a person on any OS. These stay outstanding (no results are assumed);
- the update check has run against the real release only with the Windows CLI archive;
- Homebrew and WinGet publication (approval needed), signing (waived for v0.2.0 only), and the
  Linux build runner retirement (2027-04-17).

CI on the release commit `d08946b` is green (run 47497171976).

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
| v0.0.1 Foundation | 16 | 15 | 0 | 1 | 0 | 0 |
| v0.0.2 Core Engine + CLI | 27 | 27 | 0 | 0 | 0 | 0 |
| v0.0.3 Desktop GUI | 15 | 9 | 3 | 3 | 0 | 0 |
| v0.1.0-rc Packaging | 16 | 12 | 4 | 0 | 0 | 0 |
| v0.1.0 Distribution | 13 | 5 | 1 | 1 | 6 | 0 |
| v0.2.0 features (Phase 4, update support) | 6 | 3 | 0 | 3 | 0 | 0 |
| v0.2.1 installation and signing | 3 | 0 | 0 | 2 | 1 | 0 |
| v0.3.0 backlog | 1 | 0 | 0 | 0 | 0 | 1 |
| Phase 2: repository standardization | 4 | 3 | 0 | 1 | 0 | 0 |
| Phase 3: architecture, testing, documentation | 17 | 17 | 0 | 0 | 0 | 0 |
| **Total** | **118** | **91** | **8** | **11** | **7** | **1** |

Changes at the v0.2.0 release (2026-12-05): COMPLETE 1004, 1006 (rulesets verified), 1045,
1046, 1085, 1086, 1090 (release runs + independent re-verification), 1057 (v0.2.0 published);
NEEDS REVIEW → PARTIAL 1047, 1087 (automated parts verified; manual/upgrade parts open).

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
| 1004 | Create GitHub repo | `origin` = `ZuhaibSohail163/jsonfmt`; `main` and `first-branch` on the remote | COMPLETE | – | `git branch -a` shows remote branches; repository public; ruleset "Protect main" active (no deletion, no force push, PR required, 8 required checks) and tag ruleset "Protect release tags" active, read from the public rules API 2026-12-05 |
| 1005 | Linters & formatters | `rustfmt.toml`, `clippy.toml`, `.editorconfig`, `.gitattributes`, `[workspace.lints]` | COMPLETE | – | `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` pass |
| 1006 | CI quality gates | `.github/workflows/ci.yml`: fmt, clippy, tests on Ubuntu/Windows/macOS, headless, MSRV, cargo-deny | COMPLETE | – | all CI jobs green on `main` after the PR #6 merge (`66948e3`, 2026-12-04, reported by the maintainer: 9/9 checks) and on the release commit `d08946b` (run 47497171976); failed checks block merge: the `main` ruleset requires the 8 checks (verified 2026-12-05) |
| 1007 | Project docs | README.md, BUILD.md, docs/ARCHITECTURE.md (moved from root), docs/CLI.md, docs/GUI.md, docs/SPEC.md | COMPLETE | – | docs cover crates, local usage, formats, GUI vs CLI |
| 1008 | App name & identifier | "JSON Formatter", `jsonfmt`, `jsonfmt-gui`, `io.github.zuhaibsohail163.jsonfmt`, publisher "Zuhaib Sohail", WinGet id `ZuhaibSohail.JSONFormatter` (BUILD.md "Identity") | NEEDS REVIEW | the workbook marks binary names "proposal, confirm before publish" (decision D1) | consistent across packager config, packaging templates and README; no placeholders |
| 1009 | Domain entities | core `src/domain/entities.rs` | COMPLETE | – | compiles; dependency-rule test |
| 1010 | Domain commands | core `src/domain/commands.rs` | COMPLETE | – | `command_contracts` test |
| 1011 | DomainError enum | core `src/domain/errors.rs` (`DomainError`, `ErrorCategory::exit_code`, `safe_snippet`) | COMPLETE | – | `error_categories_and_exit_codes_are_stable`, parser location tests; property tests prove no panics |
| 1012 | Domain unit tests | core `src/domain/mod.rs` tests (11) | COMPLETE | – | pass |
| 1013 | Dependency-rule review | automated `domain_has_no_outward_imports` test + crate boundaries + CI `cargo tree` | COMPLETE | – | test passes; manual review of `domain/` imports: serde_json only |
| 1065 | Headless CLI crate | cli crate, binary `jsonfmt`, clap, no iced | COMPLETE | Linux run without a display server happens in CI (1091) | `cargo tree -p jsonfmt-cli` has no GUI crates; black-box tests run with `DISPLAY` removed |
| 1066 | GUI/CLI contract & v0.1.0 scope | docs/SPEC.md §1, §5, §9 | COMPLETE | YAML inclusion and OS list are decisions D2/D3 | scope matrix, OS/CPU list, binary names written down |
| 1069 | Dependency, license, supply-chain checks | `deny.toml`, `.github/dependabot.yml`, SHA-pinned actions, `Cargo.lock` committed and `--locked` everywhere, `about.toml` | COMPLETE | – | `cargo-deny` CI job green (after the PR #6 merge (`66948e3`, 2026-12-04, reported by the maintainer: 9/9 checks)); Dependabot version updates active (update PRs for Cargo and Actions observed 2026-12-04, reviewed and applied locally); `cargo deny check advisories bans licenses sources` **passes locally**. It found 2 quick-xml advisories and 2 yanked crates, which were fixed (see "Defects found") |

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
| 1072 | Fuzz & property tests | core `tests/properties.rs` (11 properties incl. arbitrary bytes and mutations; 3 added in Phase 3); corpus `tests/properties.proptest-regressions` | COMPLETE | no cargo-fuzz target by design (needs nightly); fuzzing is property-based | CI `test` jobs (Ubuntu, Windows, macOS) run them at `PROPTEST_CASES=2048`: all CI jobs green on `main` after the PR #6 merge (`66948e3`, 2026-12-04, reported by the maintainer: 9/9 checks); all pass locally at 256 **and** 2,048 cases/property; a Phase 3 property found a real CSV defect (fixed) and its seed is replayed from the corpus |
| 1080 | Stable exit codes & diagnostics | `ErrorCategory::exit_code`; `--help` table; docs/CLI.md §3 | COMPLETE | – | tests for every code 0–5; stderr-only diagnostics |
| 1081 | stdin/stdout & file I/O | cli `run.rs`/`io.rs`, core `infrastructure/fs.rs` | COMPLETE | – | stdout has only data; atomic `-o`; failed run leaves the file intact; UTF-8/BOM/UTF-16; PowerShell 5.1 + 7 pipes |
| 1082 | CLI flags | `--indent`, `--sort-keys`, `--to`, `--csv-formula`, `-o`, `--force`, `-q` | COMPLETE | – | incompatible combinations → exit 2 (tested) |
| 1083 | CLI black-box tests across platforms | cli `tests/cli.rs` (20), `tests/parity.rs` | COMPLETE | – | run on Ubuntu, Windows and macOS by the CI `test` matrix: all CI jobs green on `main` after the PR #6 merge (`66948e3`, 2026-12-04, reported by the maintainer: 9/9 checks); all pass locally against the built binary without `DISPLAY` |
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
| 1040 | Large-file handling | off-thread work; 2 MiB editable / 1 MiB input preview (was 64 KiB; raised 2026-12-04 after a maintainer report that large inputs looked cut off) / 1 MiB output preview; shared limits | PARTIAL | loading text into the editor runs on the UI thread: measured 1.3 s per MiB of formatted JSON (release build), so a 2 MiB editable input pauses the window for about 3 s; no percentage progress (indeterminate "in progress" + Cancel); larger previews need a viewer that loads only visible lines | engine/CLI memory benchmarked; editor load times measured (BENCHMARKS.md); preview-mode tests incl. `large_input_preview_shows_the_first_mebibyte` |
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
| 1044 | cargo-packager setup | `[package.metadata.packager]` in gui `Cargo.toml` (both binaries, notices, NSIS PATH) | PARTIAL | install paths and invocation instructions not yet verified by hand per OS (Gate 3 I-steps; macOS drag-to-Applications and the documented CLI symlink were never exercised); AppImage dropped (2026-12-03: never smoke-tested, needs FUSE; replaced by the portable tar.gz) | Windows NSIS installer **built locally** for 0.2.0 (2026-12-03, cargo-packager 0.11.8); `.dmg` (both architectures), `.deb` and NSIS built and verified by the release runs 47497483440 and 47503665768 (2026-12-05); published in v0.2.0 |
| 1045 | Release workflow | v0.2.0: `.github/workflows/release.yml` (manual: prepare → build → assemble → optional draft) and `publish-release.yml` (manual, confirmation + `release` environment); rewritten 2026-12-03; tag checks (PR #9) and package verification (PR #10) fixed after the first two rc.1 attempts. **v0.2.1 (ADR 0014, 2026-12-06, uncommitted):** `release.yml` starts on a release-tag push at a commit on `main` (or as a dry run by hand), with no secrets or environment; `release-sign.yml` (`workflow_run`, runs from `main`: gate → provenance verify → `release`-environment sign → 14-file draft); `publish-release.yml` unchanged in flow, now pinned to the tag and commit | COMPLETE (v0.2.0) · redesign NEEDS REVIEW | the ADR 0014 workflows have never run on GitHub: first evidence is the v0.2.1-rc.1 tag run; `release-sign.yml` must be on `main` first; recommended settings (Prevent self-review, tag creation restricted to admins, 1 approval + code owners) not applied | candidate run 47497483440 and final run 47503665768 at `d08946b`: every job green for all four targets (`--version`, CLI smoke and GUI launch per target); `Publish release` run 47519556983 published v0.2.0 and verified the tag |
| 1046 | Verify all artifacts | `scripts/checksums.sh`, `scripts/check-version.sh`, `scripts/verify-release-assets.sh` (contents, permissions, extraction, architecture, `.deb`/`.dmg` metadata, version, smoke, GUI launch) | COMPLETE | GUI launch is automated ("keeps running"), not operated by hand (Gate 3) | native verification `--run --gui` on all four runners plus `--complete` in `assemble` (run 47503665768); after publication the downloaded assets re-verified on Windows 11: `SHA256SUMS` 10/10, manifest consistent, 12-file set, Windows binaries report 0.2.0 and pass the CLI smoke test (2026-12-05) |
| 1047 | Installer smoke tests | `scripts/smoke-installer-windows.ps1`; `.deb` and `.app` steps | PARTIAL | macOS: the disk image is mounted and its app run by the verifier, but no installation to /Applications is automated; manual install, upgrade and uninstall on real machines are Gate 3 | on clean runners in both release runs: Windows NSIS install, PATH, CLI from a new shell, GUI start, reinstall, uninstall; Linux `.deb` install, GUI start under Xvfb, removal |
| 1048 | Windows PATH & CLI command | NSIS `AddToPath` / `un.RemoveFromPath` (user PATH, REG_EXPAND_SZ, WM_SETTINGCHANGE) | PARTIAL | the Start-menu launcher and a real (non-runner) machine are not verified (Gate 3 I2/C1) | generated NSIS script inspected; `scripts/smoke-cli.ps1` passes in PS 5.1 and 7; **CI installer test passed** on `windows-latest` (new shell with the registry PATH resolves `jsonfmt` and passes the CLI smoke test; one PATH entry after reinstall; removed on uninstall) in runs 47497483440 and 47503665768 |
| 1084 | CLI install locations & alias | docs/CLI.md §5 install matrix | COMPLETE | shell completion not provided (documented) | – |
| 1085 | CLI build/release target matrix | release.yml matrix: the 4 D3 targets on native runners (x86_64 macOS now on `macos-15-intel` instead of cross-compiled); ci.yml `release scripts` | COMPLETE | ARM64 Linux/Windows CLI-only targets proposed, not added (would change D3) | both binaries built, tested and verified per declared target on native runners (release runs 47497483440, 47503665768); headless CLI job green; v0.2.0 ships exactly the 4 D3 targets |
| 1086 | Checksums & artifact manifest | `SHA256SUMS`, `manifest.json`, re-verification | COMPLETE | – | published with v0.2.0; independent check after download (2026-12-05): `sha256sum -c` 10/10 OK, `manifest.json` (version, kind, target, size, SHA-256) matches `SHA256SUMS` and GitHub's asset digests |
| 1087 | CLI install/update/uninstall/PATH tests | installer smoke scripts (reinstall, uninstall, new shell) | PARTIAL | true N-1→N upgrade possible only from the next release (0.2.0 → next); manual checks on real machines are Gate 3 | fresh install, same-version reinstall, uninstall and new-shell PATH resolution passed on the clean Windows runner; `.deb` install and removal on the Linux runner (both release runs) |
| 1089 | Cross-interface parity suite | cli `tests/parity.rs`, gui `worker.rs` tests, shared goldens; SPEC §9 differences | COMPLETE | – | all pass |
| 1090 | CLI standalone archives | `scripts/package-cli.sh` (+ `package-portable.sh` for GUI + CLI) | COMPLETE | – | Windows CLI and portable zips built and verified locally for 0.2.0 (2026-12-03); CI job `release scripts` builds and verifies the Linux CLI tar.gz on every PR; all four CLI archives published in v0.2.0, contents exactly `jsonfmt`, LICENSE, README.md, CLI.md, THIRD-PARTY-NOTICES.html, run on each native runner |
| 1091 | CI headless smoke on Linux | ci.yml job `headless` (no GUI libs, `ldd`, `env -u DISPLAY`) | COMPLETE | – | CI job `headless CLI smoke (Linux)` green: all CI jobs green on `main` after the PR #6 merge (`66948e3`, 2026-12-04, reported by the maintainer: 9/9 checks); smoke script passes locally |
| 1093 | Release gates & go/no-go | docs/RELEASE_CHECKLIST.md | COMPLETE | gates themselves still open | – |

### v0.1.0: Distribution

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1049 | Homebrew tap + cask | `packaging/homebrew/jsonfmt.rb` (formula, CLI) + `jsonfmt-gui.rb` (cask, GUI + CLI links) | BLOCKED | tap repo `ZuhaibSohail163/homebrew-jsonfmt` must be created and the `Packaging manifests` run approved (the published release now exists) | templates render with real checksums (local test) |
| 1050 | Verify brew install | `packaging.yml` job `homebrew` | BLOCKED | needs the approved `Packaging manifests` run on a macOS runner (release v0.2.0 exists) | – |
| 1051 | WinGet manifests | `packaging/winget/*.yaml` (nullsoft, user scope, `Commands: jsonfmt, jsonfmt-gui`) | PARTIAL | render with the v0.2.0 URLs and hashes (`Packaging manifests`, approval needed); "signed installer" depends on 1055 | rendered manifests pass `winget validate` (winget 1.30) |
| 1052 | winget-pkgs PR | – | BLOCKED | external submission, needs release + approval | – |
| 1053 | Verify winget install | – | BLOCKED | after the winget-pkgs merge | – |
| 1054 | macOS signing + notarization | hooks prepared (commented env in release.yml) | BLOCKED | Apple Developer ID certificate + account | – |
| 1055 | Windows Authenticode | – | BLOCKED | code-signing certificate or Azure Trusted Signing | – |
| 1056 | Automate tap sha256 bump | `scripts/render-packaging.sh`, `packaging.yml` (renders, tests, uploads for review; no push by design) | NEEDS REVIEW | release v0.2.0 exists; the `Packaging manifests` workflow has not been run (approval needed) | render tested locally |
| 1057 | Publish v0.1.0 GUI + CLI | draft-only release automation; v0.1.0 was never published, so this task is the v0.2.0 publication | COMPLETE | published unsigned under the approved Gate 4 waiver; Gate 3 manual tests were not done before publication and remain outstanding; Homebrew/WinGet tracked separately (not blocking, per the task) | **v0.2.0 published 2026-12-05** (`Publish release` run 47519556983, `release` environment approval): tag `v0.2.0` → `d08946b`, 12 verified assets with provenance for GUI and CLI on all four targets (RELEASE_CHECKLIST.md, "v0.2.0 release record") |
| 1077 | License, privacy, notices | LICENSE (MIT), docs/PRIVACY.md, `about.toml`/`about.hbs` → THIRD-PARTY-NOTICES.html in every package | COMPLETE | – | notices generated locally (cargo-about 0.9.3, 150 license entries) |
| 1078 | Troubleshooting | docs/TROUBLESHOOTING.md | COMPLETE | – | messages copied from real output |
| 1079 | Rollback & hotfix protocol | docs/RELEASE_CHECKLIST.md | COMPLETE | dry-run procedure documented, not yet exercised | – |
| 1088 | CLI quickstart & shell examples | docs/CLI.md §1 | COMPLETE | macOS/Linux shells not run (the Bash syntax was run in Git Bash) | commands run in Git Bash, PowerShell 7 and 5.1 |

### v0.2.0: features (Phase 4, 2026-12-02)

Task definitions were taken from the workbook (rows 59–64) and not renumbered. 1059's
"jq-style querying" was implemented as standardized RFC 9535 JSONPath (the task title says
JSONPath; jq syntax is not supported). Design decisions are in ADR 0011 (Proposed).

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1058 | JSON → TypeScript/Schema | `domain/generate/` (shared inference; separate TypeScript and draft 2020-12 renderers); `convert --to typescript\|json-schema`; GUI Convert picker; SPEC §4.5–4.6 | COMPLETE | types describe one sample (stated in the output) | unit + 4 integration + property tests; every schema meta-valid and accepting its sample (independent `jsonschema` crate); **`deno check` type-checks every generated file** and assigns each sample to its root type (opt-in test, run 2026-12-02); 14 new goldens; CLI and GUI parity |
| 1059 | JSONPath query pane | `domain/query/` (RFC 9535 parser + bounded evaluator); `jsonfmt query [--paths]`; GUI JSONPath box; SPEC §4.7 | COMPLETE | `match()`/`search()` unsupported (no regex engine); GUI not clicked through by hand | RFC 9535 Table 2; **JSONPath Compliance Test Suite 672/672 applicable cases** (66 regex cases skipped); CLI black-box and parity; GUI state tests (trimming, invalid, stale) |
| 1060 | JSON diff view | `domain/diff.rs`; `AppContext::{parse, compare}`; `jsonfmt diff [--format json-patch]` (exit 6 when different); GUI *Compare with file/clipboard* with colored lines; SPEC §4.8 | COMPLETE | arrays compared by position (documented); GUI not clicked through by hand | unit tests; property test: applying the JSON Patch to the left document yields the right one (2,048 cases); CLI black-box (exit 0/6, errors name the file); GUI state tests |
| 1061 | Tree view | GUI `tree.rs` (expansion state, 500-child chunks, viewport window) over `domain::outline`; Text/Tree switch | NEEDS REVIEW | not exercised by hand: expand/collapse and large-tree scrolling were not interactively verified (see "GUI interaction attempt" below); mouse-only (iced) | 7 tree tests incl. a 1,000,000-element document; GUI state tests (never modifies the input, stale rebuild); view smoke test (only the viewport's rows built) |
| 1062 | Syntax highlighting | GUI `highlight.rs`: iced `Highlighter` over `domain::tokenize_line`, theme-dependent colors; input and JSON/diff outputs | NEEDS REVIEW | light theme not viewed on screen; selection/editing with highlighting not exercised by hand; a key whose `:` is on the next line is colored as a string | token classification tests; **WCAG AA contrast ≥ 4.5:1 test for every color in light and dark**; window captures on Windows show highlighting in the dark system theme in the input and, after a real (window-posted) click on Format, in the formatted output |
| 1063 | Auto-update check | Back in v0.2.0 at the maintainer's request (D20, superseding D18; ADR 0012). Core: `domain::update` (SemVer, channels, defensive release-list reader, installation classification, asset choice, manual steps, `UpdateReport`/JSON), `application::update` (`UpdateChecker::report`), `infrastructure::update` (`GithubReleaseSource`: HTTPS via `ureq` + rustls, 10 s, 2 MiB, status/content-type checks; installation detection), `jsonfmt_core::update_checker`. CLI `jsonfmt update [--check] [--pre] [--json]`; GUI *Help → Check for updates…* dialog. Release workflow attests every asset; publish verifies the attestations. SPEC §10, PRIVACY.md | NEEDS REVIEW | **observed against the real release on Windows only** (2026-12-05): the released CLI archive's `jsonfmt update --check` printed "JSON Formatter 0.2.0 is up to date" (exit 0) and `--json` reported channel stable, latest 0.2.0, the release URL and notes. Not yet observed on macOS/Linux, from installed packages, with an available update (first possible with the next release), or with `--pre`. GUI dialog not operated by hand (TESTING.md step 16; a window-message attempt on 2026-12-03 could not open the Help menu). ADR 0012 Accepted (2026-12-03). Automatic installation is task 1117 | 29 core unit tests (mock HTTP server: timeout, offline, 403/404/429/500, content type, size, no user data in the request) + 3 asset-contract tests against a real-shaped API fixture and BUILD.md; 7 CLI black-box tests incl. **no network for every other command**; 3 CLI + 12 GUI unit tests (dialog states, cancel, stale results, modal, link allow-list); architecture rules for the HTTP client; release build verified to ignore the debug test endpoint; installation detection verified on real portable/installer/CLI layouts (2026-12-03) |

**GUI interaction attempt (2026-12-02).** To avoid global input, mouse and keyboard messages were
posted only to the `jsonfmt-gui` window started for the test, and only that window was captured
(`PrintWindow`). One click (Format) took effect: the formatted output appeared with highlighting.
Later clicks (Tree view, theme picker) and all typed text did not reach the app or were not
repainted. iced/winit ignore keyboard input while the window is not truly focused, and taking
real focus would need global input, which was not used. So **none of the following was verified
by hand**: light/dark theme switching, typing and selecting text, clipboard copy and paste,
tree expand/collapse and large-tree scrolling, typing a JSONPath query, comparison,
TypeScript/JSON Schema conversion through the picker, file open/save dialogs, error banners from
interaction, and the narrow layout. All of these are covered by automated state and view tests
(TESTING.md), and must be checked by hand with TESTING.md steps 11–16 before release.

### v0.2.1 installation and release signing (ADR 0013)

New tasks (2026-12-05, maintainer request after macOS installation problems with v0.2.0),
revised 2026-12-06 after the security and installation review. A packaging patch: no new app
features; the only code change is the release asset names (update check and tests); the
workspace version is 0.2.1. The work is **uncommitted**. Statuses stay unchanged in this
revision: nothing below ran natively on macOS or Linux or in a release run.
Release v0.2.1 (assignment of 1118–1120 in the plan workbook). Dependencies: 1118 on 1045,
1086, 1090 (release pipeline, checksums, provenance); 1119 on 1118 (signature) and 1120 (macOS
app); 1120 on 1044, 1045 (packaging, release pipeline). Work units (the workbook's estimate
units): 1118 = 2, 1119 = 3, 1120 = 2; v0.2.1 total 3 tasks / 7 units.

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1118 | Release signing key for `SHA256SUMS` | `scripts/release-signing-key.sh` (maintainer, once; refuses paths in the repository, also case-variant or via links, and in any Git working tree; never overwrites; owner-only permissions; removes a partial key), `scripts/sign-release.sh` (well-formed `SHA256SUMS` only; private temp file in `RUNNER_TEMP`, removed on every exit), `release-sign.yml` (ADR 0014; started by tag-push Release runs, runs from `main`) job `sign` in the **`release` environment** (reviewer, `main` only; receives only `SHA256SUMS`; secret only in the signing step) after `gate` (tag, commit on `main`) and `verify` (12 files, provenance pinned to tag and commit), `draft` (14-file verification); `checksums.sh` (manifest `platform`) / `verify-release-assets.sh` (`--complete [--unsigned]`: exact set, well-formed and duplicate-free `SHA256SUMS` listing exactly the 10 packages, manifest consistency, signature and attached key against the committed key); draft and publish re-verification; asset names `jsonfmt-<v>-<platform>…` (BUILD.md) | NEEDS REVIEW | key blocker resolved 2026-12-06: production key created by the maintainer (fingerprint `cafb5a516eaa3bf45702a07dc361bc1824189fa4cef64b1f5e8f8b3cac1280d6`), stored only as the `release` environment secret, plain file deleted and encrypted backup checked (maintainer-confirmed). Pending: commit of the public key and scripts to `main`; the first real signing on GitHub (`v0.2.1-rc.1` sign and draft jobs); the v0.2.1 repository settings (RELEASE_CHECKLIST.md Gate 0) | public key and both embedded copies checked 2026-12-06: identical, same fingerprint; `gh secret list --env release` shows `JSONFMT_RELEASE_SIGNING_KEY` (2026-12-06T05:48:42Z), `gh secret list` shows no repository secret; `test-release-signing.sh` 59/59 locally (Git Bash, 2026-12-06, with the production public key embedded); `update_assets` asset contract 3/3; CI `release scripts` step defined, not yet run; `release-sign.yml` never run; `test-release-tag.sh` 85/85 (13 `on-main`, 12 `ci-passed`, 13 `rc-validated` cases); read-only against the real API: `on-main` accepted the v0.2.0 commit, `ci-passed` accepted `d08946b` (CI run 47497171976, the Gate 1 evidence) and `95fd450` and refused PR commit `b82d70c` (no push run on `main`), `rc-validated` refused v0.2.0 (its candidate was never tagged); `release_workflows.rs` 8/8, and 9 deliberate weakenings (secret in `release.yml`, provenance without `--source-ref`, `pull_request` trigger, gate without `ci-passed`, prepare without `rc-validated`, extraction in `draft`, cache in `sign`, CODEOWNERS without `/scripts/`, drifted required-job list) each made it fail; the verify/sign/draft step scripts run locally on a synthetic 12/14-file set with a throwaway key: good set accepted, 9 tampering cases refused; `test-release-signing.sh` 59/59 incl. "an archive whose listing fails is never extracted" (symbolic-link case SKIPPED on Windows, runs on Linux/macOS CI) |
| 1119 | Installation scripts (`install.sh`, `install.ps1`) | per-user app + CLI (default) or `--cli-only` on all 4 targets, signature → SHA-256 → archive entry check → `--version` before any change, fixed repository, latest stable release only (`/releases/latest`), receipt-based upgrade/uninstall that removes only managed files, failed upgrade keeps the old install, no duplicate PATH entries, interactive/unattended, macOS quarantine removal only for the installed app, only with consent and never implied by `--yes`; Linux: GUI library check with `apt`/`dnf` instructions, no `sudo`; Windows: body in a child scope, so `irm \| iex` leaves the caller's session unchanged and never closes it; docs/INSTALL.md | NEEDS REVIEW | not yet run natively on macOS or Linux, nor against real packages (release.yml end-to-end steps); the one-step `irm \| iex` form in a real interactive window (TESTING.md I7) | `test-install.sh` 87/87 (Git Bash with fake platform tools; also with dash as `sh`); `test-install.ps1` 53/53 in PowerShell 5.1 and 7, incl. 10 session-isolation checks (PATH-writing cycle runs on CI only); a deliberately broken isolation was caught by the tests; never run as a real installation on the maintainer's machine |
| 1120 | macOS ad-hoc signed app and `.dmg` without licence prompt; Linux `.deb` run-time dependencies | `scripts/package-dmg.sh` (inside-out `codesign --sign -`, `hdiutil create` UDZO); `release.yml` builds `--formats app` then this script; verifier checks `codesign --verify --deep --strict`. `.deb` Depends (`crates/jsonfmt-gui/Cargo.toml`): libc6 (>= 2.35), libgcc-s1, the X11/xkbcommon/Wayland libraries loaded with `dlopen` (incl. libxkbcommon-x11-0, libx11-xcb1); `scripts/test-deb-clean.sh` in a clean `ubuntu:22.04` container | NEEDS REVIEW | needs a macOS run (release.yml) and a browser-downloaded copy on a real Mac (TESTING.md I7) to confirm "Open Anyway" instead of "damaged"; not notarized (accepted by the v0.2.1 Gate 4 waiver, approved 2026-12-06); the `.deb` Depends need the container test and a Wayland session | script syntax only (`bash -n`); no macOS or Linux available here; library list derived from the vendored winit/x11-dl/xkbcommon-dl sources and kept equal to `install.sh` by `test-install.sh` |

### v0.3.0: SyntaxDesk modernization, Phase 1 (design system and brand assets)

Maintainer-approved plan of 2026-12-10: rename the desktop app to **SyntaxDesk** with a new
shell following the reference design UI2, in five phases; internal identifiers, the CLI,
package identifiers and release asset names stay. Branch `feature/syntaxdesk-ui-modernization`,
**uncommitted**. Phase 1 only; Phases 2–5 (shell, tool migration, packaging and branding,
release validation) await approval. IDs `SD1.x` are not yet in the plan workbook.

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| SD1.1 | Design tokens and shared styles | `jsonfmt-gui/src/theme/` (ADR 0015, docs/DESIGN_SYSTEM.md): Midnight Dark / Cloud Light tokens with the approved values, `*_text` contrast shades, darker primary hover fill, light warning color; `styles.rs` for every widget kind; metrics and native fonts. Light syntax color for numbers `#098658` → `#00704A` (contrast) | NEEDS REVIEW | used by the whole shell since Phase 2 (the `dead_code` allowances are removed); System theme follows the OS (SD2.6) | 8 token tests (approved values, WCAG text ≥ 4.5:1 on 3 surfaces, labels on accent fills, non-text ≥ 3:1, syntax colors on both editor backgrounds) and 3 style tests; rendered in both themes on Windows with `examples/design_preview.rs --screenshot` (2026-12-10); not rendered on macOS or Linux |
| SD1.2 | Interface icons | Lucide icon font, lucide-static 1.89.0 unmodified (`assets/fonts/lucide/`, npm integrity and SHA-256 recorded), `ui/icons.rs` (43 icons since Phase 2, `glyph`, `icon_button` with required tooltip); `about.hbs` reproduces the license | NEEDS REVIEW | full 1.07 MB font approved 2026-12-11 (no subsetting); loaded once at start-up through the application builder | 5 icon tests (family name, every codepoint has a non-empty glyph, unique, pinned file hash, notices contain the exact license); every glyph seen in the preview next to its name |
| SD1.3 | Logo and platform icon assets | `assets/brand/syntaxdesk.svg` (approved master), pixel-aligned `syntaxdesk-16.svg` / `-24.svg`; `tools/icon-gen` (separate workspace, `resvg` 0.51, dev only): PNG set, ICO (16–256), ICNS (16–1024 incl. @2x), window RGBA, preview sheet | NEEDS REVIEW | `assets/icons/` **not replaced** until the maintainer approves the 16/24 px previews; executable/installer embedding is Phase 4 | 5 generator tests (ICO sizes and 32-bit entries, ICNS structure, small variants pixel-exact, deterministic output, variants only at their size); two runs byte-identical; preview reviewed |
| SD1.4 | Editor line numbers: feasibility | iced 0.14 `text_editor` exposes `line_count` and `cursor` (byte column) but no scroll offset or wrapped lines; only wheel scrolling is reported | NEEDS REVIEW | gutter deferred (ADR 0015 §6); line/column and line count are in the status bar since Phase 2 (SD2.8) | API read in the vendored iced 0.14 sources (`iced_widget` 0.14.2, `iced_graphics` 0.14.0) |

### v0.3.0: SyntaxDesk modernization, Phase 2 (application shell)

Approved 2026-12-11. **Uncommitted**, branch `feature/syntaxdesk-ui-modernization`. This phase
does not make v0.3.0 releasable: versions, changelog, packaging names and icons are unchanged.
Evidence common to all rows: full local gate `scripts/check.ps1` on Windows 11, 2026-12-11:
**423 passed, 0 failed, 2 ignored** (Phase 1 baseline 391/0/2; the GUI crate 144 unit tests,
of them 20 new shell transitions, 4 view, 2 shortcut, 4 registry, 2 menu-placement); `git diff
--check` clean; screenshots of the running shell in [assets/design/screenshots/](../assets/design/README.md#screenshots).
Nothing was run on macOS or Linux.

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| SD2.1 | Tool registry and sidebar | `tools.rs` (11 tools in JSON, Converters, Generators; only tools the engine supports), `view/chrome.rs` sidebar: search (Cmd/Ctrl+K, Enter opens the first match), collapsible groups, active/hover states, footer with Settings, Check for Updates, About SyntaxDesk and the version | NEEDS REVIEW | dedicated per-tool workspaces followed in Phase 3 (SD3.1) | registry tests (engine targets match, unique, search); shell tests for search, Enter, groups; screenshots 01–03 |
| SD2.2 | Switching tools keeps data | `App::update_shell`: `SelectTool` changes only shell state and, for converters/generators, the target format | NEEDS REVIEW | – | tests: input, unsaved state, output and running job survive switching; stale results are still rejected; cancel still works |
| SD2.3 | In-window menu bar | `view/chrome.rs` File, Edit, View, Tools, Help; `ui/dropdown.rs` controlled overlay (placement inside the window, click-outside dismiss); native OS title bar kept | NEEDS REVIEW | keyboard navigation inside menus is not available (iced 0.14 has no focus for buttons) | tests: menu entries follow state, Esc and shortcuts close menus, dialogs from menus; placement unit tests; screenshot 07 shows an open menu (click interaction checked only through state tests) |
| SD2.4 | Workspace header, toolbar, panels | `view/workspace.rs`: header tile, toolbar (Format, Minify, Validate, Convert ▾, Generate ▾, Compare ▾, Indentation, Sort keys; per-tool since SD3.1), `pane_grid` panels with a divider clamped to 25–75 %, output header names the producing operation ("Previous operation: …" from another tool) | NEEDS REVIEW | dragging the divider not exercised by hand | split-limit and header tests; screenshots 01, 05 |
| SD2.5 | Responsive layout | `app/shell.rs`: auto-collapse below 960 px (it can still be opened, taking width from the workspace), stacked panels below 760 px, compact header below 600 px, minimum window 640×420 (was 480×360), wrapping toolbar | NEEDS REVIEW | live resizing only seen in the capture harness, not dragged by hand | shell tests for every threshold; view builds in every shell state; screenshot 04 at 640×420 |
| SD2.6 | Themes | Midnight Dark, Cloud Light, System (follows the OS at start and on change through `system::theme_changes`; no preference → Midnight Dark); menu-bar toggle; theme objects cached | NEEDS REVIEW | OS theme change seen only in tests, not by switching Windows' setting | theme tests; screenshots in both themes |
| SD2.7 | Shortcuts | Cmd/Ctrl+K (search) and Cmd/Ctrl+B (sidebar) added; every previous shortcut kept | NEEDS REVIEW | – | `shortcuts.rs` tests incl. no duplicate bindings; shell tests |
| SD2.8 | Status bar | `view/status.rs`: status or running job with Cancel; input facts: Ln/Col (character column from the editor's byte column), lines, size, UTF-8, indentation setting, content type; large previews report full-document size and lines with "Preview: first 1 MiB"; statistics cached on input change (`InputStats`), never computed while drawing; no cursor for the read-only output | NEEDS REVIEW | the indentation shown is the setting, not detected from the input | tests: UTF-8 column, statistics, facts text |
| SD2.9 | Settings and shortcuts dialogs | `view/dialogs.rs`: Settings (theme, indentation, sort keys, CSV formula safety; session only in Phase 2; remembered since Phase 4, SD4.3) and the shortcut list; modal | NEEDS REVIEW | persistence is Phase 4 | tests: modal, Esc closes, opened from menu and sidebar |

**Size and performance (Windows 11, 2026-12-11).** Release `jsonfmt-gui.exe`: 14,556,160 bytes
(13.88 MiB), compared with the 13.2 MB baseline the maintainer recorded for v0.2.x before the
modernization. Most of the difference is the bundled Lucide font (1.07 MB). Installer size,
start-up time and processing time were **not measured** in this phase. The shell adds no work
proportional to document size while drawing: statistics are computed once per input change.

**Release-notes draft (UI changes, not final):** SyntaxDesk shell with an in-window menu bar,
a searchable sidebar of tools grouped as JSON, Converters and Generators, a workspace header and
shared toolbar (Convert, Generate and Compare menus), resizable input/output panels, and a
status bar with cursor position, line count, size and encoding. New Midnight Dark and Cloud
Light themes; System follows the OS, also while running. New shortcuts Cmd/Ctrl+K (search
tools) and Cmd/Ctrl+B (sidebar). The window adapts down to 640×420. All operations and
shortcuts of v0.2.x are unchanged.

### v0.3.0: SyntaxDesk modernization, Phase 3 (tool workspaces)

Approved 2026-12-11. **Uncommitted**, branch `feature/syntaxdesk-ui-modernization`; not a
release (no version, changelog, tag or packaging change). Evidence common to all rows: full
local gate `scripts/check.ps1` on Windows 11, 2026-12-11: **444 passed, 0 failed, 2 ignored**
(Phase 2: 423/0/2; the GUI crate now has 165 unit tests, 21 new: 17 workspace transitions, 3
view, 1 registry); `git diff --check` clean; screenshots in
[assets/design/screenshots/phase3/](../assets/design/README.md#screenshots). Nothing was run on
macOS or Linux. Interactive checks by hand (mouse, keyboard, live resizing, OS theme change)
were **not** done: they need desktop interaction that was not approved; see the rows.

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| SD3.1 | Per-tool workspaces | `view/workspace.rs`: a toolbar and result panel per tool; `tools.rs` `Tool::options()` lists the options that change each tool's result (e.g. CSV formulas only for CSV, no indentation for CSV, nothing for Validator) | NEEDS REVIEW | – | registry test for the options; view tests build every tool's workspace, toolbar and panel; screenshots 01–13 |
| SD3.2 | Contextual toolbar and overflow | one primary action per workspace; Formatter: full UI2 toolbar from a 900 px workspace, **More ▾** (Convert, Generate, Compare) below, Minify and Validate also in More below 720 px (`app/shell.rs` `ToolbarFit`); the CSV picker left the Formatter, fixing the wrap at 1280 px | NEEDS REVIEW | – | tests: fit at 1440/1280/1100/640 px and with a collapsed sidebar; More holds exactly what the toolbar hides; every workspace action is reachable from the Tools menu; screenshots 14–16 |
| SD3.3 | Validator | verdict card from the finished job only (`Validation`, revision-tagged): valid with the top-level type, invalid with line/column (`DomainError::location`) and message; stale note after an edit | NEEDS REVIEW | – | tests: no verdict before completion, line/column, cancelled/superseded/crashed leave none, kept across tool switches; screenshots 03, 04 |
| SD3.4 | Tree Viewer | dedicated tree panel reusing the v0.2.0 tree (lazy rows, chunks, virtual scrolling, collapse all); Build/Refresh tree only on request; *Tree view* from other workspaces opens it | NEEDS REVIEW | – | tests: rebuild only on request, routing from Minify; existing tree tests unchanged; screenshot 05 |
| SD3.5 | JSONPath workspace | query field, Run Query, Show paths in the toolbar; Enter runs; results panel; Tools ▸ JSONPath query… opens it | NEEDS REVIEW | – | existing query tests; new menu test; screenshot 06 |
| SD3.6 | Diff with JSON Patch | `worker::compare` parses both documents once and asks the core for the text report and the JSON Patch (`DiffFormat::JsonPatch`); *Differences* / *JSON Patch* tabs; copy and save use the shown view (`.diff.txt` / `.patch.json`); *Patch indentation* | NEEDS REVIEW | the second rendering is always produced (measured below) | tests: patch equals the core's patch, copy/save/write use the shown view, indent setting, another operation ends the comparison, stale after edit, failed comparison keeps the output; screenshots 07, 08 |
| SD3.7 | Converters and generators | "Convert to XML/CSV/YAML", "Generate TypeScript/JSON Schema" as the primary action with that tool's options; engine semantics unchanged | NEEDS REVIEW | – | tests: actions name their output; CSV formula `Reject` unchanged; screenshots 09–13 |
| SD3.8 | Previous-operation labels and shared state | one input and one output; switching tools keeps input, unsaved state, output, running job, verdict, comparison and view | NEEDS REVIEW | – | tests for each; architecture tests unchanged |
| SD3.9 | Indentation range | investigated: core and CLI accept 1–16 spaces or Tab; the GUI has offered 2, 4, 8 and Tab since v0.1.0 (`a39d2e0`), so nothing was removed | NEEDS REVIEW | a full 1–16 picker was proposed here; approved and implemented in Phase 4 (SD4.1) | code and history read |
| SD3.10 | Highlighting of non-JSON outputs | investigated: JSON Schema and JSON Patch are JSON-highlighted; XML, YAML and TypeScript are plain text, because the only tokenizer (`jsonfmt_core::domain::tokenize_line`) is JSON | NEEDS REVIEW | adding XML/YAML/TypeScript highlighting needs new tokenizers (new core API, no new crates); approved and implemented in Phase 4 (SD4.2) | – |

**Size and performance (Windows 11, 2026-12-11).** Release `jsonfmt-gui.exe`: 14,575,104 bytes,
+18,944 bytes (+0.13 %) against Phase 2 (14,556,160). The Diff workspace now renders the JSON
Patch as well as the text report. Measured with the CLI release build on two 5.8 MiB documents
(100,000 records, 10,000 changed values), three runs each: `diff --format text` 617–662 ms,
`--format json-patch` 614–629 ms, parsing both alone (`validate`) 464–505 ms. The GUI parses once
and renders both, so the extra cost is one rendering, roughly 110–160 ms for that input,
estimated from these numbers (the GUI path itself was not timed). Start-up time and installer
size were not measured.

**Release-notes draft additions (UI, not final):** every tool has its own workspace with one
primary action and only its options; the JSON Validator shows a clear verdict with line and
column; JSON Diff shows the differences or the equivalent JSON Patch, and copies or saves the
one shown; the Tree Viewer builds the tree on request; the toolbar fits narrow windows with a
More menu.

### v0.3.0: SyntaxDesk modernization, Phase 4 (preferences, highlighting, installed branding)

Approved 2026-12-11 (ADR 0016). Not committed; no version bump, tag or release.

| ID | Item | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| SD4.1 | Indentation 1–16 and Tab | presets 2/4/8/Tab plus *Custom…* with a 1–16 drop-down (`view/workspace.rs` `indent_control`), in every toolbar that indents and in Settings; core `IndentStyle::spaces` validates; applies to Format, conversions, query results and the JSON Patch view | COMPLETE | – | `app/tests.rs` `indentation` (6: every width 1–16 and Tab formats correctly, out-of-range ignored, custom/preset transitions, reaches conversion, query and patch, works in Settings); view test |
| SD4.2 | XML, YAML, TypeScript highlighting | line tokenizers in `jsonfmt-core` `domain/syntax/{xml,yaml,typescript}.rs` (lexical, no parser, no new crate); `highlight::Language::of(OutputFormat)`; the language comes from the job's own target, so previous-operation output keeps its colors (bug fixed: it came from the currently selected target); 4 new colors per theme | COMPLETE | multi-line comments/CDATA/block scalars are colored line by line (documented) | core: 15 unit + 3 integration (`tests/syntax.rs`: golden token streams, every prefix of every line); GUI: contrast test over all 14 colors, truncated lines in every language, `highlighting` (3) |
| SD4.3 | Preferences | `preferences.rs` (6 values, hand-written `key = value` subset, 16 KiB bound, tolerant reader, per-platform location); debounced (400 ms) off-thread saves with a generation gate; save before close; Reset to defaults; responsive collapse not persisted; Warning status level | COMPLETE | – | `preferences` unit tests (9) and `app/tests.rs` `persistence` (11); see TESTING.md |
| SD4.4 | Production icons | `assets/icons/` regenerated from `assets/brand/` with `tools/icon-gen` (preview byte-identical to the approved one) | COMPLETE | – | file sizes and preview compared |
| SD4.5 | Windows executable resources | `build.rs` + build-only `embed-resource` 3.0.12: icon, VERSIONINFO (ProductName/FileDescription SyntaxDesk, OriginalFilename `jsonfmt-gui.exe`, version from Cargo.toml) | COMPLETE | – | `tests/resources.rs` (every `icon.ico` image and the version strings are in the exe); `(Get-Item).VersionInfo` and the extracted icon checked by hand on Windows 11 |
| SD4.6 | Packaging metadata | `product-name = "SyntaxDesk"`; Debian `package-name = "json-formatter"` pinned (the published v0.2.1 control file says `Package: json-formatter`; docs said `jsonfmt-gui`, corrected); desktop file stays `jsonfmt-gui.desktop`; installer icon; Homebrew cask `SyntaxDesk.app` (token unchanged, zap removes the preferences); WinGet PackageName SyntaxDesk + AppsAndFeaturesEntries (identifier unchanged); DMG volume SyntaxDesk | NEEDS REVIEW | macOS `.app`/DMG and Linux `.deb` not built here (Windows only) | `tests/resources.rs`; Windows installer built locally |
| SD4.7 | Installer migration | NSIS template copied from cargo-packager 0.11.8 (`packaging/nsis/`, MIT) with 4 marked changes: remove a validated JSON Formatter v0.2.x install only after the new one is complete (every file and registry value written; Phase 5 gate), shortcuts without explicit AppUserModelID, uninstaller icon | NEEDS REVIEW | **not run on any machine yet**: needs the CI job `installer-windows` (added, not triggered) or a disposable VM | `makensis` compiles it; `scripts/test-installer-migration-windows.ps1` (upgrade, unexpected folder/publisher, failing old uninstaller, reinstall, uninstall keeps preferences) |
| SD4.8 | Scripts and updater | `install.ps1` knows both folders and finds the installed version's folder; `install.sh` installs `SyntaxDesk.app`, falls back to `JSON Formatter.app` for v0.2.x images, removes the old bundle it installed; updater steps say SyntaxDesk; smoke and e2e scripts use the new folder | COMPLETE | e2e scripts run only in the release workflow | `test-install.ps1` 54/54 in PowerShell 7 and 5.1; `test-install.sh` 94/94 (new rename tests); core update tests |
| SD4.9 | Branding texts | `jsonfmt-gui --help` header, update-dialog refusal, docs, README, INSTALL, TROUBLESHOOTING, CLI.md, PRIVACY | COMPLETE | `jsonfmt-gui --version`, `jsonfmt --version`, the update headline "JSON Formatter X is up to date" and the release title are unchanged (compatibility / release decision) | launch test pins `--version` and the help header |
| SD4.10 | Screenshots and verification | `assets/design/screenshots/phase4/` (01–09 rendered by `shell_screenshots --phase4`; 10 the dev build's own window with its title-bar icon) | NEEDS REVIEW | installed-application branding (Start menu, taskbar, pinning, Alt+Tab, Explorer, Installed apps, installer and uninstaller UI, macOS, Linux) **not observed**: no disposable machine; manual click-through of the new controls **not performed** (no desktop-automation tool in this session), so those behaviours rest on state and view tests only | images reviewed |

**Phase 4 measurements (2026-12-11, Windows 11 x64, release builds, this machine):**

- Full gate `pwsh scripts/check.ps1`: 495 passed, 0 failed, 2 ignored (Phase 3: 444/0/2).
- `jsonfmt-gui.exe` 14,773,760 bytes (Phase 3: 14,575,104; +198,656, of which ~108 KB is the
  embedded icon); `jsonfmt.exe` 3,220,480 bytes; local NSIS installer 6,695,690 bytes
  (published v0.2.1 installer: 6,225,642).
- Start-up: ~~the main window exists 30–36 ms after process start~~ **withdrawn in Phase 5**:
  `MainWindowHandle` is a hidden window iced creates first, not the visible one. Corrected
  figures are in the Phase 5 measurements below.
- GUI engine path, measured through the GUI's own `worker` functions in a throw-away release
  example (not the CLI), 2,345,561-byte input of 20,000 objects, best of 5: Format 99 ms, to XML
  106 ms, to YAML 99 ms, to TypeScript 98 ms; JSON Diff + JSON Patch (`worker::compare`, two
  2.3 MB documents, 200 changes) 247 ms.
- Highlighting, all lines of those outputs (an upper bound: iced highlights only lines it lays
  out): JSON 300,002 lines 25 ms (0.08 µs/line), XML 300,003 lines 46 ms (0.15 µs/line), YAML
  220,000 lines 23 ms (0.10 µs/line); plain-text baseline 2–3 ms. The TypeScript output of that
  sample is 20 lines (one interface); its per-line cost was 0.14 µs.
- Not measured: frame times while scrolling and typing in the live window.

**Release-notes draft additions (Phase 4, not final):** JSON Formatter is now SyntaxDesk, with
a new icon in the app, installer, Start menu and shortcuts; the `jsonfmt` command, package names
and update channel are unchanged. Upgrading on Windows replaces a JSON Formatter v0.2.x
installation in place: the new version is installed first and the old one is removed only if it
is the expected unmodified per-user installation. Indentation can be any width from 1 to 16
spaces or a tab. XML, YAML and TypeScript output are syntax-highlighted. Theme, indentation,
sort keys, CSV formula safety, the sidebar and the panel split are remembered between sessions
(documents never are), with *Reset to defaults* in Settings.

**Phase 4 requirements as recorded before approval:** integrate the
approved Structured logo (`assets/brand/`, master SVG and size variants are the source of truth,
not regenerated) in the installed application: Windows executable icon resources and version
metadata (build-only resource embedding), window and title bar, Start menu, desktop shortcut,
taskbar and pinned taskbar (investigate grouping), Alt+Tab, Explorer, Installed apps and
Programs and Features, installer executable and UI, uninstaller, About dialog; macOS `.app`,
Finder, Dock, bundle metadata and DMG with the bundle id unchanged; Linux desktop entry,
launcher, icons and window icon with the Debian package name and desktop-file id unchanged. No
new runtime dependency without approval, no icon-cache or system-setting changes, no unrelated
registry edits. Verify with real packaged builds and screenshots; report platforms that could
not be verified. The production icon replacement still needs visual approval. Review
`--help`, `--version`, installer and update texts together with scripts that parse them; keep
every identifier (crate and executable names, bundle id, WinGet id, Debian name, Homebrew cask
token, release asset names, repository and update URLs). Never modify or uninstall the
maintainer's installed application.

### v0.3.0: SyntaxDesk modernization, Phase 5 (validation and refinement)

Approved 2026-12-11. Not committed; no version bump, tag or release. **Milestone status:
implementation complete with validation pending** (the pending items need GitHub CI runs of
this branch or a disposable machine; see SD5.3, SD5.5–SD5.8).

| ID | Item | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| SD5.1 | Dependency advisories | serde_json 1.0.154 → 1.0.157 (RUSTSEC-2026-0649, -0650, -0659; the affected `raw_value` feature and `bool`-keyed maps are not used); serde/serde_core/serde_derive 1.0.229 (yanked) → 1.0.230; ttf-parser (unmaintained, RUSTSEC-2026-0192) replaced by `skrifa` 0.42 in the GUI's icon-font tests (dev-only; already in the lock file through iced); jsonschema 0.64.1 → 0.65.0 (dev-only; 0.64.1 no longer compiled against serde_json 1.0.157's `arbitrary_precision`) | COMPLETE | ttf-parser remains a transitive dependency of iced (outside the `unmaintained = "workspace"` scope); narrow `cargo update -p … --precise` only | `cargo deny --locked check`: advisories, bans, licenses, sources ok; full gate |
| SD5.2 | Branding texts | update headline "SyntaxDesk X is up to date", release title "SyntaxDesk vX", CLI.md intro, release-notes macOS line; the release key label, `--version` outputs, identifiers and historical texts unchanged on purpose | COMPLETE | – | core, CLI unit and `tests/update.rs` pin the headline |
| SD5.3 | Installer migration hardening | the old installation is removed only when every file and registry value of the new one was written (NSIS silently "ignores" an unwritable file); otherwise a warning and the old one is kept. Migration test script: fresh install, `/NS`, unrelated installs kept, missing old uninstaller, incomplete install and recovery. CI job `installer-windows` uses the **signed published v0.2.1 setup** (verified against `SHA256SUMS.sig` with the repository key) | NEEDS REVIEW | **not yet run on GitHub** | NSIS error-flag behaviour reproduced locally with a minimal installer; installer compiles; script parses in PowerShell 5.1 |
| SD5.4 | Linux portable icon | the Linux portable archive ships `jsonfmt-gui.png` (256 px); `install.sh` points the desktop entry at it, falls back to `accessories-text-editor` for older archives; verifier expects it | COMPLETE (scripts) | not observed on a Linux desktop; desktop environments may cache icons until the next login | `test-install.sh` 99/99, `test-release-verify.sh` 39/39, archive built with stand-in binaries |
| SD5.5 | Installed branding evidence | `scripts/capture-installed-branding-windows.ps1` (CI or `-DisposableMachine` only): installer page, saved icons, desktop, title bar and taskbar, Alt+Tab, Start menu, Explorer, Installed apps, Programs and Features, uninstaller page; artifact uploaded by `installer-windows` | NEEDS REVIEW | **no installed-application screenshot exists yet**; pinning, grouping (AUMID) and macOS/Linux need [MANUAL_QA.md](MANUAL_QA.md) section B/C | – |
| SD5.6 | Cross-platform packages | CI job `packages` (Linux `.deb`, macOS arm64 and x64 `.app`/`.dmg`): release scripts, release verifier with GUI launch, identifier and icon checks, `.deb` install/remove | NEEDS REVIEW | **not yet run**; macOS and Linux results are unverified | – |
| SD5.7 | UI review against UI2 | fixed: Ctrl+K hint in the empty search field; thin scrollbar on the collapsed rail (the default covered icons at 640×420). Line-number gutter and native title bar remain documented deviations | COMPLETE | – | `assets/design/screenshots/phase5/`; full gate |
| SD5.8 | Manual QA | [MANUAL_QA.md](MANUAL_QA.md): A1–A41 (development build, isolated settings), B1–B19 (disposable Windows VM), C1–C4 (macOS, Linux) | NOT STARTED | needs a person at a desktop; OS theme change left to the maintainer | – |
| SD5.9 | Settings review | `preferences.rs` and PRIVACY.md reviewed; only the 6 display preferences are stored; release builds read `%APPDATA%\SyntaxDesk\settings.toml` and launches without changes wrote nothing | COMPLETE | – | `preferences` and `persistence` tests; observed on this machine |
| SD5.12 | First CI run (PR #14, run 48779599722, commit 566ffdf) | 7 of 13 jobs failed, from 4 causes, fixed afterwards: (1) `tests/resources.rs` helpers used only by the Windows test were dead code on Linux/macOS (`-D warnings`; broke fmt + clippy, test ubuntu/macOS, coverage) → `#[cfg(windows)]`; (2) `owned_ttf_parser` 0.25.1 was yanked upstream (also affects `main`) → 0.25.3; (3) the migration test installed v0.2.1 without `/D`, so after the custom-folder scenario the old installer reused that folder (it remembers it in `HKCU\Software\Zuhaib Sohail\JSON Formatter`) and the "unexpected publisher" check looked in the wrong folder; the installer behaved correctly → the test always passes `/D` and checks where v0.2.1 landed; (4) the `.deb` listing has no `./` prefix → the CI check accepts both | NEEDS REVIEW | fixes verified locally only (gate, cargo deny, script parse); needs a new CI run. Passed in this run: test (windows-latest), MSRV, headless CLI, release scripts, packages (both macOS); installer-windows passed fresh install, /NS, upgrade, reinstall, uninstall and the custom-folder scenario before stopping | `gh pr checks 14` |
| SD5.13 | Second CI run (run 48789796314, commit c939b3f) and fixes | 6 jobs failed, from 2 causes. **(1)** fmt + clippy, test (ubuntu), MSRV, coverage and packages (Linux) all stopped at `error[E0616]: field 'face' of struct 'PreParsedSubtables' is private` in `ab_glyph` 0.2.32: the SD5.12 update of `owned_ttf_parser` to 0.25.3 needs `ab_glyph` 0.2.33 (compiled only on Linux: `iced` → `winit` → `sctk-adwaita` → `ab_glyph`; the Windows gate never builds it). Fix: `cargo update -p ab_glyph --precise 0.2.33`, the only `Cargo.lock` change. Isolated builds of `ab_glyph` + `owned_ttf_parser` on Windows (scratch crate, stable 1.99.1 and 1.92): 0.2.32 + 0.25.3 and 0.2.32 + 0.25.2 fail with E0616, 0.2.33 + 0.25.3 builds. **(2)** packages (macOS arm64): `hdiutil create -quiet` exited 1 with its message suppressed (cause unknown; the same script passed on x64 in this run and on arm64 in the previous one) → `package-dmg.sh` shows hdiutil's output and makes up to 3 attempts (10 s apart, partial image removed each time, a final failure still fails). Also: the branding step crashed at `ms-settings:` (no handler on Windows Server) and hid it with `continue-on-error`; its screenshots showed the default NSIS welcome artwork and a "JSON Formatter" desktop shortcut left over from the migration test (see SD5.14) | NEEDS REVIEW | fixes verified on Windows and in the isolated builds above; the Linux jobs and the macOS DMG need the next CI run | `scripts/test-release-verify.sh` (49, incl. 10 `package-dmg.sh` cases with fake tools); `cargo deny`; gate |
| SD5.14 | Installer artwork, branding evidence, desktop-shortcut checks | **Artwork:** `tools/icon-gen` renders `assets/icons/installer-sidebar.bmp` (164×314) and `installer-header.bmp` (150×57), 24-bit, Midnight Dark background, the approved logo unchanged, "SyntaxDesk" in Segoe UI Semibold; cargo-packager `sidebar-image`/`header-image`; template change 5 `MUI_HEADERIMAGE_RIGHT`; preview `assets/design/installer-artwork-preview.png`. **Evidence script:** every section separate with bounded waits; results *captured / unsupported / failed* in `README.txt` and the job summary; the step fails only when essential evidence is missing (installer, desktop shortcut, running app, Explorer; Start menu where present); no `continue-on-error`; adds the installer's next page (header artwork) and lists desktop shortcuts present before installing. **Shortcut:** cause not yet determined from the evidence: the v0.2.1 uninstaller deletes `JSON Formatter.lnk` by name and continues past locked files, so neither a normal upgrade nor the failed-uninstaller scenario should leave it, and the v0.2.x executable has no icon, so a generic icon does not prove a missing target. The migration test now checks the desktop after every scenario: the v0.2.1 fixture created its shortcut; after a successful upgrade the old shortcut is gone, the SyntaxDesk one points to the new app, and two user shortcuts (another program; the old app under another name) survive; installations left alone keep their shortcut; the failed-uninstaller scenario logs what the old uninstaller left; every scenario must end with neither shortcut present. SyntaxDesk itself deletes no shortcuts | NEEDS REVIEW | the next `installer-windows` run identifies the shortcut's origin (an installer defect only if the successful-upgrade check fails); taskbar pinning/grouping and Settings > Installed apps remain unverified (Server runner) | installer built locally with the artwork; `resources.rs` `installer_artwork_is_configured_and_has_the_modern_ui_format`; icon-gen tests (8); scripts parse in PowerShell 5.1 and 7 |
| SD5.15 | Third CI run (run 48811747116, commit 59dcce1) and fixes | 10 of 13 jobs passed, including every job SD5.13 fixed (the five `ab_glyph` jobs, macOS arm64 packages). 3 failed, each at a step that had not run before: **(1)** fmt + clippy, rustdoc: `/// … (https://lucide.dev/icons/<name>)` in `ui/icons.rs` is a bare URL plus an unclosed HTML tag under `RUSTDOCFLAGS=-D warnings`; the local gate does not run `cargo doc`, which reports the same two errors on Windows → `[Lucide icon library](https://lucide.dev/icons/)`. **(2)** installer (Windows), migration test, custom-folder scenario: the fixture check added in SD5.14 compared the shortcut target with `%TEMP%\…`, which is an 8.3 path on the runner (`RUNNER~1`), while Windows stores shortcut targets in long form; reproduced on Windows → `Expected-Target` expands the expected path (`Get-Item`) before the exact comparison, in all five legacy-shortcut checks. Not an installer defect. **(3)** packages (Linux): `tar -tzf … \| grep -q` under the job's `bash -eo pipefail`: grep exits at the first match, tar then fails with "stdout: write error" (exit 2); reproduced in Git Bash → the listing is written to a file, then searched | NEEDS REVIEW | fixes verified on Windows; the three jobs need the next CI run; the desktop-shortcut origin (SD5.14) is still open, because the migration test stopped before its later scenarios | `release_workflows.rs` `no_workflow_pipes_an_archive_listing_into_an_early_exiting_consumer` (fails on the old line); strict `cargo doc`; short-path shortcut check in PowerShell 5.1 and 7 |
| SD5.11 | Simplified update notification | the update dialog no longer renders release notes: *A new update is available* (installed and latest versions, Later / Update instructions / Open GitHub Releases), *You're up to date* (version, OK), titled failure states, *Checking…*; *Update instructions* per platform and installation from core `terminal_update` (install scripts only for their default locations and stable releases, package-manager commands, the `.deb` command, otherwise the existing download steps or the installation guide) with Copy command. Checking, comparison, eligibility, link checks, CLI output and `--json` unchanged; `UPDATE_GUIDE` is the one new address the app may open | COMPLETE (Windows-rendered) | the commands are documented mechanisms but were not executed in this review; macOS/Linux rendering not observed | core `terminal_update_names_only_documented_mechanisms`; GUI `view/tests.rs` `update_dialog` (7: versions and official link, release description never shown, up to date, instructions per method, failures and checking, About, both themes); `app/tests.rs` (instructions state, guide link); `effects.rs` link guard; `assets/design/screenshots/update-dialog/` |
| SD5.10 | Ignored tests | `generation` TypeScript compile (needs Deno): **passed** 2026-12-11; `jsonpath_cts` against the current official suite (`cts.json` downloaded 2026-12-11, SHA-256 `9041d15d…eede858`): **681 passed, 2 failed, 70 skipped**. Both failures are upstream cases added since 2026-12-02: whitespace inside a singular-query segment in a filter (`$[?@[ 0 ] == 1]`, `$[?@['a' ] == 1]`) must be rejected; jsonfmt accepts it. Existing parser gap (JSONPath code unchanged in this milestone), not a regression: the unchanged `main` (6261c24) gives the same 681/2/70 with the same file (upstream blob `ed4f057`, last changed in upstream commit `9c3681e`, 2026-12-09) | NEEDS REVIEW | fix in the JSONPath parser as a separate task (out of the UI milestone's scope) | `JSONFMT_CTS=… cargo test -p jsonfmt-core --test jsonpath_cts -- --ignored` | `cargo test -p jsonfmt-core --test generation -- --ignored` |

**Phase 5 measurements (2026-12-11, Windows 11 x64, release builds, this machine; the visible
window found by title, the first frame by `PrintWindow` showing more than a few colours):**

| Build | Visible window after start | First rendered frame | Idle working set / private | With a 2.3 MB file |
|---|---|---|---|---|
| Phase 5 | ~1.15–1.2 s warm (2.0 s cold) | ~60 ms after the window | 222 MB / 235 MB | 596 MB / 650 MB |
| published v0.2.1 (portable) | ~1.16–1.21 s (2.46 s cold) | ~1.21–1.27 s after start | 211 MB / 225 MB | 601 MB / 656 MB |

No start-up or large-file regression; idle memory ~11 MB higher (bundled fonts and icons). The
Phase 4 worker and highlighting timings stand. Not measured: frame times while typing or
scrolling. Sizes: `jsonfmt-gui.exe` 14,772,736 bytes (Phase 4: 14,773,760), `jsonfmt.exe`
3,220,480 (unchanged), local NSIS installer 6,696,594 (Phase 4: 6,695,690); measured before the
update-dialog change. Gate: 505 passed, 0 failed, 2 ignored (after the update dialog; 495 before).

**Release-notes draft additions (Phase 5, not final):** security updates of serde_json; on
Windows, an upgrade that cannot replace every file (for example while the app is running) now
keeps the earlier JSON Formatter installation and says so; the Linux portable download includes
the app icon for its desktop entry. The update dialog is simpler: it shows the installed and latest versions, links to
the GitHub release page and gives the update command or steps for your installation; the full
release notes stay on GitHub.

### v0.3.0 backlog

| ID | Task | Implementation | Status | Missing / concerns | Verification |
|---|---|---|---|---|---|
| 1117 | Authenticated automatic update installation | New task (2026-12-03, D20): download, verify **origin** (not only `SHA256SUMS`), stage, replace or hand over to the platform installer, roll back. Design constraints in ADR 0012 §5 | NOT STARTED | needs signed releases (Authenticode / notarization, or a minisign/Sigstore identity built into the program), per-platform replacement of a running executable, and must never touch dpkg/Homebrew/WinGet files | – |

Proposed improvements for v0.3.0, recorded at the v0.2.0 feature freeze (2026-12-04). They have
no task IDs yet, are not part of the v0.2.0 scope, and are counted in no total:

- **Virtualized text viewer/editor for large documents:** load only the visible lines, so large
  inputs and outputs can be shown and scrolled completely. Today the iced editor loads its text
  on the UI thread (about 1.3 s per MiB of formatted JSON; BENCHMARKS.md), so v0.2.0 shows
  1 MiB previews (decision at the freeze: keep 1 MiB, do not raise it).
- **Larger interactive previews** of large inputs and outputs, once the viewer above exists.
- **Editor performance for large editable documents:** loading a 2 MiB editable input pauses
  the window for about 3 s (measured); move or reduce that work.
- **JSONPath compliance gap (before v0.3.0):** reject whitespace inside a singular-query
  segment in a filter (`$[?@[ 0 ] == 1]`, `$[?@['a' ] == 1]`), two upstream CTS cases that
  fail on `main` and on this branch alike (SD5.10).
- **CI reliability and optimization milestone** (agreed 2026-12-11, not started; no change to
  rulesets or required checks without the maintainer): keep every PR check that is required
  today; run `installer (Windows)` and `packages` on PRs that touch packaging, icons, installer
  scripts, `Cargo.lock` or the workflow, and always on `main`, weekly and before releases;
  coverage on `main`, weekly and manual; a weekly full run on `main` (catches yanked crates and
  runner changes before a PR does); start expensive jobs only after fmt + clippy passes;
  prebuilt `cargo-packager`/`cargo-llvm-cov` instead of compiling them each run, and save the
  Rust cache only from `main`; an aggregate `ci-ok` job that tolerates deliberately skipped
  jobs (making it the single required check is a ruleset decision); a local full-check mode
  (`RUSTFLAGS=-D warnings` in a separate target folder, `cargo doc -D warnings`, `cargo +1.92
  check`, fresh `cargo deny`, CI's `PROPTEST_CASES`, the script suites); optionally a
  cross-target `cargo clippy --target x86_64-unknown-linux-gnu` (needs approval to add the
  target; may not work for the GUI's system-library crates); open a draft PR early in
  cross-platform work (docs/DEVELOPMENT.md §8). MSRV keeps `cargo build`.
- Also deferred, unchanged: automatic update installation (1117), code signing and
  notarization (1054, 1055), Homebrew and WinGet publication (1049–1053), and targets beyond
  decision D3 (ARM64 Linux and Windows).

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
| 1100 | Visibility, error handling, module conventions | narrowed visibility (use cases `pub(crate)`, CSV helpers private); `mod.rs` everywhere; one domain error type (ADR 0005); **Phase 4:** GUI `TaskError` (`Domain`, `Document`, `Crashed`) via `effects::settle` (ADR 0010) | COMPLETE | ADR 0010 awaits formal acceptance (D17) | clippy and rustdoc `-D warnings` clean; regression tests: a crashed worker is not an I/O error, and a real panicking worker thread is reported as a crash; engine error categories unchanged (parity tests) |
| 1101 | Unit test standards and gaps | coverage-driven tests: error messages, composition, fs stream errors, GUI state values, view smoke test | COMPLETE | – | +12 tests; coverage 84.9% → 93.3% lines |
| 1102 | Integration tests and regression fixtures | 7 new fixtures (escapes, CRLF, nested, escaped duplicate key, unterminated string, NBSP, truncated document), goldens, fixtures/README.md catalog; GUI parity over every fixture | COMPLETE | fixtures not moved (directory-driven tests) | existing goldens unchanged; CLI parity now ≈375 cases |
| 1103 | Property-based tests | 3 new properties (minify∘format, sort order independence, lossless flat-string CSV) | COMPLETE | – | pass at 256 and 2,048 cases; found and fixed a CSV defect (single-column empty row) |
| 1104 | Code coverage | cargo-llvm-cov documented (DEVELOPMENT.md, TESTING.md); CI `coverage` job (lcov artifact, no threshold) | COMPLETE | CI job not yet run | measured locally: 93.30% lines / 93.41% regions |
| 1105 | Architecture enforcement | `crates/jsonfmt-core/tests/architecture.rs` (cargo metadata crate rules, layer rules, CI coverage) | COMPLETE | layer rules use source scanning (ADR 0008) | 6 tests; negative tests; live probes (`iced` in CLI, infrastructure import in application) failed as expected |
| 1106 | CI quality coverage | ci.yml: rustdoc `-D warnings` step, `coverage` job; architecture/doc tests run inside `cargo test` | COMPLETE | – | rustdoc step (in `fmt + clippy`) and `coverage (informational)` green: all CI jobs green on `main` after the PR #6 merge (`66948e3`, 2026-12-04, reported by the maintainer: 9/9 checks); each command passes locally |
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
| D16 | **Approved 2026-12-02.** `jsonfmt diff` exits **6** when the documents differ (0 when equal); 1 already means invalid input. Report on stdout in both cases, stderr empty (tested) | CLI.md §3, SPEC.md §4.8 | `DIFFERENCES_FOUND` in cli `run.rs` |
| D17 | **Approved 2026-12-02.** ADR 0010 (GUI `TaskError`) and ADR 0011 (v0.2.0 feature design) reviewed against the code, wording corrected, both Accepted | docs/architecture/decisions/ | ADR status field |
| D18 | **Superseded by D20 (2026-12-03).** Was: deferred 2026-12-02. No update checking in v0.2.0; task 1063 moved to v0.3.0 with its ID. v0.2.0 stays offline: no HTTP/TLS dependency, settings file or update controls | SPEC.md §10, PRIVACY.md | workbook row 64 (release v0.3.0) |
| D20 | **Requested by the maintainer 2026-12-03** (supersedes D18): v0.2.0 includes a user-initiated update check (CLI and GUI) with manual installation. No background check, no setting, no telemetry. Automatic installation is deferred as task 1117 | ADR 0012 (Accepted 2026-12-03), SPEC.md §10, PRIVACY.md | task 1063 back in release v0.2.0 |
| D21 | **Decided: the repository is public** (confirmed anonymously 2026-12-05; v0.2.0 downloads, `jsonfmt update` and provenance attestations work). Was: still private on 2026-12-04, with the commit email exposure to decide first ("Security audit before public visibility") | README.md, ADR 0012 | – |
| D19 | **Approved 2026-12-02.** RFC 9535 JSONPath is the query language; jq syntax is not supported (tested: jq input exits 2) | SPEC.md §4.7, CLI.md, GUI.md | – |

## Contradictions and ambiguities in the plan

1. **Signing vs. release gate.** Task 1057 depends on 1054/1055, which need paid certificates,
   while the Revision Notes say package stores must not block the GitHub release.
   *Recommendation:* allow an unsigned v0.1.0 GitHub release with a documented waiver (README
   + TROUBLESHOOTING already explain the warnings), and require signing for store submissions.
   **Decided for v0.2.0:** Gate 4 waiver approved 2026-12-05 (RELEASE_CHECKLIST.md); v0.2.0
   was published unsigned. Signing before store submissions remains the recommendation (#2).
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

## Security audit before public visibility (2026-12-03)

Read-only, all 17 commits reachable from every local and remote branch (no tags exist), plus
the uncommitted changes. No dedicated scanner was installed (gitleaks, trufflehog), so every one
of the 342 file versions in history was checked with patterns for:
- cloud and API keys (AWS, Google), GitHub, Slack, npm and PyPI tokens, OpenAI/Anthropic-style keys;
- private-key and certificate blocks, JWTs, URLs with embedded credentials, Azure storage keys;
- password/secret/token assignments.

A positive control confirmed that the patterns match.

| Area | Result |
|---|---|
| Secrets, keys, certificates, credential or `.env` files | **none found** (0 hits; no such files tracked; `.gitignore` excludes them) |
| Workflow secrets | no `secrets.*` is used (signing secrets exist only as a commented template); no step prints tokens; no committed CI logs |
| Large or unintended files | none over 500 KB in history; binaries are the icons and the plan workbook (no author metadata, comments or external links) |
| Personal information | 13 commits have a personal mailbox as author, and 2 early commits (`2df6134`, `d9ff60c`; corrected 2026-12-04: they are ancestors of `main`, not only of `first-branch`) have an address at a company domain. Making the repository public publishes these addresses. Removing them would need a history rewrite (not done). `jsonfmt-airtable.csv` (from `2df6134`) is an early export of the task plan, not personal data |
| Internal infrastructure | none (the only path-like strings are the synthetic test value `C:\Users\data` in the escaping fixtures) |
| Licensing | MIT `LICENSE` (Copyright 2026 Zuhaib Sohail), the same notice in the packager metadata; `cargo deny` licenses ok; `cargo about` accepts every dependency (incl. the TLS stack); notices ship in every package; icons are generated by the project (D5) |

Owner confirmation needed before going public: the right to publish under MIT, given the
company-domain commit address, and acceptance that the commit email addresses become public.

### Re-audit before the release candidate (2026-12-04)

Same method over **24 commits and 408 file versions** on every local and remote branch (still no
tags), plus the working tree; the URL-credential pattern was corrected (POSIX classes) and the
positive control matched all 5 samples.

| Area | Result |
|---|---|
| Secrets, keys, certificates, credential files | **none** (0 hits in history and working tree) |
| Absolute paths, user names | only synthetic test values (`C:Usersa…`, `C:Usersme…`, `/home/linuxbrew/…`, `C:Usersdata`) |
| URLs | only public hosts (GitHub, json-schema.org, docs.rs, rustup.rs, iced.rs, aka.ms, …) and test placeholders (`example.com`, `evil.example`, `127.0.0.1`); every GitHub owner referenced is public |
| Workbook | no `docProps` (no author, company or editing metadata), no comments, external links, custom XML or hidden sheets; three visible sheets |
| Icons | PNG files contain only image chunks (no text or EXIF metadata) |
| Generated artifacts | none ever committed (`target/`, `dist/`, packages, logs, `lcov.info`, notices are ignored) |
| IDE files | `.idea/` (4 files): project-relative JetBrains settings, no personal data or absolute paths; optional cleanup, see the readiness report |
| Commit identities | author field: 20 commits with the owner's personal mailbox (including PR merges made on github.com), 2 with a company-domain address (`2df6134`, `d9ff60c`, reachable from `main`), 2 Dependabot; no co-author trailers |
| Workflows | `secrets.*` unused; least-privilege `permissions`; `pull_request` (never `pull_request_target`); all actions pinned to commit SHAs and running on Node 24, composite or Docker |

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
| *Phase 4:* `cargo deny` failed on `pin-project-lite` 0.2.17 (a GUI transitive dependency), which was yanked upstream after Phase 3 | `cargo update -p pin-project-lite` → 0.2.19 (only change in `Cargo.lock` besides the new dev-dependency) |
| *Phase 4:* a crashed GUI worker was reported as an I/O error (task 1100) | `TaskError::Crashed` (ADR 0010) |
| *Closeout:* the CI `cargo-deny` job failed ("advisories FAILED") on the committed lockfile (`f7ced0c`, also `main`): `pin-project-lite` 0.2.17 is **yanked** (`yanked = "deny"`); no RUSTSEC/GHSA advisory is involved | already fixed in the working tree (0.2.19); reproduced locally by running `cargo deny` 0.22 on the committed trees; the `license-not-encountered` lines are warnings only |
| *Closeout:* `jsonfmt query '$.a | .b'` reported "whitespace is not allowed at the end of a query" | the error now names the first non-blank character (`unexpected character '|'`); unit and CLI tests |
| *Release prep:* `release.yml` and `packaging.yml` ran `scripts/*.sh` directly, but the scripts are stored without the executable bit (100644), so Linux/macOS runners would fail with "Permission denied" | workflows call `bash scripts/…` |
| *Release prep:* `cargo packager --out-dir target/…` writes under `crates/jsonfmt-gui/target/…` (relative to the package); the old copy loop (`nullglob`) would have produced no installer without an error | absolute `--out-dir`; exactly one package per format is required (reproduced locally) |
| *Release prep:* a `v*` tag push created the draft, and publishing a draft creates its tag, which would have re-run the release | manual `workflow_dispatch` only; no tag trigger |
| *Release prep:* x86_64 macOS was cross-compiled on Apple Silicon and its app "smoke-tested" there, which needs Rosetta and does not test the build natively | native `macos-15-intel` runner; tests run on it |
| *Update support:* `jsonfmt-gui query`/`diff` (v0.2.0 commands) were not in the GUI's list of CLI subcommands: alone they opened a window trying to load a file named "query"/"diff"; with arguments they got a generic usage error | all 7 subcommands refused with the same message (the list is checked against the CLI's `CommandArgs` by a test); `jsonfmt-gui update` also points to the Help menu |
| *Update support:* the release-preparation docs said the release has 13 files | it has 12 (10 packages/archives + `SHA256SUMS` + `manifest.json`), now also checked by `tests/update_assets.rs` |
| *Final audit:* `packaging.yml` put `${{ inputs.version }}` directly into shell scripts (script injection by whoever dispatches it) | the input reaches shell code only via a validated `VERSION` variable |
| *Final audit:* `actions/checkout` left the job token in `.git/config` while third-party build scripts and tests ran (release `build` job), and in the publish job (write token) | `persist-credentials: false` in every release/publish checkout; tag lookups use `gh api` with the token only in that step |
| *Final audit:* the publish workflow checked the tag only after publishing; a tag pushed between draft and publication would have been used as-is | refuses to publish if the tag exists at another commit; after publishing, the tag must equal the draft's commit |
| *Final audit:* TROUBLESHOOTING.md quoted `secure connection failed` for certificate errors; the real message is `invalid peer certificate: …` (observed against badssl.com) | wording corrected |
| *CI on PR #6 (2026-12-04):* `GithubReleaseSource::with_endpoint` was unused in release builds (`-D warnings` failed the headless and release-scripts jobs); development builds in custom Cargo target directories (cargo-llvm-cov, the newer `build/<pkg>/<hash>/out` layout) were classified as CLI archives | compiled only for tests/debug builds; development detection by Cargo's markers in fixed, bounded shapes; regression tests (`e14f2b1`, `a348a6f`, merged in PR #6) |
| *RC readiness (maintainer report):* compact JSON pasted into the GUI disappeared past the right edge: it has no spaces for word wrapping and the editor has no horizontal scrollbar | input and output editors wrap at words or, when needed, inside long tokens (`EDITOR_WRAPPING`); `editors_wrap_long_lines_without_spaces`; verified on screen before/after (Windows) |
| *RC readiness (maintainer report):* a large input looked cut off midway: the read-only preview of inputs over 2 MiB showed only 64 KiB and did not say so | 1 MiB preview (same as the output preview; 2 MiB measured at ~3 s UI-thread load, rejected) and a notice naming the shown size; `large_input_preview_shows_the_first_mebibyte`; Copy/Save of outputs larger than the preview carry the full text (test) |
| *First rc.1 attempt (2026-12-05):* `release.yml` failed with "tag v0.2.0-rc.1 already exists at {"message":"Not Found",…}": on an HTTP error `gh api` prints the JSON error body to stdout and skips `--jq`, and `2>/dev/null \|\| true` hid the failure, so the error text was taken for a tag SHA. The same pattern was in both tag checks of `publish-release.yml` (where the post-publication check would have accepted any error body as "tag created"), and the draft job treated any `gh release view` failure as "no release" | one tested helper, `scripts/release-tag.sh`, reads the HTTP status: only a 404 with the repository confirmed readable means "no tag"; every other failure stops the workflow; annotated tags resolved to their commit; draft target must be a full SHA and is re-checked before creating the draft and after publishing; `scripts/test-release-tag.sh` (46 cases) runs in CI |
| *Second rc.1 attempt (`f6b9950`), Windows:* the installer smoke test failed although the CLI smoke test passed: `Invoke-InNewShell` let the child's stdout into its return value, so it returned `@(<output>, 0)` and `$code -ne 0` (a filter on an array) was true; the reinstall check had the same defect | confirmed by a local reproduction; the helper (`scripts/installer-smoke-lib.ps1`) sends the child's output to the log and returns exactly one `[int]`; 11 tests in Windows PowerShell 5.1 and 7, run by CI `test (windows-latest)`; **confirmed natively**: the installer test passed on `windows-latest` in both release runs (2026-12-05) |
| *PR #10 CI:* `test (macos-latest)` failed with `timeout: command not found` in the new `scripts/test-release-verify.sh` | test defect: the test forced the Linux-only `timeout` launch mode on every OS (macOS has no coreutils `timeout`; `launch_gui` uses the background mode there). The mode is now a visible SKIP where `timeout` is missing (`9caaddf`); CI green before the merge |
| *Second rc.1 attempt, macOS (both):* `hdiutil: attach canceled`. cargo-packager embeds `LICENSE` as a licence agreement in the `.dmg` (`--eula`), and `hdiutil attach` cannot get an answer on a runner | confirmed from the cargo-packager 0.11.8 source; the verifier attaches while declining and, for an image with an agreement, mounts a plain `UDTO` copy (Homebrew's method), plus an explicit `hdiutil verify` and reliable detach; logic tested with a fake `hdiutil`; **confirmed natively** on 2026-12-05: the asset verification (mount, app, GUI start) passed on `macos-15` and `macos-15-intel` in release runs 47497483440 and 47503665768 |
| *Second rc.1 attempt, Linux:* `/usr/bin/jsonfmt(-gui) missing or not 755` although both were present | false failure, confirmed from the source: cargo-packager stores `.deb` members as `usr/bin/…` (no `./`), modes 0755 (`tar` `HeaderMode::Deterministic`); the check now compares normalized names and checks the extracted files; tests with GNU and BSD listings; **confirmed natively**: the `.deb` checks passed on `ubuntu-22.04` and in `assemble` in both release runs (2026-12-05) |
| *Second rc.1 attempt, Linux:* the GUI exited with 101 (a Rust panic) under Xvfb; its output was discarded | **likely cause** (from winit 0.30.13 and xkbcommon-dl 0.4.2 source, not yet confirmed on a runner): winit's X11 backend panics when `libxkbcommon-x11.so.0` cannot be loaded, and the runner installs only `libxkbcommon-dev`. The release jobs now install `libxkbcommon-x11-0` and `libx11-xcb1`, and a failed GUI start prints the exit code, the GUI's output with `RUST_BACKTRACE=1`, the display settings and the libraries present. End-user systems are unaffected (Ubuntu desktops include both). **Fix confirmed on the runner** (2026-12-05): the GUI start under Xvfb passed in the build and `.deb` installer steps of both release runs. The cause itself stays "likely" (the panic output of the failed run was not captured) |
| *RC readiness:* in narrow windows the toolbar and tools rows hid controls past the right edge (the JSONPath box shrank to nothing) and long status messages (paths) were cut off | toolbar and tools rows wrap, the JSONPath box has a fixed width, status text wraps; verified on screen at ~500 px logical width |

## Release-by-release summary

- **v0.0.1 Foundation:** done; CI runs green on GitHub (1006, 1069) and the `main`/tag rulesets
  are active (1004, 1006). Open: confirming names (1008, D1; v0.2.0 shipped with them).
- **v0.0.2 Core Engine + CLI:** done; the black-box and property suites run green on Ubuntu,
  Windows and macOS in CI (1072, 1083).
- **v0.0.3 Desktop GUI:** functionally complete and unit-tested. Manual click-through on all
  OSes is pending (1035–1037); accessibility is limited by iced (1075); large-file GUI
  responsiveness is designed but not instrumented (1040, 1076).
- **v0.1.0-rc Packaging:** release pipeline verified end to end: the release runs built, tested
  and verified both binaries and all packages for the four targets on native runners, with the
  Windows and `.deb` installer tests (1045, 1046, 1085, 1086, 1090 complete). Manual install
  checks on real machines and the first true upgrade remain (1044, 1047, 1048, 1087).
- **v0.1.0 Distribution:** **v0.2.0 published 2026-12-05** (1057), unsigned under the approved
  waiver. Store manifests prepared and validated (WinGet); tap creation, store submissions and
  signing still need your approval or credentials.
- **v0.2.0 features:** generation, query and diff complete (CLI and GUI); tree view,
  highlighting (1061, 1062) and the user-initiated update check (1063, D20, ADR 0012)
  implemented, tested and released, with manual GUI checks pending; the update check was
  observed against the real release on Windows. Automatic update installation is task 1117
  (v0.3.0). Release record: RELEASE_CHECKLIST.md ("v0.2.0 release record").

## Handoff: next steps in order

Steps 1–7 of the pre-release handoff (readiness commit, public repository, repository
settings, Gate 4 waiver, candidate run, final build, publication) are done; the publication is
recorded in RELEASE_CHECKLIST.md ("v0.2.0 release record"). Remaining, in order:

1. **v0.2.1 (tasks 1118–1120):** review and commit the v0.2.1 changes and let CI pass on all
   platforms (this includes the public key, created 2026-12-06 and stored as the `release`
   environment secret); apply the v0.2.1 repository settings (RELEASE_CHECKLIST.md Gate 0);
   the v0.2.1 Gate 4 waiver is approved (2026-12-06, release owner); then `0.2.1-rc.1`
   (RELEASE_CHECKLIST.md, "v0.2.1-rc.1") with
   TESTING.md I1–I7 on real machines, before the final 0.2.1 run and publication (separate
   approvals).
2. **Gate 3 with the published v0.2.0 packages** (not done before publication): TESTING.md
   steps I1–I6, C1–C3 and 1–16 on Windows, macOS and Linux, recorded in a copy of
   RC_TEST_RECORD.md; completes 1035–1037, 1061, 1062 and the manual parts of 1044, 1047, 1048
   and 1063. A defect found there goes through the hotfix protocol (0.2.1).
3. Benchmarks per OS (BENCHMARKS.md); confirm Dependabot alerts and D1–D12.
4. `Packaging manifests` for 0.2.0 (separate approval) → Homebrew tap (1049, 1050, 1056) →
   WinGet after the signing decision (1051–1053).
5. Before 2027-04: move the Linux release build off `ubuntu-22.04` (runner retired 2027-04-17)
   without raising the glibc 2.35 floor, or decide a new floor (changes D3).
6. v0.3.0: signing (1054, 1055) and removing the waiver; task 1117 (automatic installation)
   needs signed releases first (ADR 0012); Windows version resources for the executables
   (recommendation in RELEASE_CHECKLIST.md); the v0.3.0 proposals above.
7. Small non-blocking items: RELEASE_CHECKLIST.md, "Post-release tasks" 9 (7 and 8 are fixed in
   the uncommitted 0.2.1 work).

## Suggested commits

v0.1.0 was committed as `a39d2e0` (merged in PR #2), Phase 1 as `b74bedd`/`552d68c`, and
Phase 2 as `401038b`, and Phase 3 as `9efd622`/`f7ced0c`. Phase 4 plus the closeout were
committed as `364fc51`/`8a498c8` and merged in PR #4. The release preparation is suggested as
two commits: release tooling (workflows, scripts, packager formats), then documentation. The
exact commands are in the release-preparation report. That work was merged in PR #6. The
release-candidate readiness pass (2026-12-04) is suggested as one commit; its message is in
the readiness report. Phase 3's suggestion is kept
below for history. Phase 3 was suggested as two commits, because the core module moves,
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
