# 0010. Dedicated GUI error type for worker failures

- **Status:** Proposed (not implemented; needs a decision)
- **Date:** 2026-11-21
- **Related:** ADR 0005; [REFACTORING_PLAN.md §6](../REFACTORING_PLAN.md)

## Context

When a GUI worker thread panics (which requires a bug), `jsonfmt-gui/src/effects.rs` reports
it as `DomainError::Io { message: "internal error: …" }`. That puts a presentation concern into
a domain error variant whose category, "I/O", is misleading.

## Decision (proposed)

Introduce a GUI-local error enum, e.g. `TaskError { Domain(DomainError), Crashed(&'static str) }`,
for `Message::JobFinished`, `FileLoaded` and `Saved`, rendered by the status bar.

## Consequences

- The domain error stays free of presentation cases, and the message wording becomes accurate.
- It touches roughly 30 GUI test sites for an event that cannot happen without a panic. That is
  why it was not done in Phase 3; schedule it when GUI error handling next changes.
