# 0018. Document transformations: repair, patch and redaction

- **Status:** Accepted (implemented for v0.3.0; approved by the maintainer 2026-12-17)
- **Date:** 2026-12-16
- **Related:** tasks 1129 (repair), 1130 (JSON Patch, Merge Patch), 1131 (redaction), 1137 (Find
  and Replace, GUI only); ADR 0003, 0006, 0010, 0011; [SPEC.md §4.11–4.13](../../SPEC.md#411-repair-task-1129)

## Context

v0.3.0 adds operations that change a document rather than convert it. Each one raises its own
question:

- **Repair** must read text that is not JSON, so the parser cannot be used first.
- **Patch** takes two documents and must be atomic.
- **Redaction** handles sensitive data, so it must never reveal it.

All three must behave identically in the CLI and the GUI.

## Decision

1. **Pure domain modules, no new ports.** `domain/repair.rs`, `domain/patch.rs` and
   `domain/redact.rs` are pure functions over text or `JsonValue`. Nothing in them is
   substituted, so no trait is added (ADR 0003). The application layer composes them with the
   existing `JsonParser` and `JsonSerializer` ports. The new commands are `Command::Repair` and
   `Command::Redact`, plus `AppContext::patch` for patches, which takes two parsed documents
   like `diff`.
2. **Repair is a syntactic rewrite, verified by the strict parser.** The scanner applies four
   repairs outside strings and copies everything else byte for byte. It never removes or adds a
   line break, so every position in the result maps back to the original, and so do
   diagnostics. The rewritten text must then pass the strict parser. If it does not, the
   operation fails, and nothing is guessed. Valid input is returned unchanged.
3. **Patch works on a copy.** JSON Patch applies operations in order to a clone and returns it
   only when every operation succeeded (atomic). `test` uses the exact number comparison shared
   with `diff`. Work is charged per value inserted, copied or compared (`MAX_PATCH_WORK`),
   before a copy is made, and depth is checked before insertion. A patch therefore cannot
   overflow the stack, and its memory is bounded to about that of a maximum-size input (worst
   case measured: 2.9 GB, SPEC.md §4.12). The bound is coarse; a lower budget is a possible
   later decision.
4. **Redaction collects locations first, then replaces.** Key rules and JSONPath rules (through
   the existing RFC 9535 evaluator) yield normalized paths. Paths inside an already selected
   location are dropped, which makes overlaps deterministic. The count is the number of distinct
   locations.
5. **Privacy by construction.** Repair reports carry line, column and kind; patch errors carry
   the operation index and pointer; redaction reports carry a count. None has a field for a
   value, so neither front end can print or log one. The GUI does not persist redaction rules.
6. **Explicit replacement in the GUI.** Results go to the output panel. The input changes only
   through a deliberate action:
   - *Use as input* (repair), which confirms first when there are unsaved edits;
   - Replace and Replace all (Find, Task 1137). Replace all always confirms, because the editor
     has no undo.

   Find and Replace is GUI state over the editor text, not an engine operation: it does no JSON
   processing.

## Consequences

- The CLI gains `repair`, `patch` and `redact`. Exit codes are unchanged, except that
  `repair --check` reuses exit 6 ("differs/needs changes, not an error"), the meaning `diff`
  already gives it.
- Repair's line-preserving rule limits it to the four repairs. Anything that would need to move
  text across lines, such as a missing comma, stays an error, which is the intended behaviour.
- Patch is verified against `diff`: the property test `diff_patch_transforms_left_into_right`
  applies the generated JSON Patch with production code.
- Enforced by the domain purity scan in `domain/mod.rs` and `tests/architecture.rs`, and by unit,
  integration (`tests/transformations.rs`), CLI and GUI state tests.
