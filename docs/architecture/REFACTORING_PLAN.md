# Phase 3A refactoring plan: Clean Architecture boundaries

Status: **executed** (2026-11-21, task 1094). This document was written before the refactor and
then updated with the outcome (§7). The resulting architecture is described in
[../ARCHITECTURE.md](../ARCHITECTURE.md); decisions are recorded in [decisions/](decisions/).

## 1. Baseline

- Branch `feature/v0.2.0` @ `401038b` (Phase 2 committed). The only pre-existing working-tree
  change is a file-mode flip on `scripts/check.sh` (index `755`, working tree `644`), which is
  left untouched.
- `pwsh scripts/check.ps1`: fmt ✓, clippy ✓ (0 warnings), **176 tests passed / 0 failed /
  0 ignored** (9 test binaries), build ✓.

## 2. Existing structure (audit)

```
jsonfmt-core/src
  lib.rs              re-exports + with_trailing_newline
  domain/             entities.rs, errors.rs, limits.rs, commands.rs (+ unit tests in mod.rs)
  ports.rs            JsonParser, JsonSerializer, FormatConverter
  adapters/           json_parser.rs (serde_json), serializer.rs, xml.rs, csv.rs, yaml.rs,
                      fs.rs (filesystem), mod.rs (JSON-path helper)
  service_layer/      handlers.rs, context.rs (AppContext), fakes.rs
jsonfmt-cli/src       main.rs, args.rs (clap), run.rs (dispatch + I/O + error reporting)
jsonfmt-gui/src       main.rs (args + iced wiring + effect runner), app.rs (state + messages +
                      transitions), app/tests.rs, view.rs, worker.rs, shortcuts.rs
```

| Finding | Evidence | Action |
|---|---|---|
| Application layer depends on infrastructure | `service_layer/context.rs` imports `adapters::{SerdeJsonParser, …}` to build `AppContext::new()` | move wiring to a top-level composition root (`composition.rs`) |
| Application DTOs in the domain | `domain/commands.rs` (`FormatJson`, `Command`, `CommandOutput`, …) | move to `application/commands.rs` |
| Pure algorithms mixed with I/O adapters | `adapters/` holds both pure emitters (serializer, XML/CSV/YAML) and serde_json/filesystem code | pure algorithms → `domain/` (no trait impls there); thin port adapters + parser + fs → `infrastructure/` |
| Duplicated business rule | "JSON whitespace only ⇒ empty input" in `handlers::is_json_blank` and `json_parser::is_blank` | single `domain::is_json_blank` |
| Unclear public API | `pub mod adapters/ports/service_layer` expose internals; handlers are `pub` but only used by `AppContext` | `domain`, `application`, `infrastructure` public with narrowed contents; use cases `pub(crate)` |
| Large presentation modules | `cli/run.rs` 400 lines, `gui/app.rs` 762 lines, `gui/main.rs` 272 lines | split by responsibility (§4) |
| Inconsistent module style | core uses `dir/mod.rs`, GUI uses `app.rs` + `app/` | convention: **`mod.rs` for directory modules** everywhere |
| Domain enforcement by text match of one directory | `domain_has_no_outward_imports` test | generalize to per-layer rules + Cargo-metadata crate rules (3B) |
| Error type spans layers | `DomainError` also carries I/O variants (`Io`, `OutputExists`) | **keep** (one stable category → exit-code mapping for both front ends; ADR 0005) |
| GUI maps a crashed worker to `DomainError::Io` | `gui/main.rs::crashed` | keep for now; documented as a known concern (§6) |

Things that are already sound and stay unchanged: crate split and dependency direction
(core ← cli, core ← gui), the CLI being headless, all JSON behavior living in the core, GUI
`update` being pure with explicit `Effect`s, and the ports (both are used: fakes in handler tests
and per-target converter registration).

## 3. Target structure (core)

```
jsonfmt-core/src
  lib.rs                 crate docs, stable re-exports, with_trailing_newline
  composition.rs         AppContext::new / with_limits / Default (wires infrastructure)
  domain/                model + rules, no I/O, no traits from outer layers
    mod.rs, entities.rs, errors.rs, limits.rs,
    json_path.rs         JSON-path rendering for diagnostics
    serialize.rs         pretty / compact JSON writer
    convert/{mod,xml,csv,yaml}.rs   pure JSON → XML/CSV/YAML functions
  application/           use cases; depends on domain only
    mod.rs, commands.rs, ports.rs, use_cases.rs, context.rs (AppContext + dispatch),
    fakes.rs (#[cfg(test)])
  infrastructure/        external integrations; depends on domain + application ports
    mod.rs, json_parser.rs (serde_json), fs.rs (filesystem),
    adapters.rs          JsonWriter / XmlConverter / CsvConverter / YamlConverter → domain fns
```

Allowed module dependencies (enforced by a test, 3B):

```
domain  ←  application  ←  infrastructure  ←  composition
   ↑___________↑___________________↑____________|
```

`domain` imports only `domain`; `application` imports `domain` + `application`; `infrastructure`
imports `domain` + `application` (ports); `composition.rs` and `lib.rs` may import everything.

Crates stay where they are (`crates/jsonfmt-{core,cli,gui}`). Moving them would touch packaging
(`cargo-packager` paths), CI, scripts and docs for no functional gain (ADR 0001).

## 4. Presentation splits

| Crate | Before | After |
|---|---|---|
| CLI | `run.rs` | `run.rs` (subcommand workflows), `io.rs` (input sources, stdout, output files), `failure.rs` (failure → stderr line + exit code) |
| GUI | `app.rs`, `main.rs` | `app/mod.rs` (`App` + transitions), `app/state.rs` (state value types, size thresholds), `app/message.rs` (`Message`, `Effect`), `app/tests.rs`; `main.rs` (iced wiring), `launch.rs` (argument handling), `effects.rs` (effect runner) |

No behavior moves between crates. `args.rs`, `view.rs`, `worker.rs` and `shortcuts.rs` are
already single-purpose.

## 5. Steps (each followed by tests)

1. Domain: add `json_path`, `serialize`, `convert/*`, `is_json_blank`; move commands out.
2. Application: `commands`, `ports`, `use_cases`, `context`, `fakes`.
3. Infrastructure: `json_parser`, `fs`, `adapters`; add `composition.rs`.
4. CLI split; update imports (`jsonfmt_core::infrastructure::fs`).
5. GUI split; convert to `mod.rs` style.
6. Visibility pass (narrow `pub`), lib re-exports, docs references, final gate.

## 6. Compatibility and risk

- **External behavior:** unchanged by design. Guarded by the existing 176 tests, which include
  golden outputs, CLI black-box tests (exit codes, stdout/stderr), CLI/GUI parity and the
  Phase 1 order regression. Every test is kept; only `use` paths change.
- **Internal Rust API (workspace-only, `publish = false`):** `jsonfmt_core::adapters::*`,
  `::ports::*` and `::service_layer::*` are replaced by `::domain`, `::application` and
  `::infrastructure` paths. All root re-exports (`AppContext`, `FormatJson`, `DomainError`, …)
  stay identical, so CLI/GUI code changes are limited to the file-I/O import path.
- **Risks:** a missed import produces compile errors, not behavior changes. Visibility narrowing
  could break a test, and is caught by `cargo test`. No dependency, packaging or CI changes are
  needed in 3A.
- **Known concern kept:** the GUI maps a crashed worker thread to `DomainError::Io`. A dedicated
  presentation error type would be cleaner, but it touches many GUI tests for an event that
  cannot occur without a panic. Revisit if GUI error handling grows.

## 7. Outcome

Executed as planned; see [../IMPLEMENTATION_STATUS.md](../IMPLEMENTATION_STATUS.md) (tasks
1094–1100) for verification.

- **Structure:** as in §3–§4. `json_parser.rs` keeps its string-aware scanners (depth pre-scan,
  unclosed-construct context), because they exist only to support serde_json error mapping.
  `with_trailing_newline` moved into the domain (still re-exported at the crate root).
- **Compatibility:** after Milestone 3A the gate passed with 186 tests (176 baseline + 10 new;
  no test removed). Re-generating all golden files produced no diff, the CLI still links no
  GUI crate, and the Phase 1 regression fixture validates with display variables removed.
- **Internal API changes** (workspace-only): `jsonfmt_core::adapters::fs` →
  `jsonfmt_core::infrastructure::fs`; `ports` → `application::ports`; `service_layer` →
  `application`; adapter types → `infrastructure::{SerdeJsonParser, JsonWriter, …}`; use-case
  functions are now `pub(crate)`. All root re-exports are unchanged.
- **Kept concern:** the GUI worker-crash mapping (§6), now recorded as ADR 0010 (Proposed).
