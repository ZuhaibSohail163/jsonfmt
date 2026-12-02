//! Executes the side effects requested by `App::update` (Task 1031).
//! Blocking work (parsing, conversion, file I/O) always runs on a worker
//! thread via `worker::off_thread`; dialogs and the clipboard use iced/rfd tasks.

use std::sync::Arc;

use iced::{Task, window};
use jsonfmt_core::infrastructure::fs::{read_input_file, write_output_file};
use jsonfmt_core::{DomainError, IoOperation};

use crate::app::{App, Effect, Loaded, Message};
use crate::worker;

/// A worker thread that panicked. Reported through the normal error banner;
/// this cannot happen without a bug.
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
pub(crate) fn run_effect(app: &App, effect: Effect) -> Task<Message> {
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
