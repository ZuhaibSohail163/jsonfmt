//! Executes the side effects requested by `App::update` (Task 1031).
//! Blocking work (parsing, conversion, file I/O) always runs on a worker
//! thread via `worker::off_thread`; dialogs and the clipboard use iced/rfd tasks.

use std::sync::Arc;

use crate::app::{App, Effect, Loaded, Message, TaskError};
use crate::worker;
use iced::{Task, window};
use jsonfmt_core::infrastructure::fs::{read_input_file, write_output_file};

/// Turns a worker's outcome into a message result (ADR 0010, Task 1100).
/// `None` means the worker thread stopped without sending a result, which
/// only a panic (a bug) can cause; it is reported as [`TaskError::Crashed`]
/// instead of being disguised as an engine or I/O error. Engine errors pass
/// through unchanged, so their category and wording stay exactly as before.
pub(crate) fn settle<T, E: Into<TaskError>>(
    outcome: Option<Result<T, E>>,
    task: &'static str,
) -> Result<T, TaskError> {
    match outcome {
        Some(result) => result.map_err(Into::into),
        None => Err(TaskError::Crashed(task)),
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
                    result: settle(result, "processing").map(Arc::new),
                },
            )
        }
        Effect::Query {
            id,
            query,
            options,
            input,
        } => {
            let ctx = app.ctx.clone();
            Task::perform(
                worker::off_thread(move || worker::run_query(&ctx, query, options, input)),
                move |result| Message::JobFinished {
                    id,
                    result: settle(result, "query").map(Arc::new),
                },
            )
        }
        Effect::BuildTree { id, input } => {
            let ctx = app.ctx.clone();
            Task::perform(
                worker::off_thread(move || worker::parse(&ctx, &input)),
                move |result| Message::TreeBuilt {
                    id,
                    result: settle(result, "tree view").map(Arc::new),
                },
            )
        }
        Effect::Compare {
            id,
            left,
            right,
            right_name,
        } => {
            let ctx = app.ctx.clone();
            Task::perform(
                worker::off_thread(move || worker::compare(&ctx, &left, &right, &right_name)),
                move |result| Message::CompareFinished {
                    id,
                    result: settle(result, "comparison").map(Arc::new),
                },
            )
        }
        Effect::CompareDialog => Task::perform(
            rfd::AsyncFileDialog::new()
                .set_title("Compare with JSON file")
                .add_filter("JSON", &["json", "geojson", "jsonc", "txt"])
                .add_filter("All files", &["*"])
                .pick_file(),
            |handle| Message::ComparePicked(handle.map(|h| h.path().to_path_buf())),
        ),
        Effect::ReadCompareFile(path) => {
            let limits = *app.ctx.limits();
            Task::perform(
                worker::off_thread(move || {
                    read_input_file(&path, &limits).map(|text| Loaded {
                        path,
                        text: Arc::new(text),
                    })
                }),
                |result| Message::CompareFileLoaded(settle(result, "file read")),
            )
        }
        Effect::ReadClipboardForCompare => iced::clipboard::read().map(Message::CompareClipboard),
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
                |result| Message::FileLoaded(settle(result, "file read")),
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
                    result: settle(result, "save"),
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
    use jsonfmt_core::{DomainError, ErrorCategory};

    /// Regression test for Task 1100: a crashed worker used to be reported as
    /// `DomainError::Io` (category "I/O error"). It is now a distinct task
    /// error, and real engine errors are untouched.
    #[test]
    fn crashed_workers_are_not_reported_as_io_errors() {
        let crashed = settle::<(), DomainError>(None, "save").unwrap_err();
        assert_eq!(crashed, TaskError::Crashed("save"));
        assert!(crashed.domain().is_none(), "no domain category for a bug");
        let text = crashed.to_string();
        assert!(
            text.starts_with("internal error: the background save task stopped"),
            "{text}"
        );
        assert!(!text.contains("could not"), "{text}");

        let engine = settle::<(), DomainError>(Some(Err(DomainError::EmptyInput)), "processing")
            .unwrap_err();
        assert_eq!(engine, TaskError::Domain(DomainError::EmptyInput));
        assert_eq!(
            engine.domain().map(DomainError::category),
            Some(ErrorCategory::InvalidInput)
        );
        assert_eq!(engine.to_string(), DomainError::EmptyInput.to_string());
        assert_eq!(settle::<u8, DomainError>(Some(Ok(7)), "x"), Ok(7));
    }

    /// End to end with a real panicking worker thread: `off_thread` yields
    /// `None`, which `settle` reports as a crash.
    #[test]
    fn a_panicking_worker_thread_becomes_a_crash_report() {
        let outcome =
            iced::futures::executor::block_on(worker::off_thread(|| -> Result<u8, DomainError> {
                panic!("simulated worker bug")
            }));
        assert_eq!(outcome, None);
        assert_eq!(
            settle(outcome, "processing"),
            Err(TaskError::Crashed("processing"))
        );
    }
}
