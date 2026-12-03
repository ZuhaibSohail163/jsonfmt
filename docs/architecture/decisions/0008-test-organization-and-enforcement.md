# 0008. Test organization and architecture enforcement

- **Status:** Accepted (implemented in Phase 3; approved by the maintainer 2026-11-21, decision D14)
- **Date:** 2026-11-21
- **Related:** tasks 1101–1106; [TESTING.md](../../TESTING.md); [fixtures/README.md](../../../fixtures/README.md)

## Context

Phase 3 asked for idiomatic test organization, regression protection, coverage measurement and
automated architecture checks, without reorganizing tests just for appearance.

## Decision

- **Unit tests** stay in `#[cfg(test)]` modules next to their code. **Integration tests** live
  in `jsonfmt-core/tests/` (engine API, edge cases, properties, architecture, docs links) and
  `jsonfmt-cli/tests/` (black-box tests of the compiled binary, CLI↔core parity).
- The GUI is a binary crate with no `tests/` directory. Its state-transition tests live in
  `src/app/tests.rs`; the view, worker (GUI↔core parity over every valid fixture), launch,
  state and shortcut modules have their own `#[cfg(test)]` modules.
- **Fixtures** stay in `fixtures/{valid,invalid,expected,regression}`, because several tests
  iterate those directories. They are catalogued by category in `fixtures/README.md`; new
  cases are added as files in the existing directories, with golden outputs for valid inputs.
- **Property tests** assert only invariants the spec guarantees. Their crash corpus is
  `crates/jsonfmt-core/tests/properties.proptest-regressions`, which is committed.
- **Coverage**: `cargo llvm-cov`, informational in CI, with no threshold until a baseline is
  agreed (93.3% of lines on Windows, 2026-11-21).
- **Architecture checks**: `crates/jsonfmt-core/tests/architecture.rs` uses `cargo metadata`
  for crate rules and a source scan for core layer rules. It runs as part of
  `cargo test --workspace`, so CI and the local gate enforce it with no extra tooling.

## Consequences

- No new tools beyond the dev-time `cargo-llvm-cov`. The checks fail with readable messages
  and were proven to fail on injected violations.
- Workspace-level checks living in the core's `tests/` is a pragmatic placement (it avoids an
  extra crate). Move them if an `xtask` crate is ever introduced.
