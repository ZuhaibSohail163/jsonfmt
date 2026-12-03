# 0011. Placement and design of the v0.2.0 features

- **Status:** Accepted (implemented in Phase 4; approved by the maintainer 2026-12-02, decisions
  D17, D19; item 6 revised for D18, then superseded by [ADR 0012](0012-update-checking.md))
- **Date:** 2026-12-02
- **Related:** tasks 1058–1063; ADR 0003 (layers), 0004 (conversion), 0007 (CLI/GUI);
  [SPEC.md §4.5–4.8, §10](../../SPEC.md)

## Context

v0.2.0 adds type generation, queries, comparison, a tree view, syntax highlighting and an
update check. Each needs a home that respects the layer rules, and several have more than one
reasonable design.

## Decision

1. **All JSON logic stays in `jsonfmt-core::domain`** as pure modules: `generate/` (shared
   shape inference, plus separate TypeScript and JSON Schema renderers), `query/` (RFC 9535
   parser and evaluator), `diff.rs`, `number.rs` (exact numeric comparison shared by query and
   diff), `outline.rs` (tree data), `syntax.rs` (token classes), and `update.rs` (SemVer and
   channel rules). The front ends only present the results.
2. **TypeScript and JSON Schema are conversion targets** (`OutputFormat::TypeScript` and
   `OutputFormat::JsonSchema`, registered as `FormatConverter`s). Both front ends therefore get
   them through the existing target lists, options, output-file safety and parity tests,
   without a new command.
3. **Queries use RFC 9535 JSONPath, implemented in-house.** The plan's "jq-style" wording is not
   a requirement for jq syntax, and the standard has a compliance suite to test against. There
   is no new runtime dependency. `match()` and `search()` are rejected because they need an
   RFC 9485 regex engine.
4. **Comparison is positional for arrays** and order-insensitive for objects, linear in the input
   size. The CLI exits **6** when the documents differ, because 1 already means invalid input.
   Machine-readable output is RFC 6902 JSON Patch with an extra `old` member.
5. **The tree view and highlighting are GUI-only**, as planned. Their state lives in the GUI
   (`tree.rs`, `highlight.rs`), and they read data through core functions. The tree draws only
   the rows in the viewport; highlighting uses iced's incremental `Highlighter` interface. A
   custom highlighter was chosen over `iced_highlighter`/syntect: no new dependencies, and the
   token rules are shared with the core.
6. *Superseded by [ADR 0012](0012-update-checking.md) (2026-12-03): v0.2.0 has a
   user-initiated update check after all.* Original text: **Update checking is deferred to
   v0.3.0** (decision D18; task 1063). v0.2.0 stays fully
   offline: no network client, no settings file, no update controls. The pure rules
   (`domain::update`) and the `ReleaseSource` port with `UpdateChecker` (`application::update`)
   remain as tested groundwork that neither application uses. An architecture test rejects
   HTTP/TLS crates in every workspace member, so adding a transport in v0.3.0 is a deliberate,
   reviewed change.

## Consequences

- No new runtime dependency. One dev-dependency (`jsonschema`) independently validates the
  generated schemas.
- The core's public API grows: `QueryJson`, `JsonPathQuery`, `QueryOptions`/`QueryReport`,
  `DiffOptions`/`DiffReport`/`DiffFormat`, `AppContext::{query, parse, compare}`,
  `domain::{outline, update, tokenize_line}`, and two `OutputFormat` variants. `OutputFormat::ALL`
  and the "unsupported format" message list the new targets.
- New CLI surface: `query` and `diff` subcommands, exit code 6 (diff only), and two new
  `convert` targets. Existing commands, codes and outputs are unchanged; all golden files are
  byte-identical.
