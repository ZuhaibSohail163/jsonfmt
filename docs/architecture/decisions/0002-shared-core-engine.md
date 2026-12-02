# 0002. One shared core engine for GUI and CLI

- **Status:** Accepted (v0.1.0, PR #2; recorded retroactively)
- **Date:** 2026-11-21
- **Related:** tasks 1019, 1089; [SPEC.md §9](../../SPEC.md)

## Context

The release plan requires that "GUI and CLI share the same conversion engine" and produce
matching outputs and error categories (task 1019 acceptance criteria).

## Decision

All JSON behavior lives in `jsonfmt-core`, reached through one entry point,
`AppContext::dispatch(Command)`. The CLI (`run.rs`) and the GUI (`worker.rs`) only translate
their inputs into a core `Command` and present the result. The front ends also share
`infrastructure::fs` for reading and writing files, and `with_trailing_newline` for file output.

## Consequences

- Behavior changes happen in one place and reach both interfaces at once.
- Parity is tested directly. `jsonfmt-cli/tests/parity.rs` compares the CLI binary with the
  core for every fixture and option set, and `jsonfmt-gui/src/worker.rs` tests the GUI worker
  against the same golden files for every valid fixture.
- Intentional presentation differences (trailing newline on screen, output previews) are listed
  in SPEC.md §9.
