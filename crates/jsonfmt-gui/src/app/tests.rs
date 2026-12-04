//! State-transition tests for `App::update` (Tasks 1039, 1073, 1074).
//! Each test feeds messages and asserts on state and on the emitted
//! `Effect`, which is what `main.rs` turns into an iced task. No window or
//! renderer is needed.

use super::*;
use crate::highlight::Language;
use crate::worker;
use iced::widget::text_editor::{Action, Edit, Motion};
use iced::window;
use jsonfmt_core::{CsvFormulaPolicy, IndentStyle, ValidationReport, ValueKind};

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
    app.update(Message::JobFinished {
        id,
        result: result.map_err(TaskError::from),
    });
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
    a.update(Message::FileLoaded(Err(err.into())));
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
    // The preview is display-only: Copy and Save carry the complete result.
    assert_eq!(
        a.update(Message::CopyOutput),
        Effect::CopyToClipboard(Arc::clone(&out.full))
    );
    a.update(Message::SaveRequested);
    match a.update(Message::SavePicked(Some(PathBuf::from("big.min.json")))) {
        Effect::WriteFile { contents, .. } => {
            assert_eq!(
                contents.len(),
                out.full.len() + 1,
                "full output plus newline"
            );
            assert!(contents.starts_with(out.full.as_str()));
        }
        other => panic!("expected WriteFile, got {other:?}"),
    }
}

#[test]
fn large_input_preview_shows_the_first_mebibyte() {
    // Regression: the read-only preview of a large input stopped after 64 KiB,
    // so large documents looked cut off midway. It now shows 1 MiB, the same
    // as the output preview (the editor loads text on the UI thread, so it is
    // not larger; see INPUT_PREVIEW_BYTES).
    assert_eq!(INPUT_PREVIEW_BYTES, 1024 * 1024);
    assert_eq!(OUTPUT_PREVIEW_BYTES, INPUT_PREVIEW_BYTES);

    // A 3 MiB file: the read-only preview holds exactly its first 1 MiB.
    let mut a = app();
    let big = format!("[{}1]", "1,".repeat(3 * 1024 * 1024 / 2));
    a.update(Message::FileLoaded(Ok(Loaded {
        path: "big.json".into(),
        text: Arc::new(big.clone()),
    })));
    assert!(a.large_input.is_some());
    let shown = a.input.text();
    assert!(
        shown.len() > INPUT_PREVIEW_BYTES - 16 && shown.len() <= INPUT_PREVIEW_BYTES + 1,
        "preview has {} bytes",
        shown.len()
    );
    assert!(big.starts_with(shown.trim_end_matches('\n')));
    // Operations still use all 3 MiB.
    let (_, _, _, input) = expect_process(a.update(Message::Run(Operation::Validate)));
    assert_eq!(input.len(), big.len());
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
        result: Err(DomainError::OutputExists { path: path.clone() }.into()),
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
        result: Err(DomainError::OutputExists { path }.into()),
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
    let err =
        jsonfmt_core::infrastructure::fs::write_output_file(&path, b"new", false).unwrap_err();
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
    // A 4-byte character is never split either.
    assert_eq!(prefix_at_char_boundary("a😀b", 4), "a");
    assert_eq!(prefix_at_char_boundary("a😀b", 5), "a😀");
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

// --- paste behavior (duplicate-insertion regression) ---------------------------

fn order_doc() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/regression/order_escaped_quote.json"
    ))
    .unwrap()
}

/// Puts the cursor partway through the document, as after clicking into it.
fn cursor_mid_document(a: &mut App) {
    a.update(Message::InputAction(Action::Move(Motion::DocumentStart)));
    for _ in 0..12 {
        a.update(Message::InputAction(Action::Move(Motion::Down)));
    }
    a.update(Message::InputAction(Action::Move(Motion::Right)));
}

fn validate_status(a: &mut App) -> (StatusLevel, String) {
    let e = a.update(Message::Run(Operation::Validate));
    complete(a, e);
    status(a)
}

#[test]
fn toolbar_paste_into_empty_editor_sets_document_with_cursor_at_start() {
    let doc = order_doc();
    let mut a = app();
    assert_eq!(a.update(Message::PasteRequested), Effect::ReadClipboard);
    assert_eq!(a.update(Message::Pasted(Some(doc.clone()))), Effect::None);
    assert_eq!(a.input.text(), doc);
    let cursor = a.input.cursor();
    assert_eq!((cursor.position.line, cursor.position.column), (0, 0));
    assert!(a.input_dirty && a.input_path.is_none());
    assert!(status(&a).1.starts_with("Replaced the input"));
}

/// Regression for the reported screenshot: a second toolbar Paste with the
/// cursor mid-document used to splice a second copy into the first.
#[test]
fn toolbar_paste_never_splices_into_existing_document() {
    let doc = order_doc();
    let other = "{\"replacement\": [1, 2, 3]}".to_string();

    // Clean input (e.g. opened from a file): replaced directly.
    let mut a = app();
    a.update(Message::FileLoaded(Ok(Loaded {
        path: "order.json".into(),
        text: Arc::new(doc.clone()),
    })));
    cursor_mid_document(&mut a);
    a.update(Message::Pasted(Some(other.clone())));
    assert_eq!(a.input.text(), other);
    assert_eq!(validate_status(&mut a).0, StatusLevel::Success);

    // Same document pasted again (double click / repeated paste): unchanged,
    // no duplicate, no question.
    let mut b = app();
    b.update(Message::Pasted(Some(doc.clone())));
    cursor_mid_document(&mut b);
    b.update(Message::Pasted(Some(doc.clone())));
    b.update(Message::Pasted(Some(doc.clone())));
    assert!(b.confirm.is_none());
    assert_eq!(b.input.text(), doc);
    assert_eq!(b.input.text().matches("\"orderId\"").count(), 1);
    assert_eq!(validate_status(&mut b).0, StatusLevel::Success);
}

#[test]
fn toolbar_paste_over_unsaved_edits_asks_first() {
    let doc = order_doc();
    let mut a = app();
    type_text(&mut a, "[1, 2]");
    cursor_mid_document(&mut a);

    a.update(Message::Pasted(Some(doc.clone())));
    assert!(matches!(a.confirm, Some(Confirm::ReplaceWithPaste(_))));
    let (prompt, accept) = a.confirm.as_ref().unwrap().prompt();
    assert!(prompt.contains("Replace the whole input") && accept == "Replace input");
    assert_eq!(
        a.input.text(),
        "[1, 2]",
        "nothing changes before the answer"
    );

    a.update(Message::ConfirmDismissed);
    assert_eq!(a.input.text(), "[1, 2]", "cancel keeps the edits");
    assert!(a.input_dirty);

    a.update(Message::Pasted(Some(doc.clone())));
    a.update(Message::Enter);
    assert_eq!(
        a.input.text(),
        doc,
        "accepted: whole input replaced exactly once"
    );
}

#[test]
fn toolbar_paste_replaces_everything_even_with_a_selection() {
    let mut a = app();
    a.update(Message::FileLoaded(Ok(Loaded {
        path: "a.json".into(),
        text: Arc::new("{\"keep\": \"selected word\"}".into()),
    })));
    a.update(Message::InputAction(Action::Move(Motion::DocumentStart)));
    a.update(Message::InputAction(Action::SelectWord));
    a.update(Message::Pasted(Some("[true]".into())));
    assert_eq!(a.input.text(), "[true]");
}

#[test]
fn toolbar_paste_empty_or_unreadable_clipboard_changes_nothing() {
    let mut a = app();
    type_text(&mut a, "[1]");
    a.update(Message::Pasted(Some(String::new())));
    assert_eq!(a.input.text(), "[1]");
    a.update(Message::Pasted(None));
    assert_eq!(a.input.text(), "[1]");
    assert_eq!(status(&a).0, StatusLevel::Error);
}

#[test]
fn toolbar_paste_while_processing_discards_the_old_result() {
    let mut a = app();
    type_text(&mut a, "[1]");
    let old_job = a.update(Message::Run(Operation::Format));
    a.update(Message::Pasted(Some("[2]".into())));
    a.update(Message::Enter); // input had unsaved edits
    assert_eq!(a.input.text(), "[2]");
    complete(&mut a, old_job);
    assert!(a.output.is_none(), "stale result must not reach the output");
    assert!(status(&a).1.contains("result discarded"));
}

#[test]
fn toolbar_paste_of_large_text_uses_preview_mode() {
    let big = format!("[{}1]", "1,".repeat(EDITOR_MAX_BYTES / 2 + 10));
    let mut a = app();
    a.update(Message::Pasted(Some(big.clone())));
    assert!(a.large_input.is_some());
    assert!(a.input.text().len() <= INPUT_PREVIEW_BYTES);
    let (_, _, _, input) = expect_process(a.update(Message::Run(Operation::Validate)));
    assert_eq!(input, big);
    // Pasted text is unsaved, so replacing it asks first, even in preview mode.
    a.update(Message::Pasted(Some("[3]".into())));
    assert!(matches!(a.confirm, Some(Confirm::ReplaceWithPaste(_))));
    a.update(Message::ConfirmAccepted);
    assert!(a.large_input.is_none());
    assert_eq!(a.input.text(), "[3]");

    // A large file opened from disk is clean: replaced without a question.
    let mut b = app();
    b.update(Message::FileLoaded(Ok(Loaded {
        path: "big.json".into(),
        text: Arc::new(big),
    })));
    b.update(Message::Pasted(Some("[4]".into())));
    assert!(b.confirm.is_none() && b.large_input.is_none());
    assert_eq!(b.input.text(), "[4]");
}

// Cmd/Ctrl+V reaches the app as a single editor `Edit::Paste` action; these
// tests pin the editor semantics the GUI relies on.

#[test]
fn editor_paste_inserts_at_cursor_and_replaces_selection() {
    // Empty editor.
    let mut a = app();
    a.update(Message::InputAction(Action::Edit(Edit::Paste(Arc::new(
        "[1]".into(),
    )))));
    assert_eq!(a.input.text(), "[1]");
    // Populated editor: inserted at the cursor (end of document here).
    a.update(Message::InputAction(Action::Edit(Edit::Paste(Arc::new(
        " ".into(),
    )))));
    assert_eq!(a.input.text(), "[1] ");
    // Cursor moved to the start: insertion happens there.
    a.update(Message::InputAction(Action::Move(Motion::DocumentStart)));
    a.update(Message::InputAction(Action::Edit(Edit::Paste(Arc::new(
        "\n".into(),
    )))));
    assert_eq!(a.input.text(), "\n[1] ");
    // Selection: replaced, not appended to.
    a.update(Message::InputAction(Action::SelectAll));
    a.update(Message::InputAction(Action::Edit(Edit::Paste(Arc::new(
        "{}".into(),
    )))));
    assert_eq!(a.input.text(), "{}");
    let revision = a.input_revision;
    assert!(a.input_dirty && revision >= 4, "every paste is one edit");
}

#[test]
fn ctrl_v_outside_the_editor_does_not_paste_twice() {
    use iced::keyboard::{Key, Modifiers};
    let mut a = app();
    type_text(&mut a, "[1]");
    // The keyboard subscription only sees keys the editor ignored; Ctrl+V
    // there must not trigger the toolbar paste as well.
    let effect = a.update(Message::KeyPressed(
        Key::Character("v".into()),
        Modifiers::COMMAND,
    ));
    assert_eq!(effect, Effect::None);
    assert_eq!(a.input.text(), "[1]");
    let shift = Modifiers::COMMAND | Modifiers::SHIFT;
    assert_eq!(
        a.update(Message::KeyPressed(Key::Character("v".into()), shift)),
        Effect::None
    );
}

// --- JSONPath query (Task 1059) ---------------------------------------------

fn run_query_effect(app: &mut App, effect: Effect) {
    match effect {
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
        other => panic!("expected Query, got {other:?}"),
    }
}

#[test]
fn query_runs_on_a_worker_and_shows_matches() {
    let mut a = app();
    type_text(&mut a, r#"{"items":[{"name":"a"},{"name":"b"}]}"#);
    a.update(Message::QueryChanged("  $.items[*].name ".into()));
    let effect = a.update(Message::RunQuery);
    assert_eq!(a.running.as_ref().unwrap().op, Activity::Query);
    if let Effect::Query { query, options, .. } = &effect {
        assert_eq!(
            query.as_str(),
            "$.items[*].name",
            "surrounding blanks are trimmed"
        );
        assert!(!options.with_paths);
    }
    run_query_effect(&mut a, effect);
    let out = a.output.as_ref().unwrap();
    assert_eq!(out.full.as_str(), "[\n  \"a\",\n  \"b\"\n]");
    assert_eq!(out.label, "JSONPath query · 2 matches");
    assert_eq!(out.extension, "json");
    let (level, text) = status(&a);
    assert_eq!(level, StatusLevel::Success);
    assert!(text.starts_with("Query found 2 matches in"), "{text}");
}

#[test]
fn query_options_follow_toolbar_settings_and_paths_toggle() {
    let mut a = app();
    type_text(&mut a, r#"{"a":{"y":1,"x":2}}"#);
    a.update(Message::SortKeysToggled(true));
    a.update(Message::IndentSelected(IndentStyle::Spaces(4)));
    a.update(Message::QueryPathsToggled(true));
    a.update(Message::QueryChanged("$.a".into()));
    let effect = a.update(Message::RunQuery);
    run_query_effect(&mut a, effect);
    assert_eq!(
        a.output.as_ref().unwrap().full.as_str(),
        "[\n    {\n        \"path\": \"$['a']\",\n        \"value\": {\n            \"x\": 2,\n            \"y\": 1\n        }\n    }\n]"
    );
    assert!(a.output.as_ref().unwrap().label.ends_with("1 match"));
}

#[test]
fn invalid_or_empty_queries_never_start_a_job() {
    let mut a = app();
    type_text(&mut a, "[1]");
    assert_eq!(a.update(Message::RunQuery), Effect::None);
    assert_eq!(status(&a).0, StatusLevel::Info);
    a.update(Message::QueryChanged("$.a[".into()));
    assert_eq!(a.update(Message::RunQuery), Effect::None);
    let (level, text) = status(&a);
    assert_eq!(level, StatusLevel::Error);
    assert!(
        text.starts_with("invalid JSONPath query at position 5"),
        "{text}"
    );
    assert!(a.running.is_none());
    // No input: explained, nothing runs.
    let mut empty = app();
    empty.update(Message::QueryChanged("$".into()));
    assert_eq!(empty.update(Message::RunQuery), Effect::None);
}

#[test]
fn query_with_no_match_and_invalid_input() {
    let mut a = app();
    type_text(&mut a, "[1]");
    a.update(Message::QueryChanged("$.missing".into()));
    let effect = a.update(Message::RunQuery);
    run_query_effect(&mut a, effect);
    assert_eq!(a.output.as_ref().unwrap().full.as_str(), "[]");
    assert!(status(&a).1.starts_with("Query found 0 matches"));

    let mut b = app();
    type_text(&mut b, "[1,");
    b.update(Message::QueryChanged("$".into()));
    let effect = b.update(Message::RunQuery);
    run_query_effect(&mut b, effect);
    let (level, text) = status(&b);
    assert_eq!(level, StatusLevel::Error);
    assert!(text.contains("invalid JSON"), "{text}");
    assert!(b.output.is_none());
}

#[test]
fn editing_during_a_query_discards_its_result() {
    let mut a = app();
    type_text(&mut a, "[1]");
    a.update(Message::QueryChanged("$[0]".into()));
    let effect = a.update(Message::RunQuery);
    type_text(&mut a, " ");
    run_query_effect(&mut a, effect);
    assert!(a.output.is_none());
    assert!(status(&a).1.contains("result discarded"));
}

// --- tree view (Task 1061) ----------------------------------------------------

fn build_tree(app: &mut App) {
    match app.update(Message::ShowTree) {
        Effect::BuildTree { id, input } => {
            let result = worker::parse(&app.ctx, &input).map(Arc::new);
            app.update(Message::TreeBuilt {
                id,
                result: result.map_err(TaskError::from),
            });
        }
        other => panic!("expected BuildTree, got {other:?}"),
    }
}

#[test]
fn tree_view_is_built_off_thread_and_shown_in_the_right_pane() {
    let mut a = app();
    type_text(&mut a, r#"{"user":{"name":"Ann","tags":["x"]},"n":1}"#);
    build_tree(&mut a);
    assert_eq!(a.right_pane, RightPane::Tree);
    let tree = a.tree.as_ref().unwrap();
    assert_eq!(tree.rows().len(), 3, "root + 2 members");
    let (level, text) = status(&a);
    assert_eq!(level, StatusLevel::Success);
    assert!(
        text.starts_with("Tree view of the input: top-level object with 2 children"),
        "{text}"
    );

    a.update(Message::TreeToggle(vec![0]));
    assert_eq!(a.tree.as_ref().unwrap().rows().len(), 5);
    a.update(Message::TreeShowMore(vec![]));
    a.update(Message::TreeScrolled {
        offset: 0.0,
        height: 300.0,
    });
    a.update(Message::TreeCollapseAll);
    assert_eq!(a.tree.as_ref().unwrap().rows().len(), 3);

    // Switching panes keeps the tree; switching back needs no rebuild.
    a.update(Message::ShowPane(RightPane::Output));
    assert_eq!(a.right_pane, RightPane::Output);
    assert_eq!(a.update(Message::ShowPane(RightPane::Tree)), Effect::None);
    assert_eq!(a.right_pane, RightPane::Tree);
}

#[test]
fn tree_interaction_never_modifies_the_input() {
    let mut a = app();
    let json = r#"{"a":[1,{"b":null}]}"#;
    type_text(&mut a, json);
    let (revision, dirty) = (a.input_revision, a.input_dirty);
    build_tree(&mut a);
    for id in [vec![0], vec![0, 1], vec![0, 1], vec![], vec![]] {
        a.update(Message::TreeToggle(id));
    }
    a.update(Message::TreeCollapseAll);
    assert_eq!(a.input.text(), json);
    assert_eq!((a.input_revision, a.input_dirty), (revision, dirty));
    assert!(!a.tree_is_stale());
}

#[test]
fn stale_tree_is_rebuilt_on_request_and_invalid_input_is_reported() {
    let mut a = app();
    type_text(&mut a, "[1]");
    build_tree(&mut a);
    type_text(&mut a, ",2]");
    assert!(a.tree_is_stale());
    a.update(Message::ShowPane(RightPane::Output));
    // The input is now invalid: asking for the tree rebuilds it and fails.
    let effect = a.update(Message::ShowPane(RightPane::Tree));
    assert!(matches!(effect, Effect::BuildTree { .. }), "{effect:?}");
    if let Effect::BuildTree { id, input } = effect {
        let result = worker::parse(&a.ctx, &input).map(Arc::new);
        a.update(Message::TreeBuilt {
            id,
            result: result.map_err(TaskError::from),
        });
    }
    let (level, text) = status(&a);
    assert_eq!(level, StatusLevel::Error);
    assert!(text.contains("invalid JSON"), "{text}");
    // Empty input never starts a job.
    let mut empty = app();
    assert_eq!(empty.update(Message::ShowTree), Effect::None);
    assert!(empty.tree.is_none());
}

#[test]
fn new_document_clears_the_tree() {
    let mut a = app();
    type_text(&mut a, "[1]");
    build_tree(&mut a);
    a.update(Message::NewRequested);
    a.update(Message::ConfirmAccepted);
    assert!(a.tree.is_none());
    assert_eq!(a.right_pane, RightPane::Output);
}

// --- structural comparison (Task 1060) ------------------------------------------

fn run_compare(app: &mut App, effect: Effect) {
    match effect {
        Effect::Compare {
            id,
            left,
            right,
            right_name,
        } => {
            let result = worker::compare(&app.ctx, &left, &right, &right_name).map(Arc::new);
            app.update(Message::CompareFinished { id, result });
        }
        other => panic!("expected Compare, got {other:?}"),
    }
}

#[test]
fn compare_with_clipboard_shows_a_readable_diff() {
    let mut a = app();
    type_text(&mut a, r#"{"a":1,"b":[1,2]}"#);
    assert_eq!(
        a.update(Message::CompareClipboardRequested),
        Effect::ReadClipboardForCompare
    );
    let effect = a.update(Message::CompareClipboard(Some(
        r#"{"b":[1],"a":2,"c":true}"#.into(),
    )));
    assert_eq!(a.running.as_ref().unwrap().op, Activity::Compare);
    run_compare(&mut a, effect);
    let out = a.output.as_ref().unwrap();
    assert_eq!(
        out.full.as_str(),
        "~ $['a']: 1 → 2\n- $['b'][1]: 2\n+ $['c']: true\n3 differences (1 added, 1 removed, 1 changed)."
    );
    assert_eq!(
        out.label,
        "Comparison with clipboard text · 3 differences (1 added, 1 removed, 1 changed)"
    );
    assert_eq!(out.language, Language::Diff);
    assert_eq!(out.extension, "diff.txt");
    let (level, text) = status(&a);
    assert_eq!(level, StatusLevel::Success);
    assert!(
        text.starts_with("Compared the input with clipboard text: 3 differences"),
        "{text}"
    );
}

#[test]
fn compare_with_file_uses_the_file_name() {
    let mut a = app();
    type_text(&mut a, "[1]");
    assert_eq!(
        a.update(Message::CompareFileRequested),
        Effect::CompareDialog
    );
    assert_eq!(a.update(Message::ComparePicked(None)), Effect::None);
    let path = PathBuf::from("dir").join("other.json");
    assert_eq!(
        a.update(Message::ComparePicked(Some(path.clone()))),
        Effect::ReadCompareFile(path.clone())
    );
    let effect = a.update(Message::CompareFileLoaded(Ok(Loaded {
        path,
        text: Arc::new("[1]".into()),
    })));
    run_compare(&mut a, effect);
    assert!(
        status(&a)
            .1
            .starts_with("Compared the input with other.json: no differences")
    );
    assert!(
        a.output
            .as_ref()
            .unwrap()
            .full
            .starts_with("No differences")
    );
}

#[test]
fn compare_errors_name_the_document() {
    let mut a = app();
    type_text(&mut a, "[1]");
    let effect = a.update(Message::CompareClipboard(Some("[1,".into())));
    run_compare(&mut a, effect);
    let (level, text) = status(&a);
    assert_eq!(level, StatusLevel::Error);
    assert!(text.starts_with("clipboard text: invalid JSON"), "{text}");

    let mut b = app();
    type_text(&mut b, "{");
    let effect = b.update(Message::CompareClipboard(Some("[]".into())));
    run_compare(&mut b, effect);
    assert!(
        status(&b).1.starts_with("input: invalid JSON"),
        "{}",
        status(&b).1
    );

    let mut c = app();
    type_text(&mut c, "[]");
    c.update(Message::CompareFileLoaded(Err(
        jsonfmt_core::DomainError::EmptyInput.into(),
    )));
    assert!(
        status(&c)
            .1
            .starts_with("Could not open the comparison file")
    );
    c.update(Message::CompareClipboard(None));
    assert_eq!(status(&c).0, StatusLevel::Error);
}

#[test]
fn compare_needs_an_input_and_discards_stale_results() {
    let mut a = app();
    assert_eq!(a.update(Message::CompareFileRequested), Effect::None);
    assert_eq!(a.update(Message::CompareClipboardRequested), Effect::None);
    assert_eq!(status(&a).0, StatusLevel::Info);

    type_text(&mut a, "[1]");
    let effect = a.update(Message::CompareClipboard(Some("[2]".into())));
    type_text(&mut a, " ");
    run_compare(&mut a, effect);
    assert!(a.output.is_none());
    assert!(status(&a).1.contains("result discarded"));
}

#[test]
fn outputs_carry_the_language_used_for_highlighting() {
    let mut a = app();
    type_text(&mut a, r#"[{"a":1}]"#);
    let effect = a.update(Message::Run(Operation::Format));
    complete(&mut a, effect);
    assert_eq!(a.output.as_ref().unwrap().language, Language::Json);
    for (target, language) in [
        (OutputFormat::Xml, Language::Plain),
        (OutputFormat::Csv, Language::Plain),
        (OutputFormat::Yaml, Language::Plain),
        (OutputFormat::TypeScript, Language::Plain),
        (OutputFormat::JsonSchema, Language::Json),
    ] {
        a.update(Message::TargetSelected(target));
        let effect = a.update(Message::Run(Operation::Convert));
        complete(&mut a, effect);
        assert_eq!(a.output.as_ref().unwrap().language, language, "{target}");
    }
}

// --- update checks (Task 1063) ------------------------------------------------

mod updates {
    use super::*;
    use jsonfmt_core::domain::update::{
        Download, InstallMethod, Installation, RELEASE_DOWNLOAD_PREFIX, RELEASE_PAGE_PREFIX,
        Release, ReleaseAsset, ReleaseChannel, UpdateCheckError, UpdateReport,
    };

    fn expect_check(effect: Effect) -> (u64, ReleaseChannel) {
        match effect {
            Effect::CheckForUpdates { id, channel } => (id, channel),
            other => panic!("expected CheckForUpdates, got {other:?}"),
        }
    }

    pub(crate) fn report(newer: bool) -> Arc<UpdateReport> {
        let tag = if newer {
            "9.0.0"
        } else {
            env!("CARGO_PKG_VERSION")
        };
        let mut r = Release::new(
            tag.parse().unwrap(),
            format!("{RELEASE_PAGE_PREFIX}tag/v{tag}"),
            false,
        );
        r.notes = "### Fixed\n- things".into();
        let name = format!("jsonfmt-gui-{tag}-x86_64-pc-windows-msvc-setup.exe");
        r.assets = vec![ReleaseAsset {
            url: format!("{RELEASE_DOWNLOAD_PREFIX}v{tag}/{name}"),
            name,
            size: 5_000_000,
            sha256: None,
        }];
        Arc::new(UpdateReport::build(
            env!("CARGO_PKG_VERSION").parse().unwrap(),
            ReleaseChannel::Stable,
            &[r],
            Installation {
                method: InstallMethod::WindowsInstaller,
                exe: r"C:\Users\a\AppData\Local\JSON Formatter\jsonfmt-gui.exe".into(),
            },
            jsonfmt_core::domain::update::Platform::from_consts("windows", "x86_64"),
        ))
    }

    #[test]
    fn nothing_is_checked_unless_the_user_asks() {
        let app = app();
        assert!(
            app.update_dialog.is_none(),
            "no dialog and no check at start-up"
        );
        let mut app = app;
        assert_eq!(
            app.update(Message::HelpSelected(HelpItem::About)),
            Effect::None
        );
        let d = app.update_dialog.as_ref().unwrap();
        assert_eq!(d.check, UpdateCheck::NotChecked);
    }

    #[test]
    fn check_runs_off_thread_and_shows_the_result() {
        let mut app = app();
        let (id, channel) =
            expect_check(app.update(Message::HelpSelected(HelpItem::CheckForUpdates)));
        assert_eq!(channel, ReleaseChannel::Stable);
        assert_eq!(
            app.update_dialog.as_ref().unwrap().check,
            UpdateCheck::Checking
        );
        // A second request while checking does not start another one.
        assert_eq!(app.update(Message::UpdateCheckRequested), Effect::None);
        // Toggling the channel is ignored while a check runs.
        app.update(Message::UpdatePrereleasesToggled(true));
        assert!(!app.update_dialog.as_ref().unwrap().include_prereleases);

        let r = report(true);
        app.update(Message::UpdateChecked {
            id,
            result: Ok(r.clone()),
        });
        assert_eq!(
            app.update_dialog.as_ref().unwrap().check,
            UpdateCheck::Done(r.clone())
        );
        assert!(matches!(r.download, Some(Download::Asset(_))));
    }

    #[test]
    fn prerelease_channel_is_opt_in_per_dialog() {
        let mut app = app();
        app.update(Message::HelpSelected(HelpItem::About));
        app.update(Message::UpdatePrereleasesToggled(true));
        let (_, channel) = expect_check(app.update(Message::UpdateCheckRequested));
        assert_eq!(channel, ReleaseChannel::Prerelease);
        app.update(Message::UpdateDialogClosed);
        let (_, channel) =
            expect_check(app.update(Message::HelpSelected(HelpItem::CheckForUpdates)));
        assert_eq!(
            channel,
            ReleaseChannel::Stable,
            "the choice is not remembered"
        );
    }

    #[test]
    fn errors_are_shown_and_can_be_retried() {
        let mut app = app();
        for failure in [
            UpdateFailure::Check(UpdateCheckError::Offline("refused".into())),
            UpdateFailure::Check(UpdateCheckError::Timeout),
            UpdateFailure::Check(UpdateCheckError::BadResponse(
                "expected a list of releases".into(),
            )),
            UpdateFailure::Check(UpdateCheckError::RateLimited),
            UpdateFailure::Crashed,
        ] {
            let (id, _) = expect_check(app.update(Message::UpdateCheckRequested));
            app.update(Message::UpdateChecked {
                id,
                result: Err(failure.clone()),
            });
            assert_eq!(
                app.update_dialog.as_ref().unwrap().check,
                UpdateCheck::Failed(failure.clone())
            );
        }
        assert!(
            UpdateFailure::Crashed
                .to_string()
                .starts_with("internal error")
        );
        assert!(
            !UpdateFailure::Crashed.to_string().contains("connect"),
            "a bug is not reported as a network problem"
        );
    }

    #[test]
    fn closing_the_dialog_cancels_the_check() {
        let mut app = app();
        let (id, _) = expect_check(app.update(Message::HelpSelected(HelpItem::CheckForUpdates)));
        app.update(Message::UpdateDialogClosed);
        assert!(app.update_dialog.is_none());
        app.update(Message::UpdateChecked {
            id,
            result: Ok(report(true)),
        });
        assert!(
            app.update_dialog.is_none(),
            "a late result does not reopen it"
        );

        // Esc closes it too, and a stale result after reopening is ignored.
        let (old, _) = expect_check(app.update(Message::HelpSelected(HelpItem::CheckForUpdates)));
        app.update(Message::Escape);
        assert!(app.update_dialog.is_none());
        let (new, _) = expect_check(app.update(Message::HelpSelected(HelpItem::CheckForUpdates)));
        app.update(Message::UpdateChecked {
            id: old,
            result: Ok(report(true)),
        });
        assert_eq!(
            app.update_dialog.as_ref().unwrap().check,
            UpdateCheck::Checking
        );
        app.update(Message::UpdateChecked {
            id: new,
            result: Ok(report(false)),
        });
        assert!(matches!(
            app.update_dialog.as_ref().unwrap().check,
            UpdateCheck::Done(_)
        ));
    }

    #[test]
    fn links_open_only_for_release_addresses_and_copying_works() {
        let mut app = app();
        app.update(Message::HelpSelected(HelpItem::About));
        let url = format!("{RELEASE_PAGE_PREFIX}tag/v9.0.0");
        assert_eq!(
            app.update(Message::UpdateOpenLink(url.clone())),
            Effect::OpenLink(url)
        );
        for bad in [
            "https://evil.example/",
            "https://github.com/someone/else/releases/x",
            "",
        ] {
            assert_eq!(
                app.update(Message::UpdateOpenLink(bad.into())),
                Effect::None
            );
            let (_, is_error) = app.update_dialog.as_ref().unwrap().notice.clone().unwrap();
            assert!(is_error);
        }
        app.update(Message::UpdateLinkOpened(Err(
            "could not start the web browser (x)".into(),
        )));
        let (notice, is_error) = app.update_dialog.as_ref().unwrap().notice.clone().unwrap();
        assert!(is_error && notice.contains("Copy link"));
        assert_eq!(
            app.update(Message::UpdateCopy("brew upgrade jsonfmt".into())),
            Effect::CopyToClipboard(Arc::new("brew upgrade jsonfmt".into()))
        );
    }

    #[test]
    fn the_dialog_is_modal() {
        let mut app = app();
        type_text(&mut app, "[1]");
        app.update(Message::HelpSelected(HelpItem::About));
        assert_eq!(app.update(Message::Run(Operation::Format)), Effect::None);
        assert!(
            app.running.is_none(),
            "toolbar actions wait until the dialog closes"
        );
        assert_eq!(app.update(Message::OpenRequested), Effect::None);
        app.update(Message::UpdateDialogClosed);
        expect_process(app.update(Message::Run(Operation::Format)));
    }

    #[test]
    fn help_items_have_labels() {
        let labels: Vec<String> = HelpItem::ALL.iter().map(ToString::to_string).collect();
        assert_eq!(labels, ["Check for updates…", "About JSON Formatter"]);
    }
}
