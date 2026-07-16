# Architecture — jsonfmt (Rust + iced)

Clean architecture modeled on the Legalfix pattern: **domain → service layer → adapters → entrypoint (iced app)**, with command/handler separation and dependency injection. Dependencies point inward only. The whole project is a cargo workspace with two crates so the UI can never leak into business logic:

```
jsonfmt-gui (iced)  ──depends on──▶  jsonfmt-core
                                     (domain + service_layer + adapters)
```

```
┌────────────────────────────────────────────────────────┐
│  ENTRYPOINT   jsonfmt-gui: iced update()/view(), clap   │
│  ┌──────────────────────────────────────────────────┐  │
│  │  SERVICE LAYER   dispatcher + handlers            │  │
│  │  ┌────────────────────────────────────────────┐  │  │
│  │  │  DOMAIN   entities, commands, errors        │  │  │
│  │  │  (pure — zero infrastructure deps)          │  │  │
│  │  └────────────────────────────────────────────┘  │  │
│  │        ▲ traits (ports) implemented by ▼          │  │
│  └──────────────────────────────────────────────────┘  │
│  ADAPTERS   serde_json, quick-xml, csv                  │
└────────────────────────────────────────────────────────┘
```

## 1. Domain Layer — `jsonfmt-core/src/domain/`

Pure business types. No iced, no I/O.

```rust
// entities.rs
pub struct JsonDocument { pub raw: String, pub parsed: Option<JsonValue> }
pub enum OutputFormat { Json, Xml, Csv, Yaml }
pub struct FormatOptions { pub indent: IndentStyle, pub sort_keys: bool }

// commands.rs — every user intent is a command struct (Legalfix-style)
pub struct FormatJson  { pub input: String, pub options: FormatOptions }
pub struct MinifyJson  { pub input: String }
pub struct ConvertJson { pub input: String, pub target: OutputFormat, pub options: ConvertOptions }
pub struct ValidateJson{ pub input: String }

// errors.rs — structured, never bare strings
pub enum DomainError {
    ParseError { line: usize, column: usize, message: String },
    UnsupportedConversion { reason: String },
    EmptyInput,
}
```

## 2. Service Layer — `jsonfmt-core/src/service_layer/`

**Handlers** (one per command, same checklist as Legalfix: validate → execute via ports → typed result):
```rust
pub fn handle_format_json(cmd: FormatJson, parser: &dyn JsonParser)
    -> Result<FormattedOutput, DomainError>
{
    if cmd.input.trim().is_empty() { return Err(DomainError::EmptyInput); }
    let value = parser.parse(&cmd.input)?;
    Ok(parser.serialize_pretty(&value, &cmd.options))
}
```

**Ports** — the `AbstractRepository` equivalent:
```rust
pub trait JsonParser {
    fn parse(&self, raw: &str) -> Result<JsonValue, DomainError>;
    fn serialize_pretty(&self, v: &JsonValue, opts: &FormatOptions) -> FormattedOutput;
    fn serialize_compact(&self, v: &JsonValue) -> FormattedOutput;
}
pub trait FormatConverter {
    fn target(&self) -> OutputFormat;
    fn convert(&self, v: &JsonValue, opts: &ConvertOptions) -> Result<String, DomainError>;
}
```

**Dispatcher / AppContext** — the composition root. Builds real adapters once, maps each command type to its handler. The GUI never calls handlers directly; it dispatches commands, so wiring lives in one place.

## 3. Adapters — `jsonfmt-core/src/adapters/`

| Adapter | Implements | Crate |
|---|---|---|
| `SerdeJsonParser` | `JsonParser` | `serde_json` |
| `XmlConverter` | `FormatConverter` | `quick-xml` |
| `CsvConverter` | `FormatConverter` | `csv` — flattens arrays of objects; returns `UnsupportedConversion` for non-tabular shapes |
| `YamlConverter` | `FormatConverter` | `serde_yaml` |

Adding a format = one adapter + one registration line in `AppContext`.

## 4. Entrypoint — `jsonfmt-gui/` (iced)

iced follows the **Elm architecture**, which maps directly onto our command pattern:

```rust
// state.rs
pub struct App {
    input: text_editor::Content,
    output: String,
    error: Option<DomainError>,
    target_format: OutputFormat,
    options: FormatOptions,
    ctx: AppContext,             // injected once at startup
}

pub enum Message {
    InputChanged(text_editor::Action),
    FormatPressed,
    MinifyPressed,
    ConvertPressed,
    TargetFormatSelected(OutputFormat),
    IndentSelected(IndentStyle),
    CopyOutput,
    OpenFile, FileOpened(Result<String, io::Error>),
    SaveOutput,
}

// update.rs — a Message becomes a domain command dispatch. PURE and testable.
pub fn update(app: &mut App, msg: Message) -> Task<Message> {
    match msg {
        Message::FormatPressed => {
            match app.ctx.dispatch(FormatJson {
                input: app.input.text(),
                options: app.options.clone(),
            }) {
                Ok(out) => { app.output = out.text; app.error = None; }
                Err(e)  => { app.error = Some(e); }
            }
            Task::none()
        }
        // ...
    }
}
```

`view.rs` builds widgets only: a `pane_grid`/`row` with a `text_editor` input pane, output pane, toolbar (`button`s + `pick_list`), and an error banner container when `app.error` is set. **No business logic in view or update — update only translates Messages into command dispatches.**

`main.rs` parses argv with `clap` (`jsonfmt file.json` pre-loads the file) and starts the iced application with the `AppContext` built once.

## 5. Testing Strategy

| Level | Location | What it covers |
|---|---|---|
| Domain unit tests | `domain/` `#[cfg(test)]` | Entities, options, error types |
| Handler tests | `service_layer/handlers/` | Each handler against **fake ports** (`FakeJsonParser`) — mirrors Legalfix's fake-repository pattern |
| Adapter tests | `adapters/` | Real serde/quick-xml/csv: unicode, huge numbers, deep nesting, CSV-incompatible shapes |
| Integration | `jsonfmt-core/tests/` | Dispatch every command through the real `AppContext` |
| UI logic tests | `jsonfmt-gui/src/update.rs` | Because Elm architecture keeps `update()` pure, feed it Messages and assert on state — **no rendering or browser needed** |

Everything runs with a single `cargo test --workspace`.

## 6. Dependency Rules (enforced in review)

1. `domain/` imports nothing from other layers.
2. `service_layer/` imports `domain` only (+ its own port traits).
3. `adapters/` imports `domain` + ports; never other adapters.
4. `jsonfmt-core` has **zero** iced/GUI dependencies (the crate boundary enforces this at compile time).
5. `view()` renders state; `update()` dispatches commands; neither contains formatting/conversion logic.
