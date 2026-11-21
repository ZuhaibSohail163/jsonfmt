//! State-transition tests for `App::update` (Tasks 1039, 1073, 1074).
//! Each test feeds messages and asserts on state and on the emitted
//! `Effect`, which is what `main.rs` turns into an iced task. No window or
//! renderer is needed.

use super::*;
use crate::worker;
use jsonfmt_core::{ValidationReport, ValueKind};

fn app() -> App {
    App::new(AppContext::new())
}

fn type_text(app: &mut App, s: &str) {
    app.update(Message::InputAction(Action::Edit(Edit::Paste(Arc::new(
        s.to_string(),
    )))));
}

fn expect_process(effect: Effect) -> (u64, Operation, Settings, String) {
    match effect {
        Effect::Process {
            id,
            op,
            settings,
            input,
        } => (id, op, settings, input),
        other => panic!("expected Process, got {other:?}"),
    }
}

/// Runs the effect the way main.rs would, synchronously.
fn complete(app: &mut App, effect: Effect) {
    let (id, op, settings, input) = expect_process(effect);
    let result = worker::run(&app.ctx, op, settings, input).map(Arc::new);
    app.update(Message::JobFinished { id, result });
}

fn status(app: &App) -> (StatusLevel, String) {
    let s = app.status.clone().expect("status set");
    (s.level, s.text)
}

// --- input and running operations ------------------------------------------

#[test]
fn typing_marks_dirty_and_bumps_revision_only_for_edits() {
    let mut a = app();
    assert!(a.input_is_empty() && !a.input_dirty);
    type_text(&mut a, "[1]");
    assert!(a.input_dirty);
    assert_eq!(a.input_revision, 1);
    a.update(Message::InputAction(Action::SelectAll));
    assert_eq!(a.input_revision, 1, "selection is not an edit");
    assert!(a.title().starts_with("Untitled •"));
}

#[test]
fn run_on_empty_input_explains_instead_of_processing() {
    let mut a = app();
    for op in [
        Operation::Format,
        Operation::Minify,
        Operation::Validate,
        Operation::Convert,
    ] {
        assert_eq!(a.update(Message::Run(op)), Effect::None);
        assert_eq!(status(&a).0, StatusLevel::Info);
        assert!(a.running.is_none());
    }
}

#[test]
fn format_flows_through_the_worker_into_the_output() {
    let mut a = app();
    type_text(&mut a, "{\"a\":1}");
    let effect = a.update(Message::Run(Operation::Format));
    assert!(a.running.is_some());
    let (_, op, settings, input) = expect_process(effect.clone());
    assert_eq!((op, input.as_str()), (Operation::Format, "{\"a\":1}"));
    assert_eq!(settings, a.settings);
    complete(&mut a, effect);
    assert!(a.running.is_none());
    let out = a.output.clone().unwrap();
    assert_eq!(out.full.as_str(), "{\n  \"a\": 1\n}");
    assert_eq!((out.label.as_str(), out.extension), ("JSON", "json"));
    assert_eq!(a.output_view.text(), "{\n  \"a\": 1\n}");
    assert_eq!(status(&a).0, StatusLevel::Success);
}

#[test]
fn options_are_passed_to_the_command() {
    let mut a = app();
    type_text(&mut a, "[{\"b\":1,\"a\":\"=x\"}]");
    a.update(Message::IndentSelected(IndentStyle::Tab));
    a.update(Message::SortKeysToggled(true));
    a.update(Message::TargetSelected(OutputFormat::Csv));
    a.update(Message::CsvFormulaSelected(CsvFormulaPolicy::Reject));
    let effect = a.update(Message::Run(Operation::Convert));
    let (_, _, settings, _) = expect_process(effect.clone());
    assert_eq!(settings.indent, IndentStyle::Tab);
    assert!(settings.sort_keys);
    assert_eq!(settings.target, OutputFormat::Csv);
    complete(&mut a, effect);
    let (level, text) = status(&a);
    assert_eq!(
        level,
        StatusLevel::Error,
        "reject policy surfaces as an error"
    );
    assert!(text.contains("$[0].a"), "{text}");
    assert!(a.output.is_none(), "never shows output after a failure");
}

#[test]
fn convert_labels_output_with_target() {
    let mut a = app();
    type_text(&mut a, "{\"a\":1}");
    a.update(Message::TargetSelected(OutputFormat::Yaml));
    let e = a.update(Message::Run(Operation::Convert));
    complete(&mut a, e);
    let out = a.output.clone().unwrap();
    assert_eq!(
        (out.label.as_str(), out.extension, out.full.as_str()),
        ("YAML", "yaml", "\"a\": 1")
    );
}

#[test]
fn validate_reports_success_without_touching_output() {
    let mut a = app();
    type_text(&mut a, "[1]");
    let e = a.update(Message::Run(Operation::Validate));
    complete(&mut a, e);
    assert_eq!(
        status(&a),
        (StatusLevel::Success, "Valid JSON (top-level array).".into())
    );
    assert!(a.output.is_none());
}

#[test]
fn parse_errors_show_location_and_clear_on_edit() {
    let mut a = app();
    type_text(&mut a, "{\"a\":}");
    let e = a.update(Message::Run(Operation::Format));
    complete(&mut a, e);
    let (level, text) = status(&a);
    assert_eq!(level, StatusLevel::Error);
    assert!(text.contains("line 1, column 6"), "{text}");
    type_text(&mut a, " ");
    assert!(a.status.is_none(), "stale diagnostic cleared on edit");
}

// --- async safety: stale results and cancellation (Task 1073) ----------------

#[test]
fn editing_while_processing_discards_the_old_result() {
    let mut a = app();
    type_text(&mut a, "[1]");
    let e = a.update(Message::Run(Operation::Format));
    type_text(&mut a, ",");
    complete(&mut a, e);
    assert!(
        a.output.is_none(),
        "stale result must not overwrite anything"
    );
    assert!(status(&a).1.contains("result discarded"));
    assert!(a.running.is_none());
}

#[test]
fn stale_result_never_replaces_newer_output() {
    let mut a = app();
    type_text(&mut a, "[1]");
    let first = a.update(Message::Run(Operation::Minify));
    let second = a.update(Message::Run(Operation::Format));
    let (first_id, ..) = expect_process(first.clone());
    let (second_id, ..) = expect_process(second.clone());
    assert_ne!(first_id, second_id, "every job gets a fresh identity");
    complete(&mut a, second);
    let newest = a.output.clone().unwrap();
    complete(&mut a, first); // late completion of the superseded job
    assert_eq!(a.output.unwrap(), newest);
}

#[test]
fn cancel_ignores_the_eventual_completion() {
    let mut a = app();
    type_text(&mut a, "[1]");
    let e = a.update(Message::Run(Operation::Format));
    assert_eq!(a.update(Message::Escape), Effect::None);
    assert!(a.running.is_none());
    assert_eq!(status(&a).1, "Format cancelled.");
    complete(&mut a, e);
    assert!(a.output.is_none());
    assert_eq!(status(&a).1, "Format cancelled.");
}

#[test]
fn output_is_marked_stale_after_input_changes() {
    let mut a = app();
    type_text(&mut a, "[1]");
    let e = a.update(Message::Run(Operation::Format));
    complete(&mut a, e);
    assert!(!a.output_is_stale());
    type_text(&mut a, " ");
    assert!(a.output_is_stale());
}

#[test]
fn output_pane_is_read_only() {
    let mut a = app();
    type_text(&mut a, "[1]");
    let e = a.update(Message::Run(Operation::Minify));
    complete(&mut a, e);
    a.update(Message::OutputAction(Action::Edit(Edit::Insert('x'))));
    assert_eq!(a.output_view.text(), "[1]");
    a.update(Message::OutputAction(Action::SelectAll));
}

// --- files and unsaved work (Tasks 1036, 1074) ---------------------------------

#[test]
fn open_with_unsaved_edits_asks_first_and_cancel_preserves_edits() {
    let mut a = app();
    type_text(&mut a, "[1]");
    assert_eq!(a.update(Message::OpenRequested), Effect::None);
    assert_eq!(a.confirm, Some(Confirm::DiscardForOpen));
    // Other actions are blocked while the question is open.
    assert_eq!(a.update(Message::Run(Operation::Format)), Effect::None);
    a.update(Message::ConfirmDismissed);
    assert_eq!(a.input.text(), "[1]");
    assert!(a.input_dirty);

    a.update(Message::OpenRequested);
    assert_eq!(a.update(Message::ConfirmAccepted), Effect::OpenDialog);
    // Cancelling the dialog keeps the edits and their protection.
    assert_eq!(a.update(Message::OpenPicked(None)), Effect::None);
    assert!(a.input_dirty);
    assert_eq!(a.input.text(), "[1]");
}

#[test]
fn clean_open_goes_straight_to_dialog_and_loads_file() {
    let mut a = app();
    assert_eq!(a.update(Message::OpenRequested), Effect::OpenDialog);
    let path = PathBuf::from("data.json");
    assert_eq!(
        a.update(Message::OpenPicked(Some(path.clone()))),
        Effect::ReadFile(path.clone())
    );
    assert!(a.loading_file);
    assert_eq!(
        a.update(Message::Run(Operation::Format)),
        Effect::None,
        "no runs while loading"
    );
    a.update(Message::FileLoaded(Ok(Loaded {
        path: path.clone(),
        text: Arc::new("{\"k\":true}".into()),
    })));
    assert!(!a.loading_file && !a.input_dirty);
    assert_eq!(a.input.text(), "{\"k\":true}");
    assert_eq!(a.input_path, Some(path));
    assert_eq!(a.title(), "data.json — JSON Formatter");
}

#[test]
fn failed_open_keeps_current_input() {
    let mut a = app();
    type_text(&mut a, "[1]");
    let err = DomainError::InvalidEncoding {
        message: "input looks like UTF-16".into(),
    };
    a.update(Message::FileLoaded(Err(err)));
    assert_eq!(a.input.text(), "[1]");
    let (level, text) = status(&a);
    assert_eq!(level, StatusLevel::Error);
    assert!(text.contains("UTF-16"));
}

#[test]
fn large_files_open_in_read_only_preview_mode_but_process_fully() {
    let mut a = app();
    let big = format!("[{}1]", "1,".repeat(EDITOR_MAX_BYTES / 2 + 10));
    a.update(Message::FileLoaded(Ok(Loaded {
        path: "big.json".into(),
        text: Arc::new(big.clone()),
    })));
    assert!(a.large_input.is_some());
    assert!(a.input.text().len() <= INPUT_PREVIEW_BYTES);
    a.update(Message::InputAction(Action::Edit(Edit::Insert('x'))));
    assert!(!a.input_dirty, "preview is read-only");
    let e = a.update(Message::Run(Operation::Minify));
    let (_, _, _, input) = expect_process(e.clone());
    assert_eq!(input.len(), big.len(), "operations use the whole file");
    complete(&mut a, e);
    let out = a.output.clone().unwrap();
    assert!(out.truncated && out.full.len() > OUTPUT_PREVIEW_BYTES);
    assert!(a.output_view.text().len() <= OUTPUT_PREVIEW_BYTES);
}

#[test]
fn save_flow_writes_full_output_with_newline_and_confirms_overwrite() {
    let mut a = app();
    assert_eq!(
        a.update(Message::SaveRequested),
        Effect::None,
        "nothing to save yet"
    );
    type_text(&mut a, "[ 1 ]");
    let e = a.update(Message::Run(Operation::Minify));
    complete(&mut a, e);
    assert_eq!(
        a.update(Message::SaveRequested),
        Effect::SaveDialog {
            suggested_name: "output.json".into()
        }
    );
    assert_eq!(a.update(Message::SavePicked(None)), Effect::None);

    let path = PathBuf::from("out.json");
    let effect = a.update(Message::SavePicked(Some(path.clone())));
    assert_eq!(
        effect,
        Effect::WriteFile {
            path: path.clone(),
            contents: Arc::new("[1]\n".into()),
            overwrite: false
        }
    );
    // The file exists: ask before replacing it.
    a.update(Message::Saved {
        path: path.clone(),
        result: Err(DomainError::OutputExists { path: path.clone() }),
    });
    assert_eq!(a.confirm, Some(Confirm::Overwrite(path.clone())));
    assert_eq!(
        a.update(Message::Enter),
        Effect::WriteFile {
            path: path.clone(),
            contents: Arc::new("[1]\n".into()),
            overwrite: true
        }
    );
    a.update(Message::Saved {
        path,
        result: Ok(()),
    });
    assert_eq!(status(&a).0, StatusLevel::Success);
}

#[test]
fn declining_overwrite_writes_nothing() {
    let mut a = app();
    type_text(&mut a, "1");
    let e = a.update(Message::Run(Operation::Minify));
    complete(&mut a, e);
    let path = PathBuf::from("out.json");
    a.update(Message::Saved {
        path: path.clone(),
        result: Err(DomainError::OutputExists { path }),
    });
    assert_eq!(a.update(Message::Escape), Effect::None);
    assert!(a.confirm.is_none());
}

#[test]
fn save_suggestion_never_targets_the_input_file() {
    let mut a = app();
    a.update(Message::FileLoaded(Ok(Loaded {
        path: "dir/data.json".into(),
        text: Arc::new("[]".into()),
    })));
    assert_eq!(a.suggested_name("json"), "data.formatted.json");
    assert_eq!(a.suggested_name("csv"), "data.csv");
}

#[test]
fn real_save_round_trip_through_core_writer() {
    // The same writer main.rs uses for Effect::WriteFile.
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("out.json");
    std::fs::write(&path, "old").unwrap();
    let err = jsonfmt_core::adapters::fs::write_output_file(&path, b"new", false).unwrap_err();
    assert!(matches!(err, DomainError::OutputExists { .. }));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
}

#[test]
fn close_with_unsaved_edits_requires_confirmation() {
    let mut a = app();
    let id = window::Id::unique();
    assert_eq!(
        a.update(Message::CloseRequested(id)),
        Effect::CloseWindow(id)
    );
    type_text(&mut a, "x");
    assert_eq!(a.update(Message::CloseRequested(id)), Effect::None);
    assert_eq!(a.confirm, Some(Confirm::DiscardForClose(id)));
    a.update(Message::ConfirmDismissed);
    assert_eq!(a.input.text(), "x", "cancelling close preserves edits");
    a.update(Message::CloseRequested(id));
    assert_eq!(a.update(Message::ConfirmAccepted), Effect::CloseWindow(id));
}

#[test]
fn new_clears_after_confirmation() {
    let mut a = app();
    type_text(&mut a, "[1]");
    a.update(Message::NewRequested);
    assert_eq!(a.confirm, Some(Confirm::DiscardForNew));
    a.update(Message::ConfirmAccepted);
    assert!(a.input_is_empty() && !a.input_dirty && a.output.is_none());
}

// --- clipboard (Task 1035) -----------------------------------------------------

#[test]
fn clipboard_copy_and_paste() {
    let mut a = app();
    assert_eq!(a.update(Message::CopyOutput), Effect::None);
    assert!(status(&a).1.contains("Nothing to copy"));
    type_text(&mut a, "[ 2 ]");
    let e = a.update(Message::Run(Operation::Minify));
    complete(&mut a, e);
    assert_eq!(
        a.update(Message::CopyOutput),
        Effect::CopyToClipboard(Arc::new("[2]".into()))
    );

    assert_eq!(a.update(Message::PasteRequested), Effect::ReadClipboard);
    a.update(Message::Pasted(None));
    assert_eq!(status(&a).0, StatusLevel::Error);
    let mut b = app();
    b.update(Message::Pasted(Some("{\"p\":1}".into())));
    assert_eq!(b.input.text(), "{\"p\":1}");
    assert!(b.input_dirty);
}

// --- keyboard, theme, misc -------------------------------------------------------

#[test]
fn keyboard_shortcuts_dispatch_messages() {
    use iced::keyboard::{Key, Modifiers};
    let mut a = app();
    type_text(&mut a, "[1]");
    let e = a.update(Message::KeyPressed(
        Key::Character("f".into()),
        Modifiers::COMMAND | Modifiers::SHIFT,
    ));
    assert_eq!(expect_process(e).1, Operation::Format);
    assert_eq!(
        a.update(Message::KeyPressed(
            Key::Character("q".into()),
            Modifiers::COMMAND
        )),
        Effect::None
    );
}

#[test]
fn theme_choices() {
    let mut a = app();
    assert_eq!(a.theme.theme(), None, "default follows the OS");
    a.update(Message::ThemeSelected(ThemeChoice::Dark));
    assert_eq!(a.theme.theme(), Some(iced::Theme::Dark));
    a.update(Message::ThemeSelected(ThemeChoice::Light));
    assert_eq!(a.theme.theme(), Some(iced::Theme::Light));
}

#[test]
fn advertised_targets_come_from_the_core() {
    assert_eq!(app().targets, AppContext::new().supported_targets());
}

#[test]
fn dismiss_status_and_unknown_completion() {
    let mut a = app();
    a.update(Message::JobFinished {
        id: 999,
        result: Ok(Arc::new(CommandOutput::Valid(ValidationReport {
            kind: ValueKind::Null,
        }))),
    });
    assert!(a.status.is_none(), "unknown job ids are ignored");
    a.update(Message::Run(Operation::Format));
    a.update(Message::DismissStatus);
    assert!(a.status.is_none());
}

#[test]
fn char_boundary_prefix() {
    assert_eq!(prefix_at_char_boundary("héllo", 2), "h");
    assert_eq!(prefix_at_char_boundary("abc", 10), "abc");
}

/// Regression: user-reported order document (escaped quote in a nested
/// string). It must be accepted however it reaches the input editor
/// (editor paste, Paste button, typing) with LF or CRLF line endings, and give
/// the same output as the core/CLI.
#[test]
fn regression_order_document_is_accepted_from_every_input_path() {
    let original = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/regression/order_escaped_quote.json"
    ))
    .unwrap();
    for text in [original.clone(), original.replace('\n', "\r\n")] {
        let mut pasted = app();
        type_text(&mut pasted, &text);
        let mut button = app();
        button.update(Message::Pasted(Some(text.clone())));
        let mut typed = app();
        for c in text.chars().filter(|&c| c != '\r') {
            let action = if c == '\n' {
                Action::Edit(Edit::Enter)
            } else {
                Action::Edit(Edit::Insert(c))
            };
            typed.update(Message::InputAction(action));
        }
        for a in [&mut pasted, &mut button, &mut typed] {
            let e = a.update(Message::Run(Operation::Validate));
            complete(a, e);
            assert_eq!(
                status(a),
                (
                    StatusLevel::Success,
                    "Valid JSON (top-level object).".into()
                )
            );
            let e = a.update(Message::Run(Operation::Format));
            complete(a, e);
            assert_eq!(
                a.output.as_ref().unwrap().full.as_str(),
                original.trim_end()
            );
        }
    }
}
