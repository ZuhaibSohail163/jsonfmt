# 0005. One domain error type with stable categories

- **Status:** Accepted (v0.1.0, PR #2; recorded retroactively)
- **Date:** 2026-11-21
- **Related:** tasks 1011, 1080; [SPEC.md §8](../../SPEC.md); [CLI.md §3](../../CLI.md)

## Context

The CLI needs stable exit codes (task 1080), the GUI needs the same error semantics, and
messages must be safe to show and log without leaking document content.

## Decision

A single `DomainError` enum covers input, usage, I/O, conversion and limit failures. Each
variant maps to an `ErrorCategory`, and `ErrorCategory::exit_code()` is the only source of CLI
exit codes (1–5). `Display` texts are user-safe and pinned by unit tests. Front-end-only
failures stay in the front ends: `Failure::Usage` in `jsonfmt-cli/src/failure.rs`, and GUI
confirmations.

## Consequences

- Error semantics are identical across interfaces and tested for parity.
- The domain enum carries I/O variants (`Io`, `OutputExists`). This is a pragmatic layering
  compromise in exchange for one category mapping.
- The GUI reports a crashed worker thread as `DomainError::Io`; ADR 0010 proposes a
  presentation-level type instead.
