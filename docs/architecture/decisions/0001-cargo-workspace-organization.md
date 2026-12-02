# 0001. Cargo workspace organization

- **Status:** Accepted (v0.1.0, PR #2; recorded retroactively)
- **Date:** 2026-11-21
- **Related:** tasks 1002, 1065; ADR 0002, 0007; [REFACTORING_PLAN.md §3](../REFACTORING_PLAN.md)

## Context

The product has two interfaces (desktop GUI, headless CLI) that must behave identically, and
the CLI must run on machines without a display. Crate boundaries are the only dependency
boundaries the Rust compiler enforces.

## Decision

One Cargo workspace with three crates under `crates/`: `jsonfmt-core` (library),
`jsonfmt-cli` (binary `jsonfmt`) and `jsonfmt-gui` (binary `jsonfmt-gui`). Shared metadata,
lints and the release profile live in the root `Cargo.toml`, and `Cargo.lock` is committed.

In Phase 3 the reference layout (with `docs/testing/` and `docs/development/` directories) was
evaluated. The crates stay where they are, and only `docs/architecture/` was added, because it
has a real responsibility.

## Consequences

- The compiler prevents the core from using iced or clap, and prevents the CLI from linking
  GUI crates. `crates/jsonfmt-core/tests/architecture.rs` re-checks this on the resolved graph.
- Packaging (`cargo-packager` paths), CI, scripts and docs refer to `crates/…`; moving crates
  would require changing all of them for no functional gain.
- A new front end would be a new crate depending only on `jsonfmt-core`.
