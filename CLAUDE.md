# CLAUDE.md: rules for working on JSON Formatter

JSON Formatter formats, minifies, validates and converts JSON (to XML, CSV, YAML). It is a Rust
Cargo workspace with one engine and two independent front ends:

| Crate | Builds | Role |
|---|---|---|
| `crates/jsonfmt-core` | library | **all** JSON behavior: `domain/`, `application/`, `infrastructure/`, `composition.rs` |
| `crates/jsonfmt-cli` | binary `jsonfmt` | headless CLI (clap); must never link a GUI/windowing crate |
| `crates/jsonfmt-gui` | binary `jsonfmt-gui` | iced 0.14 desktop app |

Before changing behavior, read the contract it falls under: [docs/SPEC.md](docs/SPEC.md)
(formats, numbers, limits, errors), [docs/CLI.md](docs/CLI.md) (commands, exit codes) or
[docs/GUI.md](docs/GUI.md). Architecture: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) and
[ADRs](docs/architecture/decisions/).

## Architecture rules

- `domain` imports only `domain`: no I/O (`std::fs/net/process/env`, tempfile), no iced or clap.
- `application` imports `domain` and itself only, never `infrastructure` or `composition`.
  Concrete adapters are wired in **only** in `composition.rs` (`AppContext::new`).
- `infrastructure` implements application ports and holds serde_json and filesystem code.
- The CLI and GUI translate input into a core `Command`, call `AppContext::dispatch`, and
  present the result. No formatting, parsing or conversion logic in `jsonfmt-cli` or
  `jsonfmt-gui`, and no direct dependency on serde_json or format crates there.
- The GUI's `App::update` stays pure and returns an `Effect`; I/O and work happen in
  `effects.rs` / `worker::off_thread`, never on the UI thread.
- Network access only for the user-initiated update check (ADR 0012, SPEC.md §10): the one
  approved HTTP client (`ureq` + rustls) is a dependency of `jsonfmt-core` only and is used
  only in `infrastructure/update.rs`. The front ends call `jsonfmt_core::update_checker` only
  from `jsonfmt-cli/src/update.rs` and the GUI's update effect. No background checks, no
  telemetry, and never send document data. Never download, replace or run update files
  automatically (Task 1117 needs an approved design). All enforced by `tests/architecture.rs`.
- GUI background results use `TaskError` (`app/state.rs`): engine errors stay `DomainError`,
  a crashed worker is `TaskError::Crashed` (ADR 0010). Never disguise a bug as a domain error.
- Add a trait only when something is actually substituted (as the ports are, by fakes). Don't
  add DI frameworks, new layers or new crates without an ADR.
- These rules are enforced by `crates/jsonfmt-core/tests/architecture.rs`. If it fails, fix the
  code, not the test.

## Coding standards

- Idiomatic Rust, edition 2024, MSRV 1.92. Directory modules use `mod.rs`.
- Keep visibility minimal: `pub(crate)` unless another crate needs it. Root re-exports in
  `jsonfmt-core/src/lib.rs` are the public API.
- Errors: return `DomainError` from the core and never panic on user input. User-visible
  message wording and exit codes are contracts (tests pin them).
- Rustdoc on public items explains contracts and failure behavior, not the obvious.
- No new dependency without a clear need; `cargo deny` must stay clean.
- Cross-platform: Windows, Linux, macOS. Respect `.gitattributes`. Never modify files under
  `fixtures/` with tools that change bytes or line endings.

## Commands (verified)

| Purpose | Command |
|---|---|
| Run GUI | `cargo run-gui` · with a file: `cargo run-gui -- path/to/file.json` |
| Run CLI | `cargo run-cli --help` · e.g. `cargo run-cli format --sort-keys file.json` |
| Format | `cargo fmt --all` |
| Check formatting | `cargo fmt-check` |
| Lint | `cargo lint` (clippy, all targets, `-D warnings`) |
| Test | `cargo test-all` · one crate: `cargo test -p jsonfmt-core` · one file: `--test engine` |
| Build | `cargo build-all` · release: `cargo build --workspace --release --locked` |
| **Full local gate** | `pwsh scripts/check.ps1` (Windows) or `bash scripts/check.sh` |
| Coverage | `cargo llvm-cov --workspace --locked --summary-only` |
| Build storage (local) | report: `pwsh scripts/clean-target.ps1` (Linux/macOS: `bash scripts/clean-target.sh`) · after a published release: `-PostRelease vX.Y.Z` · full gate then remove its folders: `pwsh scripts/check.ps1 -Full -CleanAfter` |
| Opt-in checks | TypeScript compile: `cargo test -p jsonfmt-core --test generation -- --ignored` (needs Deno) · JSONPath compliance suite: `JSONFMT_CTS=cts.json cargo test -p jsonfmt-core --test jsonpath_cts -- --ignored` |

The aliases live in `.cargo/config.toml`. Always build with `--locked`.

## Testing requirements

For any behavior change:

- Add unit tests next to the code (`#[cfg(test)] mod tests`).
- Add integration tests for public behavior: `jsonfmt-core/tests/` (engine), and
  `jsonfmt-cli/tests/cli.rs` for anything observable from the `jsonfmt` binary.
- GUI changes: add state-transition tests in `jsonfmt-gui/src/app/tests.rs`.
- Bug fixes need a regression test (or a fixture in `fixtures/`; see `fixtures/README.md`).
- Never delete or weaken existing tests or fixtures to make a change pass. Golden files change
  only for intended output changes (`UPDATE_GOLDEN=1`), and the diff must be reviewed.
- Run the full local gate before reporting work as done. Never report unexecuted tests as
  passing, and distinguish Windows-verified from Linux/macOS-assumed results.

## Documentation requirements

- Public behavior changes: update SPEC.md, CLI.md or GUI.md, and README if user-facing.
- Architecture changes: update ARCHITECTURE.md and add or modify an ADR.
- Task-related work: update [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md) with
  evidence. Statuses are COMPLETE / PARTIAL / NEEDS REVIEW / BLOCKED / NOT STARTED; never mark
  something COMPLETE without verified acceptance criteria.
- `cargo test -p jsonfmt-core --test docs` checks relative links and anchors.

## Git safety

- Run `git status` first; preserve all existing changes, including unexpected ones.
- Never reset, stash, clean, force-checkout, rebase or delete branches without explicit approval.
- Do not commit, push, tag or publish releases without explicit authorization. Suggest commit
  messages (Conventional Commits) instead.
- Do not modify secrets, signing configuration, release publishing, remote settings or
  external services.

## Build storage

- Never delete `target/` or its folders by hand or with a plain `cargo clean` without checking
  what is in them. Use `scripts/clean-target.ps1` / `.sh` (report, `-DryRun`, categories), and
  follow the lifecycle in docs/DEVELOPMENT.md "Build storage and cleanup".
- Don't clean after ordinary builds or tests; never clean after a failed, cancelled or
  interrupted run (keep its diagnostics), and never while a build, test, coverage, packaging or
  release step is running. After a published release, `-PostRelease vX.Y.Z` is part of
  RELEASE_CHECKLIST.md (per-release step 10).

## Definition of done

The implementation and its tests pass the full local gate, documentation matches the code, and
any unverified platform or external step is stated explicitly as unverified.
