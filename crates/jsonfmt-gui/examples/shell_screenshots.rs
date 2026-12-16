//! Captures review screenshots of the real SyntaxDesk shell (development aid, not part of the
//! application). It compiles the application's own modules, drives `App` through scripted
//! states with **sample** JSON (never real user data), resizes the window for each state and
//! captures the window's own frame buffer (nothing else on the screen is read).
//!
//!   cargo run -p jsonfmt-gui --example shell_screenshots -- <output-dir> [--phase3 | --phase4 | --update]
//!
//! Without a flag it captures the Phase 2 shell views; `--phase3` every tool workspace;
//! `--phase4` Settings, custom indentation, reset, XML/YAML/TypeScript highlighting and About.
//! `--update` the update dialog (mocked release data, no network) in both themes; `--v030`
//! the v0.3.0 workspaces (JSON Lines, Repair, Patch, Redact, CSV/YAML import, generators,
//! Find and Replace).
//!
//! The PNGs are written uncompressed; recompress them losslessly with
//! `tools/icon-gen --compress-png` before keeping any (assets/design/README.md).

#![allow(dead_code, unused_imports)]

#[path = "../src/app/mod.rs"]
mod app;
#[path = "../src/effects.rs"]
mod effects;
#[path = "../src/highlight.rs"]
mod highlight;
#[path = "../src/preferences.rs"]
mod preferences;
#[path = "../src/shortcuts.rs"]
mod shortcuts;
#[path = "../src/theme/mod.rs"]
mod theme;
#[path = "../src/tools.rs"]
mod tools;
#[path = "../src/tree.rs"]
mod tree;
#[path = "../src/ui/mod.rs"]
mod ui;
#[path = "../src/view/mod.rs"]
mod view;
#[path = "../src/worker.rs"]
mod worker;

use std::path::PathBuf;
use std::sync::Arc;

use iced::{Element, Size, Subscription, Task, window};
use jsonfmt_core::{AppContext, IndentStyle};

use app::{App, Effect, MenuId, Message, ShellDialog, TaskError, ThemeChoice};
use tools::ToolId;
use worker::Operation;

const SAMPLE: &str = r#"{
  "name": "SyntaxDesk",
  "version": "1.0.0",
  "features": [
    {
      "name": "JSON Formatter",
      "enabled": true
    },
    {
      "name": "JSON Validator",
      "enabled": true
    }
  ]
}"#;

const MINIFIED: &str = r#"{"version":"1.0.0","name":"SyntaxDesk","tags":["format","inspect","transform"],"features":[{"name":"JSON Formatter","enabled":true,"shortcut":"Ctrl+Shift+F"},{"name":"JSON Validator","enabled":true,"shortcut":"Ctrl+Shift+L"}],"limits":{"maxDepth":512,"preview":null}}"#;

const INVALID: &str = r#"{
  "name": "SyntaxDesk",
  "features": [
    "format",
    "validate",,
    "convert"
  ]
}"#;

struct Step {
    name: &'static str,
    size: Size,
    setup: fn(&mut App),
}

/// Runs `message` and, for background work, the work itself (synchronously, through the same
/// worker functions `effects.rs` uses).
fn drive(app: &mut App, message: Message) {
    match app.update(message) {
        Effect::Process {
            id,
            op,
            settings,
            input,
        } => {
            let result = worker::run(&app.ctx, op, settings, input).map(Arc::new);
            app.update(Message::JobFinished {
                id,
                result: result.map_err(TaskError::from),
            });
        }
        Effect::Query {
            id,
            query,
            options,
            input,
        } => {
            let result = worker::run_query(&app.ctx, query, options, input).map(Arc::new);
            app.update(Message::JobFinished {
                id,
                result: result.map_err(TaskError::from),
            });
        }
        Effect::Compare {
            id,
            left,
            right,
            right_name,
            indent,
        } => {
            let result =
                worker::compare(&app.ctx, &left, &right, &right_name, indent).map(Arc::new);
            app.update(Message::CompareFinished { id, result });
        }
        Effect::Patch {
            id,
            document,
            patch,
            patch_name,
            kind,
            format,
        } => {
            let result = worker::patch(&app.ctx, &document, &patch, &patch_name, kind, format);
            app.update(Message::JobFinished {
                id,
                result: result.map(Arc::new),
            });
        }
        Effect::Redact { id, options, input } => {
            let result = worker::redact(&app.ctx, options, input).map(Arc::new);
            app.update(Message::JobFinished {
                id,
                result: result.map_err(TaskError::from),
            });
        }
        Effect::BuildTree { id, input } => {
            let result = worker::parse(&app.ctx, &input).map(Arc::new);
            app.update(Message::TreeBuilt {
                id,
                result: result.map_err(TaskError::from),
            });
        }
        _ => {}
    }
}

/// Expands the tree `levels` deep.
fn expand(app: &mut App, levels: usize) {
    for _ in 0..levels {
        let closed: Vec<_> = app
            .tree
            .as_ref()
            .map(|t| {
                t.rows()
                    .iter()
                    .filter(|r| {
                        matches!(
                            r.row,
                            tree::RowKind::Node {
                                expandable: true,
                                expanded: false
                            }
                        )
                    })
                    .map(|r| r.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        for id in closed {
            app.update(Message::TreeToggle(id));
        }
    }
}

fn fresh(app: &mut App, theme: ThemeChoice, input: &str) {
    *app = App::new(AppContext::new());
    app.update(Message::ThemeSelected(theme));
    app.update(Message::Pasted(Some(input.to_string())));
    // The sample arrives through the paste path; its "from the clipboard" status is not
    // what a user would see after opening a file.
    app.update(Message::DismissStatus);
}

const STEPS: [Step; 7] = [
    Step {
        name: "01-dark-sidebar-expanded",
        size: Size::new(1440.0, 900.0),
        setup: |a| {
            fresh(a, ThemeChoice::Dark, SAMPLE);
            drive(a, Message::Run(Operation::Format));
            a.update(Message::DismissStatus);
        },
    },
    Step {
        name: "02-light-sidebar-expanded",
        size: Size::new(1440.0, 900.0),
        setup: |a| {
            fresh(a, ThemeChoice::Light, SAMPLE);
            drive(a, Message::Run(Operation::Format));
            a.update(Message::DismissStatus);
        },
    },
    Step {
        name: "03-dark-sidebar-collapsed-yaml",
        size: Size::new(1280.0, 800.0),
        setup: |a| {
            fresh(a, ThemeChoice::Dark, SAMPLE);
            a.update(Message::ToggleSidebar);
            a.update(Message::SelectTool(ToolId::ToYaml));
            drive(a, Message::ConvertTo(jsonfmt_core::OutputFormat::Yaml));
        },
    },
    Step {
        name: "04-minimum-window-640x420",
        size: Size::new(640.0, 420.0),
        setup: |a| {
            fresh(a, ThemeChoice::Dark, SAMPLE);
            drive(a, Message::Run(Operation::Format));
        },
    },
    Step {
        name: "05-formatter-minified-to-formatted",
        size: Size::new(1440.0, 900.0),
        setup: |a| {
            fresh(a, ThemeChoice::Dark, MINIFIED);
            a.update(Message::IndentSelected(IndentStyle::Spaces(4)));
            a.update(Message::SortKeysToggled(true));
            drive(a, Message::Run(Operation::Format));
        },
    },
    Step {
        name: "06-validation-error",
        size: Size::new(1440.0, 900.0),
        setup: |a| {
            fresh(a, ThemeChoice::Light, INVALID);
            a.update(Message::SelectTool(ToolId::Validator));
            drive(a, Message::Run(Operation::Validate));
        },
    },
    Step {
        name: "07-convert-menu-open",
        size: Size::new(1280.0, 800.0),
        setup: |a| {
            // Phase 3: the Convert menu belongs to the Formatter toolbar (UI2).
            fresh(a, ThemeChoice::Dark, SAMPLE);
            a.update(Message::ToggleMenu(MenuId::Convert));
        },
    },
];

struct Shots {
    app: App,
    out: PathBuf,
    window: Option<window::Id>,
    step: usize,
    frames: u32,
    requested: bool,
}

#[derive(Debug, Clone)]
enum Msg {
    App(Message),
    Window(Option<window::Id>),
    Frame,
    Shot(window::Screenshot),
}

fn main() -> iced::Result {
    let out = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: shell_screenshots <dir>"),
    );
    std::fs::create_dir_all(&out).expect("output directory");
    iced::application(
        move || {
            (
                Shots {
                    app: App::new(AppContext::new()),
                    out: out.clone(),
                    window: None,
                    step: 0,
                    frames: 0,
                    requested: false,
                },
                window::latest().map(Msg::Window),
            )
        },
        update,
        view,
    )
    .title("SyntaxDesk screenshots")
    .theme(|s: &Shots| Some(s.app.iced_theme()))
    .font(ui::icons::FONT_BYTES)
    .default_font(theme::fonts::UI)
    .subscription(|s: &Shots| {
        // No ticks while a capture is pending: every update relayouts the editors, which
        // replaces the text buffers the last drawn frame refers to (iced keeps only weak
        // references), and the capture would show empty editors.
        let ticks = if s.requested {
            Subscription::none()
        } else {
            window::frames().map(|_| Msg::Frame)
        };
        Subscription::batch([
            ticks,
            window::resize_events().map(|(_, size)| Msg::App(Message::WindowResized(size))),
        ])
    })
    .window(window::Settings {
        size: steps()[0].size,
        min_size: Some(Size::new(320.0, 240.0)),
        ..window::Settings::default()
    })
    .run()
}

fn start(s: &mut Shots) -> Task<Msg> {
    let step = &steps()[s.step];
    (step.setup)(&mut s.app);
    s.app.update(Message::WindowResized(step.size));
    s.frames = 0;
    s.requested = false;
    match s.window {
        Some(id) => window::resize(id, step.size),
        None => Task::none(),
    }
}

fn update(s: &mut Shots, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::Window(id) => {
            s.window = id;
            start(s)
        }
        Msg::App(m) => {
            // Window events only; effects (dialogs, clipboard) are not run here.
            s.app.update(m);
            Task::none()
        }
        Msg::Frame => {
            s.frames += 1;
            match s.window {
                Some(id) if s.frames >= 20 && !s.requested => {
                    s.requested = true;
                    // Let the redraw that follows this update happen first, then capture it
                    // without another update in between.
                    Task::future(async {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                    })
                    .then(move |()| window::screenshot(id))
                    .map(Msg::Shot)
                }
                _ => Task::none(),
            }
        }
        Msg::Shot(shot) => {
            let path = s.out.join(format!("{}.png", steps()[s.step].name));
            let png = encode_png(shot.size.width, shot.size.height, &shot.rgba);
            match std::fs::write(&path, png) {
                Ok(()) => eprintln!(
                    "wrote {} ({}x{})",
                    path.display(),
                    shot.size.width,
                    shot.size.height
                ),
                Err(e) => eprintln!("{}: {e}", path.display()),
            }
            s.step += 1;
            if s.step == steps().len() {
                iced::exit()
            } else {
                start(s)
            }
        }
    }
}

fn view(s: &Shots) -> Element<'_, Msg> {
    view::view(&s.app).map(Msg::App)
}

// ---- a minimal PNG writer (stored deflate blocks; recompress before keeping) -------------

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let row = width as usize * 4;
    let mut raw = Vec::with_capacity(rgba.len() + height as usize);
    for y in 0..height as usize {
        raw.push(0);
        raw.extend_from_slice(&rgba[y * row..(y + 1) * row]);
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

const LINES: &str = "{\"event\": \"start\", \"id\": 1}\n{\"event\": \"stop\", \"id\": 2}\n{\"event\": \"start\", \"id\": 3}\n";
const LENIENT: &str =
    "{\n  // settings for the demo\n  name: 'SyntaxDesk',\n  tags: ['json', 'tools',],\n}\n";
const SECRETS: &str = r#"{
  "user": {"name": "Ada", "email": "ada@example.com", "password": "sample-only"},
  "api": {"token": "sample-token", "region": "eu"}
}"#;
const CSV_SAMPLE: &str = "id;name;active\n1;Ada;true\n2;Grace;false\n";
const YAML_SAMPLE: &str =
    "name: SyntaxDesk\nversion: 1.0.0\nfeatures:\n  - format\n  - validate\noffline: true\n";
const PATCH: &str = r#"[{"op": "replace", "path": "/version", "value": "1.1.0"}, {"op": "add", "path": "/offline", "value": true}]"#;

const V030: [Step; 12] = [
    Step {
        name: "v030-01-json-lines",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, LINES, ToolId::JsonLines);
            drive(
                a,
                Message::Run(Operation::Import(jsonfmt_core::InputFormat::JsonLines)),
            );
        },
    },
    Step {
        name: "v030-02-repair",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, LENIENT, ToolId::Repair);
            drive(a, Message::Run(Operation::Repair));
        },
    },
    Step {
        name: "v030-03-patch",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Patch);
            drive(a, Message::CompareClipboard(Some(PATCH.into())));
        },
    },
    Step {
        name: "v030-04-redact",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SECRETS, ToolId::Redact);
            a.update(Message::RedactKeysChanged("password, token".into()));
            a.update(Message::RedactPathChanged("$.user.email".into()));
            drive(a, Message::RunRedact);
        },
    },
    Step {
        name: "v030-05-csv-to-json",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, CSV_SAMPLE, ToolId::FromCsv);
            a.update(Message::CsvDelimiterSelected(
                jsonfmt_core::CsvDelimiter::Semicolon,
            ));
            a.update(Message::CsvTypesToggled(true));
            drive(
                a,
                Message::Run(Operation::Import(jsonfmt_core::InputFormat::Csv)),
            );
        },
    },
    Step {
        name: "v030-06-yaml-to-json",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Light, YAML_SAMPLE, ToolId::FromYaml);
            drive(
                a,
                Message::Run(Operation::Import(jsonfmt_core::InputFormat::Yaml)),
            );
        },
    },
    Step {
        name: "v030-07-csharp",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::ToCSharp);
            drive(a, Message::Run(Operation::Convert));
        },
    },
    Step {
        name: "v030-08-python",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::ToPython);
            drive(a, Message::Run(Operation::Convert));
        },
    },
    Step {
        name: "v030-09-rust",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::ToRust);
            drive(a, Message::Run(Operation::Convert));
        },
    },
    Step {
        name: "v030-10-find",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            a.update(Message::FindOpen(false));
            a.update(Message::FindQueryChanged("name".into()));
            a.update(Message::FindNext);
        },
    },
    Step {
        name: "v030-11-replace",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            a.update(Message::FindOpen(true));
            a.update(Message::FindQueryChanged("enabled".into()));
            a.update(Message::FindReplacementChanged("active".into()));
        },
    },
    Step {
        name: "v030-12-replace-all-confirm",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            a.update(Message::FindOpen(true));
            a.update(Message::FindQueryChanged("enabled".into()));
            a.update(Message::FindReplacementChanged("active".into()));
            a.update(Message::ReplaceAllRequested);
        },
    },
];

/// The step list chosen on the command line.
fn steps() -> &'static [Step] {
    if std::env::args().any(|a| a == "--update") {
        &UPDATE
    } else if std::env::args().any(|a| a == "--v030") {
        &V030
    } else if std::env::args().any(|a| a == "--phase4") {
        &PHASE4
    } else if std::env::args().any(|a| a == "--phase3") {
        &PHASE3
    } else {
        &STEPS
    }
}

/// Flat records for the converters (the CSV cell starting with `=` shows formula safety).
const TABLE: &str = r#"[
  {"id": 1, "name": "Ada Lovelace", "role": "admin", "total": "=SUM(B2:B9)"},
  {"id": 2, "name": "Grace Hopper", "role": "editor", "total": "42"},
  {"id": 3, "name": "Alan Turing", "role": "viewer", "total": "17"}
]"#;

const CHANGED: &str = r#"{
  "name": "SyntaxDesk",
  "version": "1.1.0",
  "features": [
    {
      "name": "JSON Formatter",
      "enabled": true
    },
    {
      "name": "JSON Diff",
      "enabled": true
    }
  ],
  "offline": true
}"#;

const WIDE: Size = Size::new(1440.0, 900.0);

fn tool(a: &mut App, theme: ThemeChoice, input: &str, id: ToolId) {
    fresh(a, theme, input);
    a.update(Message::SelectTool(id));
}

const PHASE3: [Step; 16] = [
    Step {
        name: "p3-01-formatter",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, MINIFIED, ToolId::Formatter);
            a.update(Message::SortKeysToggled(true));
            drive(a, Message::Run(Operation::Format));
            a.update(Message::QueryChanged("$.features[*].name".into()));
        },
    },
    Step {
        name: "p3-02-minify",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Minify);
            drive(a, Message::Run(Operation::Minify));
        },
    },
    Step {
        name: "p3-03-validator-valid",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Validator);
            drive(a, Message::Run(Operation::Validate));
        },
    },
    Step {
        name: "p3-04-validator-invalid",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, INVALID, ToolId::Validator);
            drive(a, Message::Run(Operation::Validate));
        },
    },
    Step {
        name: "p3-05-tree-viewer",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, MINIFIED, ToolId::TreeViewer);
            drive(a, Message::ShowTree);
            expand(a, 3);
        },
    },
    Step {
        name: "p3-06-jsonpath",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, MINIFIED, ToolId::JsonPath);
            a.update(Message::QueryChanged("$.features[?@.enabled].name".into()));
            a.update(Message::QueryPathsToggled(true));
            drive(a, Message::RunQuery);
        },
    },
    Step {
        name: "p3-07-diff",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Diff);
            drive(a, Message::CompareClipboard(Some(CHANGED.into())));
        },
    },
    Step {
        name: "p3-08-json-patch",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Diff);
            drive(a, Message::CompareClipboard(Some(CHANGED.into())));
            a.update(Message::DiffViewSelected(app::DiffView::Patch));
        },
    },
    Step {
        name: "p3-09-to-xml",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::ToXml);
            drive(a, Message::Run(Operation::Convert));
        },
    },
    Step {
        name: "p3-10-to-csv",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, TABLE, ToolId::ToCsv);
            drive(a, Message::Run(Operation::Convert));
        },
    },
    Step {
        name: "p3-11-to-yaml",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::ToYaml);
            drive(a, Message::Run(Operation::Convert));
        },
    },
    Step {
        name: "p3-12-to-typescript",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, MINIFIED, ToolId::ToTypeScript);
            drive(a, Message::Run(Operation::Convert));
        },
    },
    Step {
        name: "p3-13-json-schema",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::ToJsonSchema);
            drive(a, Message::Run(Operation::Convert));
        },
    },
    Step {
        name: "p3-14-light-formatter-1280",
        size: Size::new(1280.0, 800.0),
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            drive(a, Message::Run(Operation::Format));
        },
    },
    Step {
        name: "p3-15-narrow-640x420",
        size: Size::new(640.0, 420.0),
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            drive(a, Message::Run(Operation::Format));
            a.update(Message::ToggleMenu(MenuId::More));
        },
    },
    Step {
        name: "p3-16-overflow-1100",
        size: Size::new(1100.0, 760.0),
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            drive(a, Message::Run(Operation::Format));
            a.update(Message::ToggleMenu(MenuId::More));
        },
    },
];

/// A settings path for the screenshots: never the machine's real configuration folder.
fn remembered(a: &mut App) {
    let theme = a.theme;
    a.restore_preferences(
        Some(PathBuf::from(
            r"C:\Users\you\AppData\Roaming\SyntaxDesk\settings.toml",
        )),
        preferences::Loaded::default(),
    );
    // Keep the step's theme: the restored defaults would set System.
    a.update(Message::ThemeSelected(theme));
}

const XML_INPUT: &str = r#"{
  "catalog": {
    "@id": "c-1",
    "title": "Tools & utilities",
    "items": [
      {"name": "Formatter", "price": 0, "free": true},
      {"name": "Validator", "price": 0, "free": true}
    ],
    "notes": null
  }
}"#;

const PHASE4: [Step; 9] = [
    Step {
        name: "p4-01-settings-dark",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            remembered(a);
            drive(a, Message::Run(Operation::Format));
            a.update(Message::DismissStatus);
            a.update(Message::ShowDialog(ShellDialog::Settings));
        },
    },
    Step {
        name: "p4-02-settings-light",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            remembered(a);
            a.update(Message::CustomIndentChosen);
            a.update(Message::CustomIndentSelected(3));
            drive(a, Message::Run(Operation::Format));
            a.update(Message::DismissStatus);
            a.update(Message::ShowDialog(ShellDialog::Settings));
        },
    },
    Step {
        name: "p4-03-custom-indentation",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, MINIFIED, ToolId::Formatter);
            remembered(a);
            a.update(Message::CustomIndentChosen);
            a.update(Message::CustomIndentSelected(3));
            drive(a, Message::Run(Operation::Format));
            a.update(Message::DismissStatus);
        },
    },
    Step {
        name: "p4-04-reset-to-defaults",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            remembered(a);
            a.update(Message::CustomIndentChosen);
            a.update(Message::CustomIndentSelected(7));
            a.update(Message::SortKeysToggled(true));
            a.update(Message::ShowDialog(ShellDialog::Settings));
            // Reset returns to the default theme (System), which follows this machine.
            a.update(Message::ResetPreferences);
        },
    },
    Step {
        name: "p4-05-xml-highlighting-dark",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, XML_INPUT, ToolId::ToXml);
            drive(a, Message::Run(Operation::Convert));
            a.update(Message::DismissStatus);
        },
    },
    Step {
        name: "p4-06-yaml-highlighting-light",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Light, XML_INPUT, ToolId::ToYaml);
            drive(a, Message::Run(Operation::Convert));
            a.update(Message::DismissStatus);
        },
    },
    Step {
        name: "p4-07-typescript-highlighting-dark",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, XML_INPUT, ToolId::ToTypeScript);
            drive(a, Message::Run(Operation::Convert));
            a.update(Message::DismissStatus);
        },
    },
    Step {
        name: "p4-08-previous-operation-keeps-xml-colors",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Light, XML_INPUT, ToolId::ToXml);
            drive(a, Message::Run(Operation::Convert));
            a.update(Message::DismissStatus);
            a.update(Message::SelectTool(ToolId::ToYaml));
        },
    },
    Step {
        name: "p4-09-about",
        size: WIDE,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            a.update(Message::HelpSelected(app::HelpItem::About));
        },
    },
];

/// A mocked update check (no network): the newest release is `latest`, with a long
/// description that the dialog must not show, for a copy installed as `method` at `exe`.
fn mocked_update(
    a: &mut App,
    latest: &str,
    method: jsonfmt_core::domain::update::InstallMethod,
    exe: &str,
    os: &str,
) {
    use jsonfmt_core::domain::update::{
        Installation, Platform, RELEASE_DOWNLOAD_PREFIX, RELEASE_PAGE_PREFIX, Release,
        ReleaseAsset, ReleaseChannel, UpdateReport,
    };
    let mut r = Release::new(
        latest.parse().expect("sample version"),
        format!("{RELEASE_PAGE_PREFIX}tag/v{latest}"),
        false,
    );
    r.published = Some("2027-01-15T10:00:00Z".into());
    r.notes = "## A long changelog\n- that stays on GitHub\n".repeat(200);
    r.assets = [
        format!("jsonfmt-{latest}-win-x64-setup.exe"),
        format!("jsonfmt-{latest}-win-x64-portable.zip"),
        format!("jsonfmt-{latest}-linux-x64.deb"),
    ]
    .into_iter()
    .map(|name| ReleaseAsset {
        url: format!("{RELEASE_DOWNLOAD_PREFIX}v{latest}/{name}"),
        name,
        size: 6_700_000,
        sha256: None,
    })
    .collect();
    let report = UpdateReport::build(
        env!("CARGO_PKG_VERSION").parse().expect("package version"),
        ReleaseChannel::Stable,
        &[r],
        Installation {
            method,
            exe: exe.into(),
        },
        Platform::from_consts(os, "x86_64"),
    );
    a.update(Message::HelpSelected(app::HelpItem::CheckForUpdates));
    let id = a.update_dialog.as_ref().expect("dialog open").check_id;
    a.update(Message::UpdateChecked {
        id,
        result: Ok(Arc::new(report)),
    });
}

fn mocked_failure(a: &mut App) {
    a.update(Message::HelpSelected(app::HelpItem::CheckForUpdates));
    let id = a.update_dialog.as_ref().expect("dialog open").check_id;
    a.update(Message::UpdateChecked {
        id,
        result: Err(app::UpdateFailure::Check(
            jsonfmt_core::domain::update::UpdateCheckError::Offline(
                "the network is unreachable".into(),
            ),
        )),
    });
}

const SAMPLE_INSTALL: &str = r"C:\Users\sample\AppData\Local\SyntaxDesk\jsonfmt-gui.exe";
const NEWER: &str = "0.3.0";
const MEDIUM: Size = Size::new(1280.0, 800.0);

/// `--update`: the update dialog's states in both themes, with mocked release data.
const UPDATE: [Step; 12] = [
    Step {
        name: "u-01-available-dark",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                NEWER,
                jsonfmt_core::domain::update::InstallMethod::WindowsInstaller,
                SAMPLE_INSTALL,
                "windows",
            );
        },
    },
    Step {
        name: "u-02-available-light",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                NEWER,
                jsonfmt_core::domain::update::InstallMethod::WindowsInstaller,
                SAMPLE_INSTALL,
                "windows",
            );
        },
    },
    Step {
        name: "u-03-up-to-date-dark",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                env!("CARGO_PKG_VERSION"),
                jsonfmt_core::domain::update::InstallMethod::WindowsInstaller,
                SAMPLE_INSTALL,
                "windows",
            );
        },
    },
    Step {
        name: "u-04-up-to-date-light",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                env!("CARGO_PKG_VERSION"),
                jsonfmt_core::domain::update::InstallMethod::WindowsInstaller,
                SAMPLE_INSTALL,
                "windows",
            );
        },
    },
    Step {
        name: "u-05-instructions-windows-dark",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                NEWER,
                jsonfmt_core::domain::update::InstallMethod::WindowsInstaller,
                SAMPLE_INSTALL,
                "windows",
            );
            a.update(Message::UpdateInstructions(true));
        },
    },
    Step {
        name: "u-06-instructions-windows-light",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                NEWER,
                jsonfmt_core::domain::update::InstallMethod::WindowsInstaller,
                SAMPLE_INSTALL,
                "windows",
            );
            a.update(Message::UpdateInstructions(true));
        },
    },
    Step {
        name: "u-07-failure-dark",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            mocked_failure(a);
        },
    },
    Step {
        name: "u-08-failure-light",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            mocked_failure(a);
        },
    },
    Step {
        name: "u-09-instructions-deb-dark",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                NEWER,
                jsonfmt_core::domain::update::InstallMethod::LinuxDeb,
                "/usr/bin/jsonfmt-gui",
                "linux",
            );
            a.update(Message::UpdateInstructions(true));
        },
    },
    Step {
        name: "u-10-instructions-portable-light",
        size: MEDIUM,
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                NEWER,
                jsonfmt_core::domain::update::InstallMethod::WindowsPortable,
                r"D:\Tools\SyntaxDesk\jsonfmt-gui.exe",
                "windows",
            );
            a.update(Message::UpdateInstructions(true));
        },
    },
    Step {
        name: "u-11-available-640x420",
        size: Size::new(640.0, 420.0),
        setup: |a| {
            tool(a, ThemeChoice::Dark, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                NEWER,
                jsonfmt_core::domain::update::InstallMethod::WindowsInstaller,
                SAMPLE_INSTALL,
                "windows",
            );
        },
    },
    Step {
        name: "u-12-instructions-640x420",
        size: Size::new(640.0, 420.0),
        setup: |a| {
            tool(a, ThemeChoice::Light, SAMPLE, ToolId::Formatter);
            mocked_update(
                a,
                NEWER,
                jsonfmt_core::domain::update::InstallMethod::WindowsPortable,
                r"D:\Tools\SyntaxDesk\jsonfmt-gui.exe",
                "windows",
            );
            a.update(Message::UpdateInstructions(true));
        },
    },
];
