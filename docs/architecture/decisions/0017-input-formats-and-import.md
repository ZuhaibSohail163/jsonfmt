# 0017. Input formats and the import port

- **Status:** Accepted (implemented for v0.3.0; approved by the maintainer 2026-12-17)
- **Date:** 2026-12-16
- **Related:** tasks 1128 (JSON Lines), 1132 (CSV), 1133 (YAML); ADR 0003 (layers), 0004
  (conversion), 0009 (dependencies); [SPEC.md §4.14–4.16](../../SPEC.md#414-json-lines-input-task-1128)

## Context

Until v0.2.x every input was JSON, and every non-JSON format was output only (ADR 0004). v0.3.0
reads JSON Lines, CSV and YAML. Three questions needed an answer: where the format is named;
where each reader lives, given that two of them need third-party crates; and how readers enforce
the existing limits. The limits are input size and nesting depth, and also the YAML-specific
risk of alias expansion ("billion laughs").

## Decision

1. **`InputFormat`** (`domain/entities.rs`) names the formats: `Json`, `JsonLines`, `Csv`,
   `Yaml`. `InputFormat::from_file_name` maps `.jsonl`/`.ndjson`, `.csv`, `.yaml`/`.yml`. Both
   front ends use it, so a file is recognised the same way in the CLI and the GUI.
2. **One new port, `FormatImporter`** (`application/ports.rs`): `source()` and
   `import(input, options, limits) -> JsonValue`. It mirrors `FormatConverter` and is substituted
   in tests. Adapters live in `infrastructure/`: `CsvImporter` (the `csv` crate) and
   `YamlImporter` (`saphyr-parser`). They are registered only in `composition.rs`, and
   `AppContext::supported_sources()` lists them for both front ends.
3. **JSON Lines is not an importer.** It is JSON, split by lines: the pure splitter
   (`domain/jsonl.rs`) finds records, and the application layer parses each one with the
   existing `JsonParser` port. Duplicate-key, number and depth rules are therefore identical to
   JSON. Empty input is an empty dataset (zero records, the JSON `[]`); a line break or spaces
   without a value is a blank record, which is an error.
4. **Import produces a `JsonValue` and nothing else.** `Command::Import` imports, then formats
   with the normal serializer. Conversions run only from JSON: a non-JSON source can only be
   converted `--to json` (usage error otherwise), so N inputs never multiply by M outputs.
5. **Shared preconditions in the application layer.** The size limit, BOM removal and the
   empty-input check run once, before any importer (`use_cases::prepare`). JSON Lines applies
   the size limit and BOM removal only, because empty JSON Lines input is valid. Each importer must
   enforce the depth limit while building the value, and may add format limits. YAML: at most
   1,000,000 values produced by aliases (`ImportLimit`, exit 5).
6. **Strictness over guessing.** Each reader rejects what it cannot represent exactly:
   - CSV: ragged rows, duplicate headers, stray quotes;
   - YAML: several documents, custom tags, complex or duplicate keys, `.inf`/`.nan`.

   CSV cells stay strings unless type inference is requested. Error messages give line and
   column but never data values (`DomainError::Import`).
7. **Dependencies** (ADR 0009): `csv` 1.4 and `saphyr-parser` 0.4 (pure Rust, no I/O), used only by the
   two adapters in `jsonfmt-core::infrastructure`. `cargo deny` checks their licenses and
   advisories. The CSV reader is pre-checked by our own quoting scanner, because the crate
   silently accepts text after a closing quote.

## Consequences

- A new input format is a new `InputFormat` variant and one importer adapter. The use cases,
  CLI flags and GUI tools reuse the same path.
- The JSON value model (ADR 0006) stays the only document model. Importers must produce exact
  number text, which YAML numbers satisfy (`0x1F` → `31`, `1.` → `1.0`).
- Inputs are held in memory like JSON. The value tree costs roughly 120–310 bytes per CSV cell
  (an object entry and a copy of the column name per cell), so CSV import peaks at 5–51× the
  CSV size depending on cell length, and at most about 11× the JSON it produces
  ([BENCHMARKS.md](../../BENCHMARKS.md#csv-import-memory-windows-11-same-machine-rust-1991-2026-12-17)). For CSV import
  only, the relative memory target is therefore measured against the JSON produced (≤ 16×,
  approved 2026-12-17); every other operation keeps the input-based target. A streaming
  CSV-to-JSON writer would lower this but bypasses the value model; it is not part of this
  decision and remains a candidate for later.
- Enforced by `tests/architecture.rs` (the front ends may not depend on `csv` or
  `saphyr-parser`; adapters are wired only in `composition.rs`; the domain stays free of I/O), by unit tests in each importer, by `tests/transformations.rs`, and by
  the property test `yaml_import_round_trips_the_yaml_converter`.
