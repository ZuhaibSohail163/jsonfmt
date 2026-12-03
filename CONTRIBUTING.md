# Contributing to JSON Formatter

Thanks for helping. This page covers the rules of the road. The hands-on details (toolchain,
commands, tests) are in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).

## Development environment

- Rust 1.92+ via rustup, with `rustfmt` and `clippy`. Linux GUI builds need a few system
  packages ([DEVELOPMENT.md §1](docs/DEVELOPMENT.md#1-toolchain-setup)).
- Use the repository's commands: `cargo run-gui`, `cargo run-cli …`, `cargo fmt --all`,
  `cargo lint`, `cargo test-all`, and the full gate `scripts/check.sh` / `pwsh scripts/check.ps1`.
- Respect the layering in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). JSON behavior belongs in
  `jsonfmt-core`. The CLI and GUI only translate user input into core commands, and
  `jsonfmt-cli` must never depend on GUI crates.

## Branches

| Prefix | Use |
|---|---|
| `feature/<topic>` | new functionality (e.g. `feature/v0.2.0`, `feature/json-schema`) |
| `fix/<topic>` | bug fixes |
| `chore/<topic>` | tooling, CI, dependencies, repository maintenance |
| `docs/<topic>` | documentation only |
| `hotfix/vX.Y.Z` | urgent fix for a released version ([RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md)) |

Branch from `main` (or from the active release branch) and open a pull request back into it.
`main` is protected: changes land through reviewed PRs with green CI.

## Commit messages

Use [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<optional scope>): <imperative summary, ≤ 72 chars>

<body: what and why, wrapped at ~72 columns; reference task IDs, e.g. "Task 1114">
```

Types used in this repository: `feat`, `fix`, `test`, `docs`, `chore`, `ci`, `refactor`,
`perf`, `build`. Scopes are optional, e.g. `core`, `cli`, `gui`, `ci`, `repo`. Examples:

```
fix(gui): make toolbar Paste replace the input instead of splicing at the cursor
chore(repo): standardize line endings and development commands
```

Keep commits focused: one logical change per commit, with formatting-only changes kept apart
from behavior changes.

## Tests

- Every behavior change comes with tests. Every bug fix comes with a regression test that
  fails without the fix.
- Core behavior: unit tests next to the code, plus integration tests in
  `crates/jsonfmt-core/tests/`.
- CLI behavior: black-box tests that run the compiled binary (`crates/jsonfmt-cli/tests/cli.rs`).
  Exit codes and stdout/stderr separation are part of the public contract.
- GUI behavior: state-transition tests on `App::update` (`crates/jsonfmt-gui/src/app/tests.rs`).
- If output changes intentionally, regenerate the goldens (`UPDATE_GOLDEN=1 …`, see
  DEVELOPMENT.md §7) and explain the diff in the PR.
- Commit `crates/jsonfmt-core/tests/properties.proptest-regressions`: it is the crash regression corpus (proptest replays it on every run).
- `cargo test` also runs `crates/jsonfmt-core/tests/architecture.rs` (crate and layer boundaries)
  and `tests/docs.rs` (Markdown links). If one fails, fix the change, not the check; changing a
  rule needs an ADR (see [docs/architecture/decisions/](docs/architecture/decisions/)).

## Formatting and linting

- `cargo fmt --all` before committing (`rustfmt.toml` is the shared configuration).
- `cargo lint` must pass with no warnings. Do not silence valid lints with `#[allow]`; if an
  exception is genuinely needed, keep it narrow and justify it in a comment.

## Pull requests

A PR is ready for review when:

1. `scripts/check.sh` (or `pwsh scripts/check.ps1`) passes locally, and CI is green.
2. The description says **what** changed, **why**, and **how it was verified**, including
   which platforms were tested manually (e.g. "GUI checked on Windows 11 only").
3. User-visible changes are documented (README, docs/CLI.md, docs/GUI.md, docs/SPEC.md) and
   reflected in [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md) when they
   relate to a planned task.
4. No unrelated changes: refactors, renames and reformatting go in their own PRs.
5. Public contracts are unchanged, or the change is called out explicitly. This covers CLI
   commands and flags, exit codes and conversion rules.

## Line endings

`.gitattributes` defines the policy: LF for almost everything, CRLF working copies for `.ps1`,
`.bat` and `.cmd`, and byte-exact handling for CSV files and `fixtures/`. You don't need to
change `core.autocrlf`. If Git warns `CRLF will be replaced by LF`, the file was saved with CRLF
and Git will normalize it; re-save with LF to silence the warning. Never normalize files under
`fixtures/`. Details: [DEVELOPMENT.md §9](docs/DEVELOPMENT.md#9-line-endings-git).

## What must not be committed

- Build output (`target/`, `dist/`), installers (`*.msi`, `*.dmg`, `*-setup.exe`, …) and
  generated notices (`THIRD-PARTY-NOTICES.html`). These are produced by CI.
- Scratch inputs and benchmark output. Use the git-ignored `scratch/` directory, not the
  repository root.
- Secrets of any kind: `.env` files, signing certificates (`*.pfx`, `*.p12`, `*.pem`, `*.key`),
  tokens and passwords. Signing material lives only in GitHub Actions secrets.
- Personal IDE or tool settings (`.vscode/`, `.idea/workspace.xml`,
  `.claude/settings.local.json`).

Run `git status` and review `git diff --cached` before every commit. `.gitignore` covers the
common cases but is not a substitute for looking.
