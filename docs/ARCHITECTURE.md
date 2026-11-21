# Architecture: JSON Formatter (Rust)

The design keeps the original layering of this document (domain → service layer → adapters →
entrypoints, with command/handler separation), updated for v0.1.0. That release has **two**
entry points sharing one engine: the iced desktop app and the headless CLI.

```
            ┌──────────────────────┐        ┌───────────────────────┐
            │ jsonfmt-gui  (iced)  │        │ jsonfmt-cli  (clap)    │
            │ bin: jsonfmt-gui     │        │ bin: jsonfmt           │
            └──────────┬───────────┘        └───────────┬───────────┘
                       │  Command → AppContext::dispatch │
                       ▼                                 ▼
┌──────────────────────────────────────────────────────────────────────────┐
│ jsonfmt-core                                                             │
│  service_layer/   AppContext (composition root + dispatcher), handlers   │
│  ports.rs         JsonParser · JsonSerializer · FormatConverter (traits) │
│  adapters/        SerdeJsonParser · JsonWriter · Xml/Csv/YamlConverter   │
│                   fs (bounded read, atomic write)                        │
│  domain/          entities · commands · DomainError/ErrorCategory ·      │
│                   Limits   (pure data, no I/O)                           │
└──────────────────────────────────────────────────────────────────────────┘
```

Dependencies point inward only. The crate boundaries enforce the important rules at compile
time: `jsonfmt-core` depends on neither iced nor clap, and `jsonfmt-cli` does not depend on
iced or any windowing crate. CI checks both with `cargo tree` (job `headless`).

## Crates

| Crate | Kind | Depends on | Responsibility |
|---|---|---|---|
| `jsonfmt-core` | library | serde_json (`preserve_order`, `arbitrary_precision`), serde, tempfile | all JSON semantics, conversions, limits, error categories, safe file I/O |
| `jsonfmt-cli` | binary `jsonfmt` | core, clap | argument parsing, stream handling, exit codes |
| `jsonfmt-gui` | binary `jsonfmt-gui` | core, iced 0.14, rfd 0.18 | windowing, state machine, dialogs, clipboard |

Workspace settings (version, edition 2024, MSRV 1.92, lints, release profile) live in the root
`Cargo.toml`; every crate inherits them.

## Core layers

### Domain (`crates/jsonfmt-core/src/domain/`)

- `entities.rs`: `JsonValue` (serde_json `Value`), `JsonDocument`, `ValueKind`, `IndentStyle`,
  `FormatOptions`, `ConvertOptions`, `OutputFormat` (`ALL` = advertised targets),
  `CsvFormulaPolicy`, `ValidationReport`.
- `commands.rs`: one struct per intent: `FormatJson`, `MinifyJson`, `ValidateJson`,
  `ConvertJson`; the `Command` enum; `CommandOutput`.
- `errors.rs`: `DomainError` (structured, `Display` is user-safe), `ErrorCategory` with the
  stable CLI `exit_code()`.
- `limits.rs`: `Limits` (64 MiB, depth 100) shared by both front ends.

A unit test (`domain_has_no_outward_imports`) fails if the domain imports another layer, iced
or clap (Task 1013).

### Ports (`ports.rs`)

Three small traits, kept only because they are actually substituted: the handler tests use
fakes, and converters are registered per target (Task 1014).

### Adapters (`adapters/`)

| Adapter | Notes |
|---|---|
| `SerdeJsonParser` | depth pre-scan, then serde_json, then a borrowed-key duplicate-key pass; maps errors to line/char-column |
| `JsonWriter` | pretty/compact writer with indent and recursive sort; exact number text |
| `XmlConverter`, `CsvConverter`, `YamlConverter` | hand-written emitters following [SPEC.md §4](SPEC.md#4-conversions-task-1067). They need no third-party format crates, and their output is verified in tests with quick-xml, csv and serde_yaml_ng. |
| `fs` | `decode_input` (UTF-8/BOM/UTF-16 detection), bounded `read_input_*`, atomic `write_output_file` |

*Why hand-written emitters?* Each is emit-only, needs exact control over escaping, lossiness
errors and determinism, and is under 250 lines with exhaustive tests. `serde_yaml` (proposed in
the first version of this document) is archived, and a library XML/CSV writer would still need
the same mapping layer.

### Service layer (`service_layer/`)

- `handlers.rs`: `handle_format_json`, `handle_minify_json`, `handle_validate_json`,
  `handle_convert_json`. Each one checks the size limit and empty input, parses through the
  port, executes through the ports, and returns a typed result.
- `context.rs`: `AppContext` builds the real adapters once and exposes `dispatch(Command)`,
  typed helpers, `limits()` and `supported_targets()`. It is `Clone + Send + Sync` (an `Arc`
  inside), so the GUI passes clones to worker threads.
- `fakes.rs` (test-only): `FakeJsonParser`, `FakeSerializer`, `FakeConverter` that record calls.

## CLI (`crates/jsonfmt-cli`)

- `args.rs`: clap derive definitions. This is the command contract in [CLI.md](CLI.md).
- `run.rs`: executes against injected streams (`Streams`). It is the only place that decides
  stdout vs stderr, and the only place that maps failures to exit codes. Output files are
  written only after the dispatch succeeds.
- `main.rs`: wires real stdin/stdout/stderr; no logic.

## GUI (`crates/jsonfmt-gui`): Elm architecture with explicit effects

```
 iced event ─► Message ─► App::update(&mut self, Message) -> Effect   (pure, unit-tested)
                                   │
                    main.rs::run_effect(Effect) -> iced::Task         (side effects)
                                   │
       worker::off_thread(|| worker::run(ctx, op, settings, input))   (std::thread)
                                   │
                         Message::JobFinished { id, result } ─► update
```

- `app.rs`: `App` state, `Message`, `Effect`, and all transitions: job ids and input revisions
  for stale-result protection, confirmation dialogs for unsaved work and overwrite, and
  large-input/output policy. It contains no JSON logic.
- `worker.rs`: the GUI's only bridge to the engine. It builds a core `Command` and calls
  `AppContext::dispatch`, exactly like the CLI.
- `view.rs`: widgets only (toolbar, status bar, responsive panes, modal dialog, editor key
  bindings).
- `shortcuts.rs`: one keyboard table for all platforms (`Modifiers::command()`).
- `main.rs`: argument handling (`jsonfmt-gui [FILE]`), the iced application builder, the
  subscriptions (keyboard, window close requests), and the effect runner (rfd dialogs,
  clipboard, file I/O on worker threads).

`update` returning an `Effect` instead of an opaque `iced::Task` is what lets the tests assert
exactly which side effect each message causes (Task 1039).

## Dependency rules

1. `domain/` imports nothing from other layers (enforced by a test).
2. `service_layer/` uses `domain`, `ports` and the concrete adapters only in `AppContext`.
3. Adapters use `domain` and `ports`.
4. `jsonfmt-core` has zero iced/clap dependencies; `jsonfmt-cli` has zero GUI dependencies
   (crate boundaries + CI `cargo tree` check).
5. Neither front end contains formatting or conversion logic. GUI/CLI parity tests
   ([TESTING.md](TESTING.md)) would catch any drift.

## Key decisions

| Decision | Rationale |
|---|---|
| serde_json with `arbitrary_precision` + `preserve_order` | no number precision loss; input key order preserved |
| reject duplicate keys | avoids silent data loss (SPEC §2.3) |
| depth pre-scan before parsing | prevents stack exhaustion; deterministic `NestingTooDeep` error |
| atomic writes via `tempfile` | failed writes never damage existing files |
| hand-written XML/CSV/YAML emitters | precise, documented mapping; no archived dependencies |
| `Effect` enum in the GUI | testable side effects without a window |
| no single-instance forwarding | optional in the plan; keeps GUI launches independent (GUI.md) |
