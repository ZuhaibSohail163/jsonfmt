# Architecture: JSON Formatter (Rust)

JSON Formatter is a Cargo workspace with one shared engine and two independent front ends: an
iced desktop app and a headless CLI. This document describes the implemented structure (Phase 3,
v0.2.0 preparation). The reasoning behind the main choices is recorded in the
[architecture decision records](architecture/decisions/); the refactoring that produced this
layout is in [architecture/REFACTORING_PLAN.md](architecture/REFACTORING_PLAN.md).

## 1. Workspace and crates

```mermaid
flowchart LR
    subgraph presentation["Presentation"]
        CLI["jsonfmt-cli<br/>bin: jsonfmt<br/>clap"]
        GUI["jsonfmt-gui<br/>bin: jsonfmt-gui<br/>iced 0.14, rfd"]
    end
    subgraph core["jsonfmt-core (library)"]
        INF["infrastructure<br/>serde_json parser · port adapters · fs"]
        APP["application<br/>commands · ports · use cases · AppContext"]
        DOM["domain<br/>model · errors · limits · serialize · convert"]
        COMP["composition<br/>AppContext::new()"]
    end
    CLI --> APP
    GUI --> APP
    CLI -. "infrastructure::fs" .-> INF
    GUI -. "infrastructure::fs" .-> INF
    COMP --> INF
    COMP --> APP
    INF --> APP
    INF --> DOM
    APP --> DOM
```

| Crate | Kind | Runtime dependencies | Responsibility |
|---|---|---|---|
| `jsonfmt-core` | library | serde_json (`preserve_order`, `arbitrary_precision`), serde, tempfile, ureq (rustls; update check only, ADR 0012) | all JSON semantics, conversions, limits, error categories, safe file I/O |
| `jsonfmt-cli` | binary `jsonfmt` | core, clap | arguments, streams, exit codes. Never links a GUI library |
| `jsonfmt-gui` | binary `jsonfmt-gui` | core, iced 0.14, rfd 0.18 | window, state machine, dialogs, clipboard |

Crates stay in `crates/` (ADR 0001). Workspace settings (version, edition 2024, MSRV 1.92, lints,
release profile) live in the root `Cargo.toml`.

## 2. Layer boundaries and dependency direction

Dependencies point inward: **presentation → application → domain**, with infrastructure
implementing application ports. Within `jsonfmt-core`:

| Layer | May import | Must not import / use | Contents |
|---|---|---|---|
| `domain/` | `domain` | `application`, `infrastructure`, `composition`, iced, clap, `std::fs/net/process/env`, tempfile | value model, value objects, errors, limits, `is_json_blank`, `with_trailing_newline`, pure serialization (`serialize.rs`) and conversions (`convert/`), JSON-path rendering |
| `application/` | `domain`, `application` | `infrastructure`, `composition`, I/O APIs | commands, ports (traits), use cases, `AppContext` dispatcher, fakes (tests only) |
| `infrastructure/` | `domain`, `application` (ports) | `composition` | `SerdeJsonParser`, port adapters (`JsonWriter`, converters and generators, `CsvImporter`/`YamlImporter`), `fs` (bounded read, atomic write), `update` (HTTPS release source, the only user of `ureq`; installation detection) |
| `composition.rs` | everything | – | `AppContext::new()` / `with_limits()` / `Default` and `update_checker()`: the only place adapters are wired in |

Crate rules: the core reaches no iced/winit/wgpu/rfd/clap crate; the CLI reaches no GUI/windowing
crate; both front ends depend on the core and on no JSON/format library directly; the front ends
do not depend on each other; there are no cycles.

**Enforcement:** `crates/jsonfmt-core/tests/architecture.rs` checks the crate rules against the
resolved `cargo metadata` graph and the layer rules against each layer's source (comments
excluded). It also checks that CI still runs the gate on the whole workspace. Its own tests feed
it known violations, and live probes (an infrastructure import in the application layer, `iced`
added to the CLI) were confirmed to fail. CI's `headless` job additionally checks `ldd` on the
Linux CLI binary.

## 3. Core components

### Domain model (`domain/`)

- `JsonValue` = `serde_json::Value` with exact number text and input key order (ADR 0006).
  `JsonDocument` wraps a parsed value; `ValueKind` names its type.
- Value objects: `IndentStyle` (1–16 spaces or tab), `FormatOptions`, `ConvertOptions`,
  `OutputFormat` (`ALL` = advertised targets), `CsvFormulaPolicy`, `Limits` (64 MiB, depth 100),
  `ValidationReport`.
- `DomainError` + `ErrorCategory` (stable exit codes, ADR 0005).
- Pure processing: `serialize::{to_pretty, to_compact}` and `convert::{to_xml, to_csv, to_yaml}`.
  These are functions of `(&JsonValue, &options)` with no I/O, so they are directly unit-testable.
- v0.2.0 (ADR 0011), all pure:
  - `generate/`: shape inference shared by the TypeScript and JSON Schema renderers;
  - `query/`: RFC 9535 JSONPath parser and bounded evaluator (`JsonPathQuery`);
  - `diff.rs`: structural comparison rendered as text or JSON Patch;
  - `number.rs`: exact numeric equality, used by query and diff;
  - `outline`: windowed children and previews for the tree view;
  - `syntax/`: per-line token classes for highlighting: JSON (`mod.rs`), XML, YAML and
    TypeScript output (`xml.rs`, `yaml.rs`, `typescript.rs`); lexical only, never parses,
    and no I/O;
  - `update`: SemVer, release channels and reading the GitHub releases list.
- v0.3.0 (ADR 0017, 0018), all pure:
  - `InputFormat`, `ImportOptions` and `CsvImportOptions` name what is read;
  - `jsonl.rs`: JSON Lines record splitting (each record is parsed by the `JsonParser` port);
  - `convert/jsonl.rs`: JSON → JSON Lines;
  - `repair.rs`: the line-preserving repair scanner and its report;
  - `patch.rs`: RFC 6902 JSON Patch and RFC 7396 Merge Patch, atomic and bounded;
  - `redact.rs`: key and JSONPath redaction with deterministic overlaps;
  - `generate/{csharp,python,rust}.rs` with shared naming rules in `generate/names.rs`.

### Application services (`application/`)

- **Commands**: `FormatJson`, `MinifyJson`, `ValidateJson`, `ConvertJson`, `QueryJson`, and since
  v0.3.0 `LinesJson`, `ImportJson`, `RepairJson`, `RedactJson` (one per intent), wrapped by
  `Command`; results are `CommandOutput::{Text, Valid, Query, Lines, Repair, Redact}`.
  Comparison is `AppContext::compare` and patching is `AppContext::patch`, each over two
  documents parsed with `AppContext::parse`, so each input error names its document.
- **Ports**: `JsonParser`, `JsonSerializer`, `FormatConverter`, `FormatImporter` (ADR 0017).
  They are kept because they are actually substituted (fakes in use-case tests) and because
  converters and importers are registered by format (ADR 0003).
- **Use cases** (`use_cases.rs`, crate-private): each one checks size and emptiness, parses
  through the port, executes through the serializer/converter port, and returns a typed result.
- **`AppContext`**: `Clone + Send + Sync` (an `Arc` inside). It holds the ports and limits;
  `dispatch(Command)` and typed helpers (`format`, `minify`, `validate`, `convert`);
  `supported_targets()` and `supported_sources()` drive both UIs' format lists.
- **Update checking** (`update.rs`, ADR 0012): `UpdateChecker` asks a `ReleaseSource` (port)
  for the release list and builds an `UpdateReport` with the pure rules in `domain::update`:
  versions, channels, installation methods, asset names and manual steps. The production
  source is `infrastructure::update::GithubReleaseSource` (HTTPS via `ureq`), created only by
  `jsonfmt_core::update_checker` (composition) and used only when the user asks (`jsonfmt
  update`, GUI Help menu). Installation detection is `infrastructure::update::detect_installation`.
  The architecture test allows that one HTTP client in that one module and bans all others.

### Infrastructure adapters (`infrastructure/`)

| Adapter | Implements | Notes |
|---|---|---|
| `SerdeJsonParser` | `JsonParser` | depth pre-scan, then serde_json, then a borrowed-key duplicate-key pass; maps errors to line/character column and names the unclosed construct for incomplete input |
| `JsonWriter` | `JsonSerializer` | forwards to `domain::serialize` |
| `XmlConverter`, `CsvConverter`, `YamlConverter` | `FormatConverter` | forward to `domain::convert` |
| `JsonLinesConverter` | `FormatConverter` | forwards to `domain::convert::jsonl` |
| `TypeScriptGenerator`, `JsonSchemaGenerator`, `CSharpGenerator`, `PythonGenerator`, `RustGenerator` | `FormatConverter` | forward to `domain::generate` |
| `CsvImporter` (`csv_import.rs`), `YamlImporter` (`yaml_import.rs`) | `FormatImporter` | strict CSV (via the `csv` crate after a quoting pre-check) and YAML (`saphyr-parser` events, core schema, bounded aliases) to `JsonValue` |
| `fs::{decode_input, read_input_stream, read_input_file, write_output_file}` | – | UTF-8/BOM/UTF-16 detection, bounded reads, atomic no-clobber or replace writes; used directly by both front ends |

## 4. CLI flow (`crates/jsonfmt-cli`)

| Module | Responsibility |
|---|---|
| `args.rs` | clap definitions: the public command contract ([CLI.md](CLI.md)) |
| `run.rs` | subcommand workflows: build a core `Command`, dispatch, route the result; `diff` parses both inputs and calls `AppContext::compare` (exit 6 when different) |
| `io.rs` | input sources (file / stdin / `-`), terminal-stdin guard, destination checks, stdout writing |
| `failure.rs` | the single mapping from a failure to one stderr line and an exit code |
| `main.rs` | wires real stdin/stdout/stderr; no logic |

```mermaid
sequenceDiagram
    participant U as shell
    participant M as main.rs
    participant R as run.rs
    participant IO as io.rs
    participant C as AppContext (core)
    participant F as failure.rs
    U->>M: jsonfmt format in.json -o out.json
    M->>R: run(cli, ctx, streams)
    R->>IO: check_destination (overwrite / same file)
    R->>IO: read_source (bounded, decoded)
    R->>C: dispatch(Command::Format)
    alt success
        C-->>R: CommandOutput::Text
        R->>C: infrastructure::fs::write_output_file (atomic) or stdout
        R-->>M: exit 0
    else error
        C-->>R: DomainError
        R->>F: report → stderr line
        R-->>M: category exit code (1–5)
    end
```

## 5. GUI flow (`crates/jsonfmt-gui`): Elm architecture with explicit effects

| Module | Responsibility |
|---|---|
| `main.rs` | iced application builder, subscriptions (keyboard, close requests, window resize, OS theme changes) |
| `launch.rs` | `jsonfmt-gui [FILE]` / `--help` / `--version`; refuses CLI subcommands |
| `app/mod.rs` | `App` and all transitions (`update` is pure, returns an `Effect`) |
| `app/state.rs`, `app/message.rs` | state value types and size thresholds; `Message`, `Effect` |
| `app/shell.rs` | shell presentation state: selected tool, search, collapsed groups, sidebar, open menu, Settings/shortcuts dialog, window size and responsive thresholds (incl. how much of the Formatter toolbar fits, `ToolbarFit`), panel split (clamped 25–75 %) |
| `tools.rs` | tool registry: the 11 sidebar tools with group, icon, keywords, what each focuses (an operation or a target format) and which options change its result (`Tool::options`); runs nothing itself |
| `effects.rs` | executes effects: worker threads, rfd dialogs, clipboard, file I/O; `settle` turns worker outcomes into `TaskError` results (ADR 0010) |
| `worker.rs` | the GUI's only bridge to the core: builds a `Command`, calls `AppContext::dispatch`; a comparison asks the core for both the text report and the JSON Patch of one parse |
| `view/`, `shortcuts.rs` | widgets only: `chrome.rs` (menu bar, menus, sidebar, rail), `workspace.rs` (header, per-tool toolbar and result panel), `status.rs`, `dialogs.rs`; one keyboard table for all platforms |
| `tree.rs` | tree-view presentation state: expanded nodes, chunked children, viewport window (reads `domain::outline`; never mutates the document) |
| `highlight.rs` | iced `Highlighter` over the core tokenizers, chosen by the output's format (JSON, diff, XML, YAML, TypeScript; CSV plain); theme-dependent colors with tested WCAG AA contrast |
| `preferences.rs` | the six remembered preferences (ADR 0016): file location per platform, bounded tolerant reader, writer; saving goes through `effects.rs` (debounced, temp file then replace, generation gate against stale writes) |
| `build.rs` | Windows only: embeds the icon and version information in `jsonfmt-gui.exe` (`embed-resource`, build-time only) |
| `theme/` | SyntaxDesk design system (ADR 0015): color tokens of Midnight Dark and Cloud Light, metrics, native fonts; `styles.rs` holds every widget style. Presentation only, no state |
| `ui/` | shared building blocks; `icons.rs`: Lucide icon-font glyphs and `icon_button` (tooltip required); `dropdown.rs`: a controlled drop-down menu widget (the open menu is `App` state; a click outside reports a dismiss message) |

The design system was added in v0.3.0 Phase 1; the SyntaxDesk shell uses it from Phase 2.
Selecting a tool changes only shell state (and, for converters and generators, the target
format); it never touches the input, the output or a running job. See
[DESIGN_SYSTEM.md](DESIGN_SYSTEM.md).

```mermaid
flowchart LR
    E[iced event] --> M[Message]
    M --> U["App::update<br/>(pure)"]
    U --> S[(App state)]
    U --> X[Effect]
    X --> R["effects::run_effect"]
    R --> W["worker::off_thread<br/>(std::thread)"]
    W --> D["AppContext::dispatch"]
    D --> J["Message::JobFinished { id, result }"]
    J --> U
    S --> V["view (widgets)"]
```

No JSON logic lives in the GUI. `update` returning an `Effect` (instead of an opaque
`iced::Task`) is what makes every transition unit-testable without a window (ADR 0007).

## 6. Error handling

- One error type, `DomainError`, crosses the core boundary. Its `Display` text is user-safe:
  locations and JSON paths, never document content beyond a truncated, escaped key name.
- `ErrorCategory` (invalid input, usage, I/O, conversion, limit) is the stable classification.
  The CLI maps it to exit codes 1–5 in `failure.rs`; the GUI shows the message in its status bar.
  This keeps both interfaces' error semantics identical (ADR 0005).
- Front-end-only failures stay in the front end: `Failure::Usage` for CLI argument combinations,
  and GUI confirmations for overwrite and unsaved work. GUI task results use `TaskError`
  (`Domain`, `Document` for one side of a comparison, `Crashed` for a worker thread that
  stopped), so a bug is never reported as an I/O error (ADR 0010).
- No panics on user input (property tests feed arbitrary bytes, strings and mutated documents).

## 7. Asynchronous processing (GUI)

All parsing, conversion and file I/O run on dedicated `std::thread`s (`worker::off_thread`),
never on the UI thread. Results come back as messages tagged with a job id and the input
revision they were started from. `update` drops results from cancelled, superseded or stale
jobs, so old work can never overwrite newer input (GUI.md §Processing). The CLI is synchronous
by design.

## 8. Extension points

| To add… | Touch | Guide |
|---|---|---|
| a conversion format | `domain/convert/<fmt>.rs`, an adapter in `infrastructure/adapters.rs`, `OutputFormat`, `composition.rs` | [DEVELOPMENT.md §12](DEVELOPMENT.md#12-extending-the-code) |
| an input format | `InputFormat`, an importer in `infrastructure/`, `composition.rs` (ADR 0017) | same |
| a use case / command | `application/commands.rs`, `use_cases.rs`, `AppContext` | same |
| a CLI command or flag | `cli/src/args.rs`, `run.rs` | same |
| a GUI feature | `app/` (message, state, transition, tests), `view/`, `effects.rs` if it needs I/O; a new tool also gets a `tools.rs` entry | same |

## 9. Trade-offs

| Decision | Benefit | Cost |
|---|---|---|
| `serde_json::Value` as the domain model (ADR 0006) | mature, fast, exact numbers and order via features | domain depends on one external crate; ~11–13× memory per input byte |
| ports only where substituted (ADR 0003) | real test seams without a DI framework | `AppContext` uses `Box<dyn …>` (negligible cost) |
| one `DomainError` for all layers (ADR 0005) | one stable category → exit-code mapping for both UIs | the domain enum carries I/O variants |
| hand-written XML/CSV/YAML emitters (ADR 0004) | exact, documented mapping; no archived dependencies | we own the escaping rules, so tests must stay exhaustive |
| layer rules checked by source scan (ADR 0008) | catches outward imports cheaply | text-based within the crate; crate rules use real metadata |
| crates kept in `crates/` (ADR 0001) | no churn in packaging, CI, scripts | the reference layout's `docs/testing/` etc. directories were not created |
