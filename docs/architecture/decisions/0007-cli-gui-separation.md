# 0007. Separate CLI and GUI binaries; GUI effects as data

- **Status:** Accepted (v0.1.0, PR #2; recorded retroactively). Phase 3 split modules without
  behavior changes: GUI `main.rs` into `launch`/`effects`, GUI `app.rs` into
  `app/{mod,state,message}`, and CLI `run.rs` into `run`/`io`/`failure`.
- **Date:** 2026-11-21
- **Related:** tasks 1031, 1039, 1041, 1064, 1065, 1073

## Context

The revised plan makes the headless CLI (`jsonfmt`) and the desktop app (`jsonfmt-gui`)
distinct products. The CLI must work without a display, and the GUI must "never silently run as
a CLI" (task 1041). GUI transitions must be testable, including async stale-result protection.

## Decision

- Two binaries in two crates, which share nothing except `jsonfmt-core`. `jsonfmt-gui`
  rejects CLI subcommands with a pointer to `jsonfmt`.
- The GUI follows the Elm architecture, with `App::update(Message) -> Effect`. `Effect` is a
  plain enum executed by `effects::run_effect`, so tests can assert exactly which side effect
  each message causes, without a window.

## Consequences

- The CLI dependency graph has no windowing crates (checked by `tests/architecture.rs` and the
  `ldd` check in CI).
- GUI logic coverage comes from state-machine tests plus a widget-construction smoke test.
  `effects.rs` and `main.rs` (iced runtime wiring) are covered only by the manual GUI smoke
  test.
