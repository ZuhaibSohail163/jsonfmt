//! Executes the side effects requested by `App::update` (Task 1031).
//! Blocking work (parsing, conversion, file I/O) always runs on a worker
//! thread via `worker::off_thread`; dialogs and the clipboard use iced/rfd tasks.

use std::sync::Arc;

use crate::app::{App, Effect, Loaded, Message, PreferenceWrite, TaskError, UpdateFailure};
use crate::worker;
use iced::{Task, window};
use jsonfmt_core::domain::update::{RELEASE_PAGE_PREFIX, UPDATE_GUIDE};
use jsonfmt_core::infrastructure::fs::{read_input_file, write_output_file};
use jsonfmt_core::infrastructure::update::{current_platform, detect_installation};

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
            indent,
        } => {
            let ctx = app.ctx.clone();
            Task::perform(
                worker::off_thread(move || {
                    worker::compare(&ctx, &left, &right, &right_name, indent)
                }),
                move |result| Message::CompareFinished {
                    id,
                    result: settle(result, "comparison").map(Arc::new),
                },
            )
        }
        Effect::PatchDialog => Task::perform(
            rfd::AsyncFileDialog::new()
                .set_title("Apply patch file")
                .add_filter("JSON", &["json", "txt"])
                .add_filter("All files", &["*"])
                .pick_file(),
            |handle| Message::ComparePicked(handle.map(|h| h.path().to_path_buf())),
        ),
        Effect::Patch {
            id,
            document,
            patch,
            patch_name,
            kind,
            format,
        } => {
            let ctx = app.ctx.clone();
            Task::perform(
                worker::off_thread(move || {
                    worker::patch(&ctx, &document, &patch, &patch_name, kind, format)
                }),
                move |result| Message::JobFinished {
                    id,
                    result: settle(result, "patch").map(Arc::new),
                },
            )
        }
        Effect::Redact { id, options, input } => {
            let ctx = app.ctx.clone();
            Task::perform(
                worker::off_thread(move || worker::redact(&ctx, options, input)),
                move |result| Message::JobFinished {
                    id,
                    result: settle(result, "redaction").map(Arc::new),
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
                .add_filter("JSON Lines", &["jsonl", "ndjson"])
                .add_filter("CSV", &["csv"])
                .add_filter("YAML", &["yaml", "yml"])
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
        // The only network access of the desktop app, and only after the
        // user chose "Check for updates" (ADR 0012).
        Effect::CheckForUpdates { id, channel } => Task::perform(
            worker::off_thread(move || {
                jsonfmt_core::update_checker(channel)
                    .report(detect_installation(), current_platform())
            }),
            move |outcome| Message::UpdateChecked {
                id,
                result: match outcome {
                    Some(Ok(report)) => Ok(Arc::new(report)),
                    Some(Err(e)) => Err(UpdateFailure::Check(e)),
                    None => Err(UpdateFailure::Crashed),
                },
            },
        ),
        Effect::OpenLink(url) => Task::perform(
            worker::off_thread(move || open_in_browser(&url)),
            |outcome| {
                Message::UpdateLinkOpened(
                    outcome.unwrap_or_else(|| Err("internal error while opening the link".into())),
                )
            },
        ),
        Effect::CopyToClipboard(text) => iced::clipboard::write(text.as_ref().clone()),
        Effect::ReadClipboard => iced::clipboard::read().map(Message::Pasted),
        Effect::CloseWindow(id) => window::close(id).chain(iced::exit()),
        // The last preference change is written before the window closes; a failed save
        // cannot be reported any more and leaves the previous file (atomic replacement).
        Effect::SaveThenClose(write, id) => {
            Task::perform(worker::off_thread(move || save_preferences(&write)), |_| ())
                .discard()
                .chain(window::close(id))
                .chain(iced::exit())
        }
        Effect::PreferencesTimer(delay) => Task::perform(
            worker::off_thread(move || std::thread::sleep(delay)),
            |_| Message::PreferencesDue,
        ),
        Effect::SavePreferences(write) => {
            let generation = write.generation;
            Task::perform(
                worker::off_thread(move || save_preferences(&write)),
                move |outcome| Message::PreferencesSaved {
                    generation,
                    result: settle(outcome, "save settings"),
                },
            )
        }
        Effect::Batch(effects) => Task::batch(effects.into_iter().map(|e| run_effect(app, e))),
        Effect::FocusSearch => iced::widget::operation::focus(crate::app::SEARCH_INPUT),
        Effect::FocusFind => iced::widget::operation::focus(crate::app::FIND_INPUT),
        Effect::RequestClose => {
            window::latest().and_then(|id| Task::done(Message::CloseRequested(id)))
        }
    }
}

/// Accepts only links to this repository's releases, as one plain token.
fn checked_link(url: &str) -> Result<&str, String> {
    let plain = url
        .chars()
        .all(|c| c.is_ascii_graphic() && !matches!(c, '"' | '\'' | '<' | '>' | '`' | '\\'));
    if (url.starts_with(RELEASE_PAGE_PREFIX) || url == UPDATE_GUIDE) && url.len() < 512 && plain {
        Ok(url)
    } else {
        Err("refusing to open an unexpected address".into())
    }
}

/// Hands a release link to the system's default web browser. The link is
/// passed as a single argument (no shell), and nothing is downloaded or run
/// by the app itself.
fn open_in_browser(url: &str) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let url = checked_link(url)?;
    #[cfg(target_os = "windows")]
    let mut command = {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let mut c = Command::new(format!(r"{root}\System32\rundll32.exe"));
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut c = Command::new("/usr/bin/open");
        c.arg(url);
        c
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("could not start the web browser ({e})"))
}

/// Writes the preferences through the save gate (never over a newer save).
fn save_preferences(write: &PreferenceWrite) -> Result<bool, jsonfmt_core::DomainError> {
    write
        .gate
        .save(&write.path, write.generation, &write.contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_release_links_are_opened() {
        let ok = "https://github.com/ZuhaibSohail163/jsonfmt/releases/download/v0.3.0/jsonfmt-cli-0.3.0-linux-x64.tar.gz";
        assert_eq!(checked_link(ok), Ok(ok));
        // The installation guide is the one address outside the releases that may be opened.
        assert_eq!(checked_link(UPDATE_GUIDE), Ok(UPDATE_GUIDE));
        let near_guide = format!("{UPDATE_GUIDE}x");
        for bad in [
            "https://evil.example/jsonfmt/releases/",
            "http://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v1.0.0",
            "https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v1 & calc",
            "https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/\"x\"",
            "https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/a\\b",
            "file:///etc/passwd",
            "https://github.com/ZuhaibSohail163/jsonfmt/blob/main/README.md",
            near_guide.as_str(),
            "",
        ] {
            assert!(checked_link(bad).is_err(), "{bad}");
            assert!(open_in_browser(bad).is_err(), "{bad}");
        }
    }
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
