//! `jsonfmt-gui`: the JSON Formatter desktop application (iced).
//!
//! Usage: `jsonfmt-gui [FILE]`. The optional FILE is opened in the window
//! (Task 1041). This binary always opens a window; it never runs headless
//! operations. Those belong to the separate `jsonfmt` CLI.

// Release builds on Windows are GUI-subsystem programs (no console window).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod shortcuts;
mod view;
mod worker;

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use iced::{Size, Subscription, Task, keyboard, window};
use jsonfmt_core::adapters::fs::{read_input_file, write_output_file};
use jsonfmt_core::{AppContext, DomainError, IoOperation};

use app::{App, Effect, Loaded, Message};

const CLI_SUBCOMMANDS: [&str; 4] = ["format", "minify", "validate", "convert"];

#[derive(Debug, PartialEq, Eq)]
enum Launch {
    Window { file: Option<PathBuf> },
    PrintAndExit { text: String, code: i32 },
}

fn parse_args(args: impl IntoIterator<Item = OsString>) -> Launch {
    let args: Vec<OsString> = args.into_iter().collect();
    let shortcuts: String = shortcuts::TABLE
        .iter()
        .map(|(keys, action)| format!("\n  {keys:<18} {action}"))
        .collect();
    let usage = format!(
        "JSON Formatter {} (desktop)\n\nUsage: jsonfmt-gui [FILE]\n\n\
         Opens the desktop window, optionally with FILE loaded.\n\
         For scripting and pipelines use the headless `jsonfmt` command (see `jsonfmt --help`).\n\n\
         Keyboard shortcuts:{shortcuts}",
        env!("CARGO_PKG_VERSION")
    );
    match args.as_slice() {
        [] => Launch::Window { file: None },
        [flag] if flag == "--help" || flag == "-h" => Launch::PrintAndExit {
            text: usage,
            code: 0,
        },
        [flag] if flag == "--version" || flag == "-V" => Launch::PrintAndExit {
            text: format!("jsonfmt-gui {}", env!("CARGO_PKG_VERSION")),
            code: 0,
        },
        [first, ..]
            if CLI_SUBCOMMANDS.iter().any(|c| first == *c) && !PathBuf::from(first).exists() =>
        {
            Launch::PrintAndExit {
                text: format!(
                    "jsonfmt-gui is the desktop app and does not run '{}'. Use the headless CLI instead:\n  jsonfmt {} ...",
                    first.to_string_lossy(),
                    first.to_string_lossy()
                ),
                code: 2,
            }
        }
        [file] if !file.to_string_lossy().starts_with('-') || PathBuf::from(file).exists() => {
            Launch::Window {
                file: Some(PathBuf::from(file)),
            }
        }
        _ => Launch::PrintAndExit {
            text: format!("error: unexpected arguments\n\n{usage}"),
            code: 2,
        },
    }
}

fn main() -> iced::Result {
    let file = match parse_args(std::env::args_os().skip(1)) {
        Launch::Window { file } => file,
        Launch::PrintAndExit { text, code } => {
            if code == 0 {
                #[allow(clippy::print_stdout)]
                {
                    println!("{text}");
                }
            } else {
                eprintln!("{text}");
            }
            std::process::exit(code);
        }
    };

    iced::application(move || boot(file.clone()), update, view::view)
        .title(App::title)
        .theme(|app: &App| app.theme.theme())
        .subscription(subscription)
        .exit_on_close_request(false)
        .window(window::Settings {
            size: Size::new(1100.0, 720.0),
            min_size: Some(Size::new(480.0, 360.0)),
            icon: window_icon(),
            ..window::Settings::default()
        })
        .run()
}

fn window_icon() -> Option<window::Icon> {
    // Raw 64x64 RGBA generated alongside the PNG/ICO/ICNS set (assets/icons).
    window::icon::from_rgba(
        include_bytes!("../../../assets/icons/icon-64.rgba").to_vec(),
        64,
        64,
    )
    .ok()
}

fn boot(file: Option<PathBuf>) -> (App, Task<Message>) {
    let mut app = App::new(AppContext::new());
    let task = match file {
        Some(path) => {
            let effect = app.update(Message::OpenPicked(Some(path)));
            run_effect(&app, effect)
        }
        None => Task::none(),
    };
    (app, task)
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    let effect = app.update(message);
    run_effect(app, effect)
}

fn subscription(_app: &App) -> Subscription<Message> {
    Subscription::batch([
        keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. } => {
                Some(Message::KeyPressed(key, modifiers))
            }
            _ => None,
        }),
        window::close_requests().map(Message::CloseRequested),
    ])
}

fn crashed(what: &str) -> DomainError {
    DomainError::Io {
        operation: IoOperation::Read,
        path: None,
        kind: std::io::ErrorKind::Other,
        message: format!("internal error: the background {what} task stopped unexpectedly"),
    }
}

/// Executes the side effect `update` asked for. Blocking work (parsing,
/// conversion, file I/O) always runs on a worker thread.
fn run_effect(app: &App, effect: Effect) -> Task<Message> {
    match effect {
        Effect::None => Task::none(),
        Effect::Process {
            id,
            op,
            settings,
            input,
        } => {
            let ctx = app.ctx.clone();
            Task::perform(
                worker::off_thread(move || worker::run(&ctx, op, settings, input)),
                move |result| Message::JobFinished {
                    id,
                    result: match result {
                        Some(r) => r.map(Arc::new),
                        None => Err(crashed("processing")),
                    },
                },
            )
        }
        Effect::OpenDialog => Task::perform(
            rfd::AsyncFileDialog::new()
                .set_title("Open JSON file")
                .add_filter("JSON", &["json", "geojson", "jsonc", "txt"])
                .add_filter("All files", &["*"])
                .pick_file(),
            |handle| Message::OpenPicked(handle.map(|h| h.path().to_path_buf())),
        ),
        Effect::ReadFile(path) => {
            let limits = *app.ctx.limits();
            Task::perform(
                worker::off_thread(move || {
                    read_input_file(&path, &limits).map(|text| Loaded {
                        path,
                        text: Arc::new(text),
                    })
                }),
                |result| Message::FileLoaded(result.unwrap_or_else(|| Err(crashed("file read")))),
            )
        }
        Effect::SaveDialog { suggested_name } => Task::perform(
            rfd::AsyncFileDialog::new()
                .set_title("Save output")
                .set_file_name(suggested_name)
                .save_file(),
            |handle| Message::SavePicked(handle.map(|h| h.path().to_path_buf())),
        ),
        Effect::WriteFile {
            path,
            contents,
            overwrite,
        } => {
            let target = path.clone();
            Task::perform(
                worker::off_thread(move || {
                    write_output_file(&target, contents.as_bytes(), overwrite)
                }),
                move |result| Message::Saved {
                    path: path.clone(),
                    result: result.unwrap_or_else(|| Err(crashed("save"))),
                },
            )
        }
        Effect::CopyToClipboard(text) => iced::clipboard::write(text.as_ref().clone()),
        Effect::ReadClipboard => iced::clipboard::read().map(Message::Pasted),
        Effect::CloseWindow(id) => window::close(id).chain(iced::exit()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Launch {
        parse_args(list.iter().map(OsString::from))
    }

    #[test]
    fn gui_arguments() {
        assert_eq!(args(&[]), Launch::Window { file: None });
        assert_eq!(
            args(&["data.json"]),
            Launch::Window {
                file: Some("data.json".into())
            }
        );
        assert!(matches!(
            args(&["--version"]),
            Launch::PrintAndExit { code: 0, .. }
        ));
        assert!(matches!(
            args(&["--help"]),
            Launch::PrintAndExit { code: 0, .. }
        ));
        assert!(matches!(
            args(&["a.json", "b.json"]),
            Launch::PrintAndExit { code: 2, .. }
        ));
        assert!(matches!(
            args(&["--bogus"]),
            Launch::PrintAndExit { code: 2, .. }
        ));
    }

    #[test]
    fn gui_never_silently_runs_cli_commands() {
        match args(&["format", "x.json"]) {
            Launch::PrintAndExit { code: 2, text } => assert!(text.contains("jsonfmt format")),
            other => panic!("{other:?}"),
        }
    }
}
