# 0003. Clean Architecture layers inside `jsonfmt-core`

- **Status:** Accepted (implemented in Phase 3; approved by the maintainer 2026-11-21, decision D14)
- **Date:** 2026-11-21
- **Related:** tasks 1094–1100; [REFACTORING_PLAN.md](../REFACTORING_PLAN.md); [ARCHITECTURE.md §2](../../ARCHITECTURE.md)

## Context

The v0.1.0 core had `domain/`, `ports.rs`, `adapters/` and `service_layer/`. The audit found:

- the dispatcher imported concrete adapters, so the application depended on infrastructure;
- the command DTOs sat in the domain;
- pure algorithms were mixed with serde_json and filesystem code;
- one business rule ("whitespace only = empty") was implemented twice.

## Decision

Four logical layers in one crate: `domain` (model, rules, pure serialization/conversion),
`application` (commands, ports, use cases, `AppContext`), `infrastructure` (serde_json parser,
port adapters, filesystem), and a private `composition` module, the only place adapters are
wired into `AppContext::new()`. Dependencies point inward only.

Traits (ports) exist only where they are actually substituted: fakes in the use-case tests, and
converters registered per target format. There is no DI framework, and the composition root is
a plain `impl AppContext` block. Directory modules use `mod.rs` throughout.

## Consequences

- Each layer can be tested on its own. Pure converters have no trait in the way, and use cases
  are tested with fakes.
- Internal module paths changed (`adapters::*` → `infrastructure::*` / `domain::*`). All root
  re-exports stayed identical, and no external behavior changed: all golden outputs are
  byte-identical.
- Enforced by `crates/jsonfmt-core/tests/architecture.rs`: per-layer forbidden `crate::`
  imports, forbidden I/O APIs (`std::fs/net/process/env`, `tempfile`) in `domain` and
  `application`, and no `super::super`. The absence of UI/CLI crates in the core is checked
  against `cargo metadata`.
- Within a crate the layer check is a text scan, because Rust has no module-level dependency
  metadata. It matches `crate::<layer>` paths, so a grouped import such as
  `use crate::{infrastructure::X}` would not be caught; review keeps imports in the
  `use crate::<layer>::…` form used throughout the core.
