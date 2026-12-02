# 0004. Conversion architecture: pure emitters behind ports

- **Status:** Accepted (v0.1.0, PR #2; recorded retroactively). Refined in Phase 3: emitters
  moved from `adapters/` into `domain/convert/` as pure functions (ADR 0003).
- **Date:** 2026-11-21
- **Related:** tasks 1025–1027, 1067, 1071; [SPEC.md §4](../../SPEC.md)

## Context

The plan requires documented, deterministic JSON → XML, CSV and YAML conversion, with explicit
errors for unrepresentable data and CSV formula-injection protection. As documented in the
v0.1.0 ARCHITECTURE.md, `serde_yaml` is archived, and a library XML/CSV writer would still need
the same mapping layer.

## Decision

Each format is a hand-written, emit-only function
`(&JsonValue, &ConvertOptions) -> Result<String, DomainError>` in `domain/convert/`. It
follows SPEC.md §4 exactly and reports a JSON path for unrepresentable values. A thin
`FormatConverter` adapter per format registers it with `AppContext`. Parsers for these formats
(quick-xml, csv, serde_yaml_ng) are **dev-dependencies only**, used to verify the output.

## Consequences

- There are no runtime dependencies for conversions, and the escaping and lossiness rules are
  fully under our control.
- We own the correctness of the escaping: golden files, real-parser round trips and property
  tests must stay exhaustive. In Phase 3 a property test found that a single-column CSV row
  with an empty value was emitted as a blank line, which readers skip. It is now written as
  `""` (SPEC.md §4.3).
- Adding a format is local: one emitter, one adapter, one `OutputFormat` variant and one
  registration line (DEVELOPMENT.md §12).
