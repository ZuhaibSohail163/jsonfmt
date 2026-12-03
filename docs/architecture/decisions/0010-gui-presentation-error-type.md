# 0010. Dedicated GUI error type for worker failures

- **Status:** Accepted (implemented and verified 2026-12-02, Phase 4 task 1100; approved by the
  maintainer 2026-12-02, decision D17)
- **Date:** 2026-11-21 (proposed), 2026-12-02 (implemented)
- **Related:** ADR 0005; [REFACTORING_PLAN.md §6](../REFACTORING_PLAN.md); task 1100

## Context

When a GUI worker thread panicked (which requires a bug), `jsonfmt-gui/src/effects.rs` reported
it as `DomainError::Io { message: "internal error: …" }`. That put a presentation concern into a
domain error variant whose category, "I/O", was misleading.

## Decision

The GUI uses its own error type for task results, `TaskError` in
`crates/jsonfmt-gui/src/app/state.rs`:

- `Domain(DomainError)`: engine and file errors, passed through unchanged (same category, same
  wording);
- `Document { name, error }`: an engine error that belongs to one of several documents (the two
  sides of a comparison);
- `Crashed(&'static str)`: the worker thread for the named task stopped without a result.

Every message that carries a background result uses it: `JobFinished`, `TreeBuilt`,
`CompareFinished`, `FileLoaded`, `CompareFileLoaded` and `Saved`. One function,
`effects::settle`, turns a worker outcome (or its absence) into that result. `DomainError` is
unchanged.

## Consequences

- The domain error has no presentation cases. A crash reads "internal error: the background save
  task stopped unexpectedly. This is a bug; your input was not changed. Please try again."
- Verified by `effects::tests::crashed_workers_are_not_reported_as_io_errors` and
  `a_panicking_worker_thread_becomes_a_crash_report` (a real panicking worker thread), plus all
  existing GUI tests. Engine errors keep their categories, which the CLI/GUI parity tests check.
- The test churn was about a dozen sites rather than the 30 estimated: tests construct engine
  errors and convert them with `From<DomainError>`.
