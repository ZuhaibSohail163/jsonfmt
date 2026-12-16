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
    assert_eq!(a.title(), "data.json — SyntaxDesk");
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
    use crate::theme::{CLOUD, MIDNIGHT};
    use iced::theme::Mode;
    assert_eq!(a.theme, ThemeChoice::System, "default follows the OS");
    // Until the OS answers, System uses the primary theme.
    assert_eq!(a.tokens(), &MIDNIGHT);
    a.update(Message::SystemThemeChanged(Mode::Light));
    assert_eq!(a.tokens(), &CLOUD);
    a.update(Message::SystemThemeChanged(Mode::Dark));
    assert_eq!(a.tokens(), &MIDNIGHT);
    a.update(Message::ThemeSelected(ThemeChoice::Light));
    assert_eq!(a.tokens(), &CLOUD);
    assert!(!a.iced_theme().extended_palette().is_dark);
    a.update(Message::SystemThemeChanged(Mode::Dark));
    assert_eq!(a.tokens(), &CLOUD, "an explicit choice ignores the OS");
    a.update(Message::ThemeSelected(ThemeChoice::Dark));
    assert_eq!(a.tokens(), &MIDNIGHT);
    assert!(a.iced_theme().extended_palette().is_dark);
    // The menu-bar button switches between the two themes.
    a.update(Message::ToggleTheme);
    assert_eq!(a.theme, ThemeChoice::Light);
    a.update(Message::ToggleTheme);
    assert_eq!(a.theme, ThemeChoice::Dark);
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
            indent,
        } => {
            let result =
                worker::compare(&app.ctx, &left, &right, &right_name, indent).map(Arc::new);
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
        (OutputFormat::Xml, Language::Xml),
        (OutputFormat::Csv, Language::Plain),
        (OutputFormat::Yaml, Language::Yaml),
        (OutputFormat::TypeScript, Language::TypeScript),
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
        let name = format!("jsonfmt-{tag}-win-x64-setup.exe");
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
    fn instructions_open_only_for_an_available_update_and_reset_on_a_new_check() {
        let mut app = app();
        let (id, _) = expect_check(app.update(Message::HelpSelected(HelpItem::CheckForUpdates)));
        // Not while checking.
        app.update(Message::UpdateInstructions(true));
        assert!(!app.update_dialog.as_ref().unwrap().instructions);
        app.update(Message::UpdateChecked {
            id,
            result: Ok(report(false)),
        });
        // Not when up to date.
        app.update(Message::UpdateInstructions(true));
        assert!(!app.update_dialog.as_ref().unwrap().instructions);

        let (id, _) = expect_check(app.update(Message::UpdateCheckRequested));
        app.update(Message::UpdateChecked {
            id,
            result: Ok(report(true)),
        });
        assert_eq!(app.update(Message::UpdateInstructions(true)), Effect::None);
        assert!(app.update_dialog.as_ref().unwrap().instructions);
        // Opening the instructions runs nothing; copying is explicit.
        app.update(Message::UpdateInstructions(false));
        assert!(!app.update_dialog.as_ref().unwrap().instructions);
        app.update(Message::UpdateInstructions(true));
        expect_check(app.update(Message::UpdateCheckRequested));
        assert!(
            !app.update_dialog.as_ref().unwrap().instructions,
            "a new check starts from the summary"
        );
    }

    #[test]
    fn the_installation_guide_may_be_opened() {
        use jsonfmt_core::domain::update::UPDATE_GUIDE;
        let mut app = app();
        app.update(Message::HelpSelected(HelpItem::About));
        assert_eq!(
            app.update(Message::UpdateOpenLink(UPDATE_GUIDE.into())),
            Effect::OpenLink(UPDATE_GUIDE.into())
        );
        let near = format!("{UPDATE_GUIDE} x");
        assert_eq!(app.update(Message::UpdateOpenLink(near)), Effect::None);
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
        assert_eq!(labels, ["Check for updates…", "About SyntaxDesk"]);
    }
}

// --- SyntaxDesk shell (ADR 0015) ----------------------------------------------------------

mod shell {
    use super::*;
    use crate::tools::{Category, ToolId};
    use iced::Size;
    use iced::keyboard::{Key, Modifiers};

    /// Everything a tool switch must leave alone.
    fn snapshot(
        a: &App,
    ) -> (
        String,
        bool,
        u64,
        Option<Output>,
        Option<u64>,
        Option<PathBuf>,
    ) {
        (
            a.input.text(),
            a.input_dirty,
            a.input_revision,
            a.output.clone(),
            a.running.as_ref().map(|r| r.id),
            a.input_path.clone(),
        )
    }

    #[test]
    fn switching_tools_keeps_input_output_and_running_operation() {
        let mut a = app();
        type_text(&mut a, "{\"b\":1,\"a\":2}");
        let e = a.update(Message::Run(Operation::Format));
        complete(&mut a, e);
        type_text(&mut a, " ");
        let running = a.update(Message::Run(Operation::Minify));
        let before = snapshot(&a);
        for t in crate::tools::TOOLS.iter().map(|t| t.id) {
            assert_eq!(a.update(Message::SelectTool(t)), Effect::None);
            assert_eq!(a.shell.tool, t);
            assert_eq!(snapshot(&a), before, "{t:?} changed the document");
        }
        // The running job still completes normally after the switches.
        complete(&mut a, running);
        assert_eq!(
            a.output.as_ref().unwrap().producer,
            Activity::Transform(Operation::Minify)
        );
        assert_eq!(
            a.output.as_ref().unwrap().full.as_str(),
            "{\"b\":1,\"a\":2}"
        );
    }

    #[test]
    fn stale_results_are_still_rejected_after_a_tool_switch() {
        let mut a = app();
        type_text(&mut a, "[1]");
        let e = a.update(Message::Run(Operation::Format));
        a.update(Message::SelectTool(ToolId::ToYaml));
        type_text(&mut a, " ");
        complete(&mut a, e);
        assert!(a.output.is_none(), "result of the old input discarded");
        assert!(status(&a).1.contains("result discarded"));
    }

    #[test]
    fn cancellation_still_works_after_a_tool_switch() {
        let mut a = app();
        type_text(&mut a, "[1]");
        let e = a.update(Message::Run(Operation::Validate));
        a.update(Message::SelectTool(ToolId::Diff));
        a.update(Message::KeyPressed(
            Key::Named(iced::keyboard::key::Named::Escape),
            Modifiers::empty(),
        ));
        assert!(a.running.is_none());
        complete(&mut a, e);
        assert!(status(&a).1.contains("cancelled"), "late result ignored");
    }

    #[test]
    fn converter_tools_choose_their_format() {
        let mut a = app();
        for (tool, target) in [
            (ToolId::ToCsv, OutputFormat::Csv),
            (ToolId::ToTypeScript, OutputFormat::TypeScript),
            (ToolId::ToJsonSchema, OutputFormat::JsonSchema),
            (ToolId::ToXml, OutputFormat::Xml),
        ] {
            a.update(Message::SelectTool(tool));
            assert_eq!(a.settings.target, target);
        }
        // Other tools leave the last format alone.
        a.update(Message::SelectTool(ToolId::Formatter));
        assert_eq!(a.settings.target, OutputFormat::Xml);
    }

    #[test]
    fn convert_menu_entries_run_the_chosen_conversion() {
        let mut a = app();
        type_text(&mut a, "{\"a\":1}");
        let (_, op, settings, input) =
            expect_process(a.update(Message::ConvertTo(OutputFormat::Yaml)));
        assert_eq!(op, Operation::Convert);
        assert_eq!(settings.target, OutputFormat::Yaml);
        assert_eq!(input, "{\"a\":1}");
        // Without input nothing starts.
        let mut empty = app();
        assert_eq!(
            empty.update(Message::ConvertTo(OutputFormat::Csv)),
            Effect::None
        );
    }

    #[test]
    fn search_filters_and_enter_opens_the_first_match() {
        let mut a = app();
        a.update(Message::SearchChanged("schema".into()));
        assert_eq!(a.shell.search, "schema");
        a.update(Message::SearchSubmitted);
        assert_eq!(a.shell.tool, ToolId::ToJsonSchema);
        a.update(Message::SearchChanged("nothing like this".into()));
        a.update(Message::SearchSubmitted);
        assert_eq!(a.shell.tool, ToolId::ToJsonSchema, "no match: unchanged");
    }

    #[test]
    fn categories_collapse_but_search_shows_every_match() {
        let mut a = app();
        assert!(a.shell.category_open(Category::Converters));
        a.update(Message::ToggleCategory(Category::Converters));
        assert!(!a.shell.category_open(Category::Converters));
        a.update(Message::SearchChanged("csv".into()));
        assert!(a.shell.category_open(Category::Converters), "searching");
        a.update(Message::SearchChanged(String::new()));
        a.update(Message::ToggleCategory(Category::Converters));
        assert!(a.shell.category_open(Category::Converters));
    }

    #[test]
    fn ctrl_k_opens_the_sidebar_and_focuses_search() {
        let mut a = app();
        a.update(Message::ToggleSidebar);
        assert!(!a.shell.sidebar_open());
        let e = a.update(Message::KeyPressed(
            Key::Character("k".into()),
            Modifiers::COMMAND,
        ));
        assert_eq!(e, Effect::FocusSearch);
        assert!(a.shell.sidebar_open());
        // Also in a narrow window, where the sidebar starts collapsed.
        a.update(Message::WindowResized(Size::new(700.0, 500.0)));
        assert!(!a.shell.sidebar_open());
        assert_eq!(a.update(Message::FocusSearch), Effect::FocusSearch);
        assert!(a.shell.sidebar_open());
    }

    #[test]
    fn ctrl_b_toggles_the_sidebar() {
        let mut a = app();
        let ctrl_b = || Message::KeyPressed(Key::Character("b".into()), Modifiers::COMMAND);
        assert!(a.shell.sidebar_open());
        a.update(ctrl_b());
        assert!(!a.shell.sidebar_open());
        a.update(ctrl_b());
        assert!(a.shell.sidebar_open());
    }

    #[test]
    fn narrow_windows_collapse_the_sidebar_and_stack_the_panels() {
        let mut a = app();
        assert!(!a.shell.is_narrow() && a.shell.sidebar_open() && !a.shell.stacked());
        a.update(Message::WindowResized(MIN_WINDOW));
        assert!(a.shell.is_narrow());
        assert!(!a.shell.sidebar_open(), "collapsed by itself");
        assert!(a.shell.stacked(), "640 px leaves no room for two editors");
        assert!(a.shell.compact(), "420 px high: one-line header");
        // Expanding in the narrow window is temporary ...
        a.update(Message::ToggleSidebar);
        assert!(a.shell.sidebar_open());
        a.update(Message::WindowResized(Size::new(1280.0, 800.0)));
        assert!(a.shell.sidebar_open() && !a.shell.stacked() && !a.shell.compact());
        // ... and the wide-window choice is kept separately.
        a.update(Message::ToggleSidebar);
        a.update(Message::WindowResized(Size::new(700.0, 500.0)));
        assert!(!a.shell.sidebar_open());
        a.update(Message::WindowResized(Size::new(1280.0, 800.0)));
        assert!(!a.shell.sidebar_open(), "still collapsed by the user");
        // A wide window with the sidebar collapsed has room for side-by-side panels.
        a.update(Message::WindowResized(Size::new(820.0, 600.0)));
        assert!(!a.shell.stacked());
    }

    #[test]
    fn the_split_stays_within_its_limits_in_both_layouts() {
        let mut a = app();
        let split = split_of(&a.shell.panes_side_by_side);
        a.update(Message::PaneResized(split, 0.05));
        assert_eq!(a.shell.split, SPLIT_MIN);
        a.update(Message::PaneResized(split, 0.99));
        assert_eq!(a.shell.split, SPLIT_MAX);
        a.update(Message::PaneResized(split, 0.6));
        assert_eq!(a.shell.split, 0.6);
        for state in [&a.shell.panes_side_by_side, &a.shell.panes_stacked] {
            match state.layout() {
                iced::widget::pane_grid::Node::Split { ratio, .. } => assert_eq!(*ratio, 0.6),
                other => panic!("{other:?}"),
            }
        }
        // Resizing never touches the document.
        assert!(a.input_is_empty() && a.output.is_none());
    }

    #[test]
    fn menus_open_one_at_a_time_and_close_after_an_action() {
        let mut a = app();
        a.update(Message::ToggleMenu(MenuId::File));
        assert_eq!(a.shell.open_menu, Some(MenuId::File));
        a.update(Message::ToggleMenu(MenuId::Edit));
        assert_eq!(a.shell.open_menu, Some(MenuId::Edit), "one at a time");
        a.update(Message::ToggleMenu(MenuId::Edit));
        assert_eq!(a.shell.open_menu, None, "the title closes its menu");
        a.update(Message::ToggleMenu(MenuId::File));
        let e = a.update(Message::MenuAction(Box::new(Message::OpenRequested)));
        assert_eq!(e, Effect::OpenDialog, "the entry's action runs");
        assert_eq!(a.shell.open_menu, None);
        a.update(Message::ToggleMenu(MenuId::View));
        a.update(Message::CloseMenus);
        assert_eq!(a.shell.open_menu, None, "click outside");
    }

    #[test]
    fn escape_closes_an_open_menu_before_cancelling() {
        let mut a = app();
        type_text(&mut a, "[1]");
        a.update(Message::Run(Operation::Format));
        a.update(Message::ToggleMenu(MenuId::Tools));
        a.update(Message::Escape);
        assert_eq!(a.shell.open_menu, None);
        assert!(a.running.is_some(), "first Esc only closes the menu");
        a.update(Message::Escape);
        assert!(a.running.is_none());
    }

    #[test]
    fn a_shortcut_closes_an_open_menu() {
        let mut a = app();
        a.update(Message::ToggleMenu(MenuId::Help));
        let e = a.update(Message::KeyPressed(
            Key::Character("o".into()),
            Modifiers::COMMAND,
        ));
        assert_eq!(e, Effect::OpenDialog);
        assert_eq!(a.shell.open_menu, None);
    }

    #[test]
    fn shell_dialogs_are_modal() {
        let mut a = app();
        type_text(&mut a, "[1]");
        a.update(Message::ShowDialog(ShellDialog::Settings));
        assert_eq!(a.update(Message::Run(Operation::Format)), Effect::None);
        assert_eq!(a.update(Message::SelectTool(ToolId::Minify)), Effect::None);
        assert_eq!(a.shell.tool, ToolId::Formatter, "blocked while open");
        // The dialog's own settings work.
        a.update(Message::IndentSelected(IndentStyle::Tab));
        a.update(Message::SortKeysToggled(true));
        a.update(Message::CsvFormulaSelected(CsvFormulaPolicy::Reject));
        a.update(Message::ThemeSelected(ThemeChoice::Light));
        assert_eq!(a.settings.indent, IndentStyle::Tab);
        assert!(a.settings.sort_keys);
        assert_eq!(a.settings.csv_formula, CsvFormulaPolicy::Reject);
        assert_eq!(a.theme, ThemeChoice::Light);
        // Window and OS events still arrive.
        a.update(Message::WindowResized(Size::new(900.0, 700.0)));
        assert_eq!(a.shell.window.width, 900.0);
        a.update(Message::Escape);
        assert_eq!(a.shell.dialog, None);
        expect_process(a.update(Message::Run(Operation::Format)));
    }

    #[test]
    fn opening_a_dialog_from_a_menu_closes_the_menu() {
        let mut a = app();
        a.update(Message::ToggleMenu(MenuId::Help));
        a.update(Message::MenuAction(Box::new(Message::ShowDialog(
            ShellDialog::Shortcuts,
        ))));
        assert_eq!(a.shell.open_menu, None);
        assert_eq!(a.shell.dialog, Some(ShellDialog::Shortcuts));
        a.update(Message::CloseDialog);
        assert_eq!(a.shell.dialog, None);
    }

    #[test]
    fn exit_goes_through_the_unsaved_edits_check() {
        let mut a = app();
        assert_eq!(a.update(Message::ExitRequested), Effect::RequestClose);
        // The close request that follows asks about unsaved edits as before.
        type_text(&mut a, "[1]");
        let id = window::Id::unique();
        assert_eq!(a.update(Message::CloseRequested(id)), Effect::None);
        assert_eq!(a.confirm, Some(Confirm::DiscardForClose(id)));
    }

    #[test]
    fn cursor_columns_count_characters_not_bytes() {
        let mut a = app();
        assert_eq!(a.cursor, Some((1, 1)));
        type_text(&mut a, "{\"ä€\":\n\"x\"}");
        // Line 2 after `"x"}`: 4 characters.
        assert_eq!(a.cursor, Some((2, 5)));
        type_text(&mut a, "ä€");
        assert_eq!(a.cursor, Some((2, 7)), "two characters, five bytes");
        assert_eq!(a.input_stats.lines, 2);
        assert_eq!(a.input_stats.bytes, a.input.text().len());
        // Moving the cursor updates it without an edit.
        let revision = a.input_revision;
        a.update(Message::InputAction(Action::Move(Motion::DocumentStart)));
        assert_eq!(a.input_revision, revision);
        assert_eq!(a.cursor, Some((1, 1)));
    }

    #[test]
    fn input_statistics_follow_every_change() {
        let mut a = app();
        assert_eq!(a.input_stats, InputStats::default());
        type_text(&mut a, "  \n ");
        assert!(a.input_is_empty(), "whitespace only");
        assert_eq!((a.input_stats.lines, a.input_stats.bytes), (2, 4));
        type_text(&mut a, "[1]");
        assert!(!a.input_is_empty());
        a.update(Message::NewRequested);
        a.update(Message::ConfirmAccepted);
        assert_eq!(a.input_stats, InputStats::default());
        a.update(Message::Pasted(Some("{\r\n}".into())));
        assert_eq!(
            (a.input_stats.lines, a.input_stats.bytes),
            (2, 4),
            "CRLF kept"
        );
    }

    #[test]
    fn select_all_does_not_modify_the_input() {
        let mut a = app();
        type_text(&mut a, "[1]");
        let before = snapshot(&a);
        a.update(Message::SelectAllInput);
        assert_eq!(snapshot(&a), before);
    }
}

// --- dedicated tool workspaces (SyntaxDesk Phase 3) ------------------------------

mod workspaces {
    use super::*;
    use crate::tools::ToolId;
    use iced::Size;
    use jsonfmt_core::{DiffFormat, DiffOptions};

    fn compared(a: &mut App, right: &str) {
        a.update(Message::CompareClipboardRequested);
        let e = a.update(Message::CompareClipboard(Some(right.into())));
        run_compare(a, e);
    }

    /// What `jsonfmt diff --format json-patch` prints for the two documents.
    fn core_patch(a: &App, left: &str, right: &str, indent: IndentStyle) -> String {
        let l = a.ctx.parse(left).unwrap();
        let r = a.ctx.parse(right).unwrap();
        a.ctx
            .compare(
                &l,
                &r,
                &DiffOptions {
                    format: DiffFormat::JsonPatch,
                    indent,
                },
            )
            .text
    }

    const LEFT: &str = r#"{"a":1,"b":[1,2]}"#;
    const RIGHT: &str = r#"{"b":[1],"a":2,"c":true}"#;

    #[test]
    fn validator_shows_a_verdict_only_after_validation_finished() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::Validator));
        type_text(&mut a, r#"{"a":[1,2]}"#);
        let e = a.update(Message::Run(Operation::Validate));
        assert!(a.validation.is_none(), "no verdict while validating");
        complete(&mut a, e);
        let v = a.validation.clone().unwrap();
        assert_eq!(v.revision, a.input_revision);
        assert_eq!(
            v.outcome,
            ValidationOutcome::Valid {
                kind: "object".into()
            }
        );
        assert!(a.output.is_none(), "validation produces no output");
        // Editing keeps the verdict but marks it as belonging to an older input.
        type_text(&mut a, " ");
        assert_ne!(a.validation.as_ref().unwrap().revision, a.input_revision);
    }

    #[test]
    fn validator_reports_the_error_with_line_and_column() {
        let mut a = app();
        type_text(&mut a, "{\n  \"a\": [1,,2]\n}");
        let e = a.update(Message::Run(Operation::Validate));
        complete(&mut a, e);
        match &a.validation.as_ref().unwrap().outcome {
            ValidationOutcome::Invalid { message, location } => {
                let (line, column) = location.expect("syntax errors have a location");
                assert_eq!(line, 2);
                assert!(
                    message.contains(&format!("line 2, column {column}")),
                    "{message}"
                );
            }
            other => panic!("expected Invalid, got {other:?}"),
        }
        assert_eq!(status(&a).0, StatusLevel::Error);
    }

    #[test]
    fn cancelled_stale_or_crashed_validation_leaves_no_verdict() {
        let mut a = app();
        type_text(&mut a, "{}");
        let e = a.update(Message::Run(Operation::Validate));
        a.update(Message::Cancel);
        complete(&mut a, e);
        assert!(a.validation.is_none(), "cancelled");

        let e = a.update(Message::Run(Operation::Validate));
        type_text(&mut a, " ");
        complete(&mut a, e);
        assert!(
            a.validation.is_none(),
            "result for an older input discarded"
        );

        let (id, ..) = expect_process(a.update(Message::Run(Operation::Validate)));
        a.update(Message::JobFinished {
            id,
            result: Err(TaskError::Crashed("validation")),
        });
        assert!(
            a.validation.is_none(),
            "a crash is not a verdict about the JSON"
        );
        assert_eq!(status(&a).0, StatusLevel::Error);
    }

    #[test]
    fn diff_switches_between_differences_and_the_json_patch() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::Diff));
        type_text(&mut a, LEFT);
        compared(&mut a, RIGHT);
        let diff = a.output.clone().unwrap();
        assert_eq!(
            (diff.extension, diff.language, diff.producer),
            ("diff.txt", Language::Diff, Activity::Compare)
        );

        a.update(Message::DiffViewSelected(DiffView::Patch));
        let patch = a.output.clone().unwrap();
        assert_eq!(
            patch.full.as_str(),
            core_patch(&a, LEFT, RIGHT, IndentStyle::Spaces(2)),
            "the core's JSON Patch, unchanged"
        );
        assert_eq!(
            (patch.extension, patch.language, patch.producer),
            ("patch.json", Language::Json, Activity::Compare)
        );
        assert_eq!(
            patch.label,
            "JSON Patch to clipboard text · 3 differences (1 added, 1 removed, 1 changed)"
        );

        a.update(Message::DiffViewSelected(DiffView::Differences));
        assert_eq!(a.output.as_ref().unwrap().full, diff.full);
    }

    #[test]
    fn copy_and_save_use_the_rendering_that_is_shown() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::Diff));
        type_text(&mut a, LEFT);
        compared(&mut a, RIGHT);
        a.update(Message::DiffViewSelected(DiffView::Patch));
        let patch = Arc::clone(&a.output.as_ref().unwrap().full);
        assert_eq!(
            a.update(Message::CopyOutput),
            Effect::CopyToClipboard(Arc::clone(&patch))
        );
        assert_eq!(
            a.update(Message::SaveRequested),
            Effect::SaveDialog {
                suggested_name: "output.patch.json".into()
            }
        );
        match a.update(Message::SavePicked(Some(PathBuf::from("out.patch.json")))) {
            Effect::WriteFile { contents, .. } => {
                assert_eq!(contents.as_str(), format!("{patch}\n"));
            }
            other => panic!("expected WriteFile, got {other:?}"),
        }
    }

    #[test]
    fn the_json_patch_follows_the_indentation_setting() {
        let mut a = app();
        a.update(Message::IndentSelected(IndentStyle::Tab));
        type_text(&mut a, LEFT);
        compared(&mut a, RIGHT);
        a.update(Message::DiffViewSelected(DiffView::Patch));
        assert_eq!(
            a.output.as_ref().unwrap().full.as_str(),
            core_patch(&a, LEFT, RIGHT, IndentStyle::Tab)
        );
    }

    #[test]
    fn another_operation_ends_the_comparison_views() {
        let mut a = app();
        type_text(&mut a, LEFT);
        compared(&mut a, RIGHT);
        assert!(a.comparison.is_some());
        let e = a.update(Message::Run(Operation::Format));
        complete(&mut a, e);
        assert!(a.comparison.is_none());
        let formatted = a.output.clone();
        // The switch has nothing to show now; the formatted output stays.
        a.update(Message::DiffViewSelected(DiffView::Patch));
        assert_eq!(a.output, formatted);
    }

    #[test]
    fn a_comparison_stays_marked_stale_when_switching_views_after_an_edit() {
        let mut a = app();
        type_text(&mut a, LEFT);
        compared(&mut a, RIGHT);
        type_text(&mut a, " ");
        a.update(Message::DiffViewSelected(DiffView::Patch));
        assert!(a.output_is_stale(), "made from the previous input");
    }

    #[test]
    fn a_failed_comparison_keeps_the_previous_output() {
        let mut a = app();
        type_text(&mut a, LEFT);
        compared(&mut a, RIGHT);
        let before = a.output.clone();
        compared(&mut a, "{not json");
        assert_eq!(a.output, before);
        let (level, text) = status(&a);
        assert_eq!(level, StatusLevel::Error);
        assert!(text.contains("clipboard text"), "{text}");
    }

    #[test]
    fn switching_tools_keeps_validation_comparison_and_view() {
        let mut a = app();
        type_text(&mut a, LEFT);
        compared(&mut a, RIGHT);
        a.update(Message::DiffViewSelected(DiffView::Patch));
        let e = a.update(Message::Run(Operation::Validate));
        complete(&mut a, e);
        let before = (
            a.output.clone(),
            a.comparison.clone(),
            a.diff_view,
            a.validation.clone(),
        );
        for t in crate::tools::TOOLS.iter().map(|t| t.id) {
            a.update(Message::SelectTool(t));
            assert_eq!(
                (
                    a.output.clone(),
                    a.comparison.clone(),
                    a.diff_view,
                    a.validation.clone()
                ),
                before,
                "{t:?}"
            );
        }
    }

    #[test]
    fn tree_view_from_another_workspace_opens_the_tree_viewer() {
        let mut a = app();
        type_text(&mut a, LEFT);
        a.update(Message::SelectTool(ToolId::Minify));
        assert!(matches!(
            a.update(Message::ShowTree),
            Effect::BuildTree { .. }
        ));
        assert_eq!(a.shell.tool, ToolId::TreeViewer);

        let mut a = app();
        type_text(&mut a, LEFT);
        a.update(Message::ShowTree);
        assert_eq!(
            a.shell.tool,
            ToolId::Formatter,
            "the Formatter has a Tree tab"
        );
    }

    #[test]
    fn the_tree_viewer_only_rebuilds_on_request() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::TreeViewer));
        type_text(&mut a, LEFT);
        let Effect::BuildTree { id, input } = a.update(Message::ShowTree) else {
            panic!("expected BuildTree");
        };
        let doc = worker::parse(&a.ctx, &input).map(Arc::new);
        a.update(Message::TreeBuilt {
            id,
            result: doc.map_err(TaskError::from),
        });
        let built = a.tree.as_ref().unwrap().revision;
        type_text(&mut a, " ");
        a.update(Message::SelectTool(ToolId::Formatter));
        a.update(Message::SelectTool(ToolId::TreeViewer));
        assert_eq!(
            a.tree.as_ref().unwrap().revision,
            built,
            "still the old tree"
        );
        assert!(a.tree_is_stale());
    }

    #[test]
    fn converter_actions_produce_their_format() {
        for (tool, format) in [
            (ToolId::ToXml, OutputFormat::Xml),
            (ToolId::ToCsv, OutputFormat::Csv),
            (ToolId::ToYaml, OutputFormat::Yaml),
            (ToolId::ToTypeScript, OutputFormat::TypeScript),
            (ToolId::ToJsonSchema, OutputFormat::JsonSchema),
        ] {
            let mut a = app();
            type_text(&mut a, r#"[{"a":1}]"#);
            a.update(Message::SelectTool(tool));
            let e = a.update(Message::ConvertTo(format));
            let (_, op, settings, _) = expect_process(e.clone());
            assert_eq!((op, settings.target), (Operation::Convert, format));
            complete(&mut a, e);
            assert_eq!(
                a.output.as_ref().unwrap().extension,
                format.file_extension()
            );
            assert!(!a.output_from_other_tool(), "{tool:?}");
        }
    }

    #[test]
    fn csv_formula_safety_is_unchanged_by_the_workspace() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::ToCsv));
        a.update(Message::CsvFormulaSelected(CsvFormulaPolicy::Reject));
        type_text(&mut a, r#"[{"a":"=1+1"}]"#);
        let e = a.update(Message::Run(Operation::Convert));
        let (_, _, settings, _) = expect_process(e.clone());
        assert_eq!(settings.csv_formula, CsvFormulaPolicy::Reject);
        complete(&mut a, e);
        assert_eq!(status(&a).0, StatusLevel::Error, "rejected as before");
    }

    #[test]
    fn output_of_another_operation_is_labelled_in_each_workspace() {
        let mut a = app();
        type_text(&mut a, LEFT);
        let e = a.update(Message::Run(Operation::Minify));
        complete(&mut a, e);
        a.update(Message::SelectTool(ToolId::Minify));
        assert!(!a.output_from_other_tool());
        for t in [
            ToolId::Formatter,
            ToolId::ToXml,
            ToolId::JsonPath,
            ToolId::Diff,
        ] {
            a.update(Message::SelectTool(t));
            assert!(a.output_from_other_tool(), "{t:?}");
        }
    }

    #[test]
    fn the_formatter_toolbar_overflows_into_more_as_the_window_narrows() {
        let mut a = app();
        let fit = |a: &mut App, w: f32| {
            a.update(Message::WindowResized(Size::new(w, 800.0)));
            a.shell.toolbar_fit()
        };
        assert_eq!(fit(&mut a, 1440.0), ToolbarFit::Full);
        assert_eq!(fit(&mut a, 1280.0), ToolbarFit::Full);
        assert_eq!(fit(&mut a, 1100.0), ToolbarFit::Overflow);
        assert_eq!(fit(&mut a, 640.0), ToolbarFit::Minimal);
        // Collapsing the sidebar gives the toolbar its room back.
        a.update(Message::WindowResized(Size::new(1100.0, 800.0)));
        a.update(Message::ToggleSidebar);
        assert_eq!(a.shell.toolbar_fit(), ToolbarFit::Full);
    }

    #[test]
    fn the_tools_menu_opens_the_jsonpath_workspace() {
        let mut a = app();
        a.update(Message::MenuAction(Box::new(Message::SelectTool(
            ToolId::JsonPath,
        ))));
        assert_eq!(a.shell.tool, ToolId::JsonPath);
    }
}

// --- indentation: presets and the custom 1–16 range (v0.3.0) -------------------

mod indentation {
    use super::*;
    use crate::app::shell::ShellDialog;
    use jsonfmt_core::{DiffFormat, DiffOptions};

    /// `{"a":[1]}` formatted with `unit` per level.
    fn nested(unit: &str) -> String {
        format!("{{\n{unit}\"a\": [\n{unit}{unit}1\n{unit}]\n}}")
    }

    fn format(a: &mut App) -> String {
        let e = a.update(Message::Run(Operation::Format));
        complete(a, e);
        a.output.as_ref().unwrap().full.to_string()
    }

    #[test]
    fn defaults_are_unchanged() {
        let a = app();
        assert_eq!(a.settings.indent, IndentStyle::Spaces(2));
        assert!(!a.custom_indent);
    }

    #[test]
    fn every_width_the_core_accepts_formats_with_that_width() {
        let mut a = app();
        type_text(&mut a, r#"{"a":[1]}"#);
        a.update(Message::CustomIndentChosen);
        for n in 1..=IndentStyle::MAX_SPACES {
            a.update(Message::CustomIndentSelected(n));
            assert_eq!(a.settings.indent, IndentStyle::Spaces(n));
            assert!(a.custom_indent);
            assert_eq!(
                format(&mut a),
                nested(&" ".repeat(usize::from(n))),
                "{n} spaces"
            );
        }
        a.update(Message::IndentSelected(IndentStyle::Tab));
        assert!(!a.custom_indent);
        assert_eq!(format(&mut a), nested("\t"));
    }

    #[test]
    fn widths_outside_the_core_range_are_ignored() {
        let mut a = app();
        a.update(Message::CustomIndentChosen);
        a.update(Message::CustomIndentSelected(5));
        for n in [0, 17, 255] {
            a.update(Message::CustomIndentSelected(n));
            assert_eq!(a.settings.indent, IndentStyle::Spaces(5), "{n}");
        }
    }

    #[test]
    fn custom_keeps_the_current_width_and_a_preset_leaves_custom() {
        let mut a = app();
        a.update(Message::IndentSelected(IndentStyle::Spaces(8)));
        a.update(Message::CustomIndentChosen);
        assert_eq!(a.settings.indent, IndentStyle::Spaces(8));
        assert!(a.custom_indent);
        // Tab is not a number of spaces; Custom starts from 2.
        a.update(Message::IndentSelected(IndentStyle::Tab));
        a.update(Message::CustomIndentChosen);
        assert_eq!(a.settings.indent, IndentStyle::Spaces(2));
        a.update(Message::IndentSelected(IndentStyle::Spaces(4)));
        assert!(!a.custom_indent);
        assert_eq!(a.settings.indent, IndentStyle::Spaces(4));
    }

    #[test]
    fn custom_width_reaches_conversion_generation_query_and_patch() {
        let mut a = app();
        a.update(Message::CustomIndentChosen);
        a.update(Message::CustomIndentSelected(3));
        type_text(&mut a, r#"{"a":[1]}"#);
        let (_, _, settings, _) =
            expect_process(a.update(Message::ConvertTo(OutputFormat::JsonSchema)));
        assert_eq!(settings.indent, IndentStyle::Spaces(3));
        a.update(Message::Cancel);
        a.update(Message::QueryChanged("$.a".into()));
        match a.update(Message::RunQuery) {
            Effect::Query { options, .. } => assert_eq!(options.indent, IndentStyle::Spaces(3)),
            other => panic!("expected Query, got {other:?}"),
        }
        a.update(Message::Cancel);
        a.update(Message::CompareClipboardRequested);
        let e = a.update(Message::CompareClipboard(Some(r#"{"a":[2]}"#.into())));
        run_compare(&mut a, e);
        a.update(Message::DiffViewSelected(DiffView::Patch));
        let l = a.ctx.parse(r#"{"a":[1]}"#).unwrap();
        let r = a.ctx.parse(r#"{"a":[2]}"#).unwrap();
        let expected = a.ctx.compare(
            &l,
            &r,
            &DiffOptions {
                format: DiffFormat::JsonPatch,
                indent: IndentStyle::Spaces(3),
            },
        );
        assert_eq!(a.output.as_ref().unwrap().full.as_str(), expected.text);
    }

    #[test]
    fn custom_indentation_works_inside_the_settings_dialog() {
        let mut a = app();
        a.update(Message::ShowDialog(ShellDialog::Settings));
        a.update(Message::CustomIndentChosen);
        a.update(Message::CustomIndentSelected(6));
        assert_eq!(a.settings.indent, IndentStyle::Spaces(6));
        assert!(a.shell.dialog.is_some());
    }
}

// --- output highlighting follows the produced format (v0.3.0) -------------------

mod highlighting {
    use super::*;
    use crate::tools::ToolId;

    #[test]
    fn a_conversion_keeps_its_format_when_the_target_changes_while_it_runs() {
        let mut a = app();
        type_text(&mut a, r#"{"a":1}"#);
        let effect = a.update(Message::ConvertTo(OutputFormat::Xml));
        // The user picks another converter before the XML conversion finishes.
        a.update(Message::SelectTool(ToolId::ToYaml));
        assert_eq!(a.settings.target, OutputFormat::Yaml);
        complete(&mut a, effect);
        let out = a.output.as_ref().unwrap();
        assert!(out.full.starts_with("<?xml"));
        assert_eq!(
            (out.label.as_str(), out.extension, out.language),
            ("XML", "xml", Language::Xml)
        );
    }

    #[test]
    fn previous_operation_output_keeps_its_highlighting() {
        let mut a = app();
        type_text(&mut a, r#"{"a":1}"#);
        let effect = a.update(Message::ConvertTo(OutputFormat::TypeScript));
        complete(&mut a, effect);
        for tool in [
            ToolId::ToXml,
            ToolId::Formatter,
            ToolId::Diff,
            ToolId::ToCsv,
        ] {
            a.update(Message::SelectTool(tool));
            assert_eq!(a.output.as_ref().unwrap().language, Language::TypeScript);
        }
    }

    #[test]
    fn every_target_is_highlighted_as_what_it_produces() {
        for (format, language) in [
            (OutputFormat::Xml, Language::Xml),
            (OutputFormat::Csv, Language::Plain),
            (OutputFormat::Yaml, Language::Yaml),
            (OutputFormat::TypeScript, Language::TypeScript),
            (OutputFormat::JsonSchema, Language::Json),
        ] {
            assert_eq!(Language::of(format), language, "{format}");
        }
    }
}

// --- remembered preferences (ADR 0016) -------------------------------------------

mod persistence {
    use super::*;
    use crate::preferences::{self, Preferences};
    use crate::tools::ToolId;
    use iced::Size;
    use std::time::Duration;

    /// An app that remembers its preferences in `dir`.
    fn remembering(dir: &std::path::Path) -> App {
        let mut a = app();
        a.restore_preferences(
            Some(dir.join("settings.toml")),
            preferences::Loaded::default(),
        );
        a
    }

    /// Pretends the debounce delay has passed since the last change.
    fn quiet(a: &mut App) {
        a.prefs.last_change = Some(Instant::now() - PREFERENCES_DEBOUNCE);
    }

    fn expect_write(effect: Effect) -> PreferenceWrite {
        match effect {
            Effect::SavePreferences(w) => w,
            other => panic!("expected SavePreferences, got {other:?}"),
        }
    }

    /// Runs a write the way `effects.rs` does and reports the result.
    fn save(a: &mut App, w: &PreferenceWrite) {
        let result = w
            .gate
            .save(&w.path, w.generation, &w.contents)
            .map_err(TaskError::from);
        a.update(Message::PreferencesSaved {
            generation: w.generation,
            result,
        });
    }

    #[test]
    fn without_a_settings_folder_nothing_is_saved() {
        let mut a = app();
        assert_eq!(a.update(Message::SortKeysToggled(true)), Effect::None);
        let id = window::Id::unique();
        assert_eq!(
            a.update(Message::CloseRequested(id)),
            Effect::CloseWindow(id)
        );
    }

    #[test]
    fn a_burst_of_changes_starts_one_timer_and_ends_in_one_save() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = remembering(dir.path());
        assert_eq!(
            a.update(Message::IndentSelected(IndentStyle::Spaces(4))),
            Effect::PreferencesTimer(PREFERENCES_DEBOUNCE)
        );
        // Dragging the divider sends many messages: no further timers.
        let split = split_of(&a.shell.panes_side_by_side);
        for r in [0.4, 0.42, 0.45, 0.6] {
            assert_eq!(a.update(Message::PaneResized(split, r)), Effect::None);
        }
        // The timer fires while changes are recent: it waits for the rest of the delay.
        match a.update(Message::PreferencesDue) {
            Effect::PreferencesTimer(d) => assert!(d <= PREFERENCES_DEBOUNCE),
            other => panic!("expected a new timer, got {other:?}"),
        }
        quiet(&mut a);
        let w = expect_write(a.update(Message::PreferencesDue));
        assert_eq!(w.generation, 5);
        assert_eq!(preferences::parse(&w.contents).0, a.preferences());
        save(&mut a, &w);
        assert_eq!(a.prefs.saved, 5);
        let on_disk = preferences::load(&w.path).prefs;
        assert_eq!(
            (on_disk.indent, on_disk.split),
            (IndentStyle::Spaces(4), 0.6)
        );
        // Nothing left to save.
        quiet(&mut a);
        assert_eq!(a.update(Message::PreferencesDue), Effect::None);
    }

    #[test]
    fn rapid_changes_never_leave_an_older_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = remembering(dir.path());
        a.update(Message::ThemeSelected(ThemeChoice::Dark));
        quiet(&mut a);
        let first = expect_write(a.update(Message::PreferencesDue));
        a.update(Message::ThemeSelected(ThemeChoice::Light));
        quiet(&mut a);
        let second = expect_write(a.update(Message::PreferencesDue));
        // The newer save finishes first; the older one arrives late and is skipped.
        save(&mut a, &second);
        save(&mut a, &first);
        assert_eq!(a.prefs.saved, second.generation);
        assert_eq!(
            preferences::load(&second.path).prefs.theme,
            ThemeChoice::Light
        );
    }

    #[test]
    fn a_failed_save_is_reported_and_keeps_the_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = remembering(dir.path());
        a.update(Message::SortKeysToggled(true));
        quiet(&mut a);
        let good = expect_write(a.update(Message::PreferencesDue));
        save(&mut a, &good);
        a.update(Message::SortKeysToggled(false));
        quiet(&mut a);
        let mut bad = expect_write(a.update(Message::PreferencesDue));
        bad.path = good.path.join("not-a-folder").join("settings.toml");
        save(&mut a, &bad);
        let (level, text) = status(&a);
        assert_eq!(level, StatusLevel::Warning);
        assert!(
            text.contains("previous settings file is unchanged"),
            "{text}"
        );
        assert!(preferences::load(&good.path).prefs.sort_keys);
        // Still unsaved: closing saves it.
        let id = window::Id::unique();
        assert!(matches!(
            a.update(Message::CloseRequested(id)),
            Effect::SaveThenClose(_, _)
        ));
    }

    #[test]
    fn closing_saves_an_unsaved_change_first() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = remembering(dir.path());
        let id = window::Id::unique();
        assert_eq!(
            a.update(Message::CloseRequested(id)),
            Effect::CloseWindow(id)
        );
        a.update(Message::CsvFormulaSelected(CsvFormulaPolicy::Reject));
        match a.update(Message::CloseRequested(id)) {
            Effect::SaveThenClose(w, closing) => {
                assert_eq!(closing, id);
                assert_eq!(
                    preferences::parse(&w.contents).0.csv_formula,
                    CsvFormulaPolicy::Reject
                );
            }
            other => panic!("expected SaveThenClose, got {other:?}"),
        }
        // Through the unsaved-input confirmation as well.
        type_text(&mut a, "x");
        a.update(Message::CloseRequested(id));
        assert!(matches!(
            a.update(Message::ConfirmAccepted),
            Effect::SaveThenClose(_, _)
        ));
    }

    #[test]
    fn saves_continue_while_a_dialog_or_confirmation_is_open() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = remembering(dir.path());
        a.update(Message::ShowDialog(ShellDialog::Settings));
        a.update(Message::SortKeysToggled(true));
        type_text(&mut a, "x");
        a.confirm = Some(Confirm::DiscardForNew);
        quiet(&mut a);
        let w = expect_write(a.update(Message::PreferencesDue));
        save(&mut a, &w);
        assert_eq!(a.prefs.saved, w.generation);
    }

    #[test]
    fn restoring_applies_every_preference_without_saving() {
        let mut a = app();
        let prefs = Preferences {
            theme: ThemeChoice::Light,
            indent: IndentStyle::Spaces(5),
            sort_keys: true,
            csv_formula: CsvFormulaPolicy::Off,
            sidebar_expanded: false,
            split: 0.3,
        };
        let dir = tempfile::tempdir().unwrap();
        a.restore_preferences(
            Some(dir.path().join("settings.toml")),
            preferences::Loaded {
                prefs,
                notice: Some("Some settings were invalid and use their defaults: split.".into()),
            },
        );
        assert_eq!(a.preferences(), prefs);
        assert!(
            a.custom_indent,
            "a non-preset width shows the custom picker"
        );
        assert!(!a.shell.sidebar_open());
        assert_eq!(a.shell.split, 0.3);
        assert_eq!(status(&a).0, StatusLevel::Warning);
        assert_eq!(a.prefs.generation, 0, "restoring is not a change");
        let id = window::Id::unique();
        assert_eq!(
            a.update(Message::CloseRequested(id)),
            Effect::CloseWindow(id)
        );
    }

    #[test]
    fn reset_to_defaults_restores_and_saves_the_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = remembering(dir.path());
        a.update(Message::ThemeSelected(ThemeChoice::Light));
        a.update(Message::CustomIndentChosen);
        a.update(Message::CustomIndentSelected(11));
        a.update(Message::SortKeysToggled(true));
        a.update(Message::CsvFormulaSelected(CsvFormulaPolicy::Off));
        a.update(Message::ToggleSidebar);
        a.update(Message::ShowDialog(ShellDialog::Settings));
        a.update(Message::ResetPreferences);
        assert_eq!(a.preferences(), Preferences::default());
        assert!(!a.custom_indent);
        assert!(a.shell.dialog.is_some(), "the dialog stays open");
        quiet(&mut a);
        let w = expect_write(a.update(Message::PreferencesDue));
        assert_eq!(w.contents, Preferences::default().to_toml());
    }

    #[test]
    fn narrow_windows_never_change_the_remembered_sidebar() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = remembering(dir.path());
        assert!(a.shell.sidebar_expanded);
        // The window gets narrow: the sidebar collapses on its own, and the user opens and
        // closes it there. None of that is the wide-window preference.
        for m in [
            Message::WindowResized(Size::new(700.0, 500.0)),
            Message::ToggleSidebar,
            Message::ToggleSidebar,
            Message::WindowResized(MIN_WINDOW),
            Message::WindowResized(Size::new(1440.0, 900.0)),
        ] {
            assert_eq!(a.update(m), Effect::None);
        }
        assert!(a.shell.sidebar_open());
        assert_eq!(a.prefs.generation, 0);
        // Collapsing it in a wide window is the preference.
        assert_eq!(
            a.update(Message::ToggleSidebar),
            Effect::PreferencesTimer(PREFERENCES_DEBOUNCE)
        );
        assert!(!a.preferences().sidebar_expanded);
    }

    #[test]
    fn documents_queries_and_tools_are_never_remembered() {
        let dir = tempfile::tempdir().unwrap();
        let mut a = remembering(dir.path());
        type_text(&mut a, r#"{"secret":"value"}"#);
        let e = a.update(Message::Run(Operation::Format));
        complete(&mut a, e);
        a.update(Message::QueryChanged("$.secret".into()));
        a.update(Message::SelectTool(ToolId::ToYaml));
        a.update(Message::QueryPathsToggled(true));
        assert_eq!(a.prefs.generation, 0, "none of these is a preference");
        a.update(Message::SortKeysToggled(true));
        quiet(&mut a);
        let w = expect_write(a.update(Message::PreferencesDue));
        assert!(!w.contents.contains("secret"));
        assert!(!w.contents.contains("yaml"));
        assert_eq!(w.contents.lines().count(), 8);
    }

    #[test]
    fn the_debounce_is_short_enough_to_feel_immediate() {
        assert!(PREFERENCES_DEBOUNCE <= Duration::from_millis(500));
    }
}

/// v0.3.0 workspaces (Tasks 1128–1136): every new tool goes through the shared engine, keeps the
/// input unless the user deliberately replaces it, and reports locations and counts only.
mod transformations {
    use super::*;
    use crate::tools::ToolId;
    use jsonfmt_core::{CsvDelimiter, InputFormat, PatchKind};

    /// Runs a Patch or Redact effect the way main.rs would.
    fn run_effect(a: &mut App, effect: Effect) {
        let (id, result) = match effect {
            Effect::Patch {
                id,
                document,
                patch,
                patch_name,
                kind,
                format,
            } => (
                id,
                worker::patch(&a.ctx, &document, &patch, &patch_name, kind, format),
            ),
            Effect::Redact { id, options, input } => (
                id,
                worker::redact(&a.ctx, options, input).map_err(TaskError::from),
            ),
            other => panic!("expected Patch or Redact, got {other:?}"),
        };
        a.update(Message::JobFinished {
            id,
            result: result.map(Arc::new),
        });
    }

    fn output(a: &App) -> String {
        a.output.as_ref().expect("output").full.as_ref().clone()
    }

    #[test]
    fn json_lines_validate_minify_and_read_as_an_array() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::JsonLines));
        type_text(&mut a, "{\"a\": 1}\n[2]\n");
        let e = a.update(Message::Run(Operation::ValidateLines));
        complete(&mut a, e);
        assert_eq!(
            status(&a),
            (StatusLevel::Success, "Valid JSON Lines (2 records).".into())
        );
        assert!(a.output.is_none(), "validation leaves the output alone");
        let e = a.update(Message::Run(Operation::MinifyLines));
        complete(&mut a, e);
        assert_eq!(output(&a), "{\"a\":1}\n[2]");
        let out = a.output.as_ref().unwrap();
        assert_eq!((out.label.as_str(), out.extension), ("JSON Lines", "jsonl"));
        assert!(!a.output_from_other_tool());
        let e = a.update(Message::Run(Operation::Import(InputFormat::JsonLines)));
        complete(&mut a, e);
        assert_eq!(output(&a), "[\n  {\n    \"a\": 1\n  },\n  [\n    2\n  ]\n]");
        assert!(!a.output_from_other_tool());
        // Errors name the record's line; the output is kept.
        type_text(&mut a, "\n\n");
        let e = a.update(Message::Run(Operation::ValidateLines));
        complete(&mut a, e);
        let (level, text) = status(&a);
        assert_eq!(level, StatusLevel::Error);
        assert!(text.contains("line 3, column 1"), "{text}");
    }

    /// An empty editor is a JSON Lines dataset of zero records; only the JSON
    /// Lines operations accept it. Blank input is a blank record, as in the CLI.
    #[test]
    fn json_lines_operations_accept_an_empty_editor_other_tools_do_not() {
        let mut a = app();
        assert!(a.input_is_empty());
        a.update(Message::SelectTool(ToolId::JsonLines));
        let e = a.update(Message::Run(Operation::ValidateLines));
        let (_, _, _, input) = expect_process(e.clone());
        assert_eq!(input, "", "an empty editor is sent as empty text");
        complete(&mut a, e);
        assert_eq!(
            status(&a),
            (StatusLevel::Success, "Valid JSON Lines (0 records).".into())
        );
        let e = a.update(Message::Run(Operation::MinifyLines));
        complete(&mut a, e);
        assert_eq!(output(&a), "");
        let e = a.update(Message::Run(Operation::Import(InputFormat::JsonLines)));
        complete(&mut a, e);
        assert_eq!(output(&a), "[]");
        // Whitespace only is not an empty dataset: the engine reports a blank record.
        type_text(&mut a, "  \n");
        assert!(
            a.input_is_empty(),
            "blank input counts as empty for the guard"
        );
        let e = a.update(Message::Run(Operation::ValidateLines));
        complete(&mut a, e);
        let (level, text) = status(&a);
        assert_eq!(level, StatusLevel::Error);
        assert!(
            text.contains("line 1, column 1") && text.contains("blank line"),
            "{text}"
        );
        // Every other job still needs input.
        let mut a = app();
        for (tool, op) in [
            (ToolId::Formatter, Operation::Format),
            (ToolId::FromCsv, Operation::Import(InputFormat::Csv)),
            (ToolId::FromYaml, Operation::Import(InputFormat::Yaml)),
            (ToolId::Repair, Operation::Repair),
        ] {
            a.update(Message::SelectTool(tool));
            assert!(matches!(a.update(Message::Run(op)), Effect::None), "{op:?}");
            assert_eq!(
                status(&a),
                (
                    StatusLevel::Info,
                    "Type, paste or open some JSON first.".into()
                )
            );
        }
    }

    /// `[]` converts to an empty JSON Lines output (zero records) that can still be saved.
    #[test]
    fn an_empty_array_converts_to_empty_json_lines_that_can_be_saved() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::ToJsonLines));
        type_text(&mut a, "[ ]");
        let e = a.update(Message::Run(Operation::Convert));
        complete(&mut a, e);
        assert_eq!(status(&a).0, StatusLevel::Success, "{:?}", status(&a));
        assert_eq!(output(&a), "");
        assert_eq!(a.output.as_ref().unwrap().extension, "jsonl");
        assert!(matches!(
            a.update(Message::SaveRequested),
            Effect::SaveDialog { .. }
        ));
        // Saved as a 0-byte file: a lone newline would be a blank record.
        match a.update(Message::SavePicked(Some(PathBuf::from("empty.jsonl")))) {
            Effect::WriteFile { contents, .. } => assert_eq!(contents.as_str(), ""),
            other => panic!("expected WriteFile, got {other:?}"),
        }
    }

    #[test]
    fn csv_import_uses_the_workspace_options_which_are_not_remembered() {
        let mut a = app();
        let before = a.preferences();
        a.update(Message::SelectTool(ToolId::FromCsv));
        a.update(Message::CsvDelimiterSelected(CsvDelimiter::Semicolon));
        a.update(Message::CsvHeaderToggled(false));
        a.update(Message::CsvTypesToggled(true));
        assert_eq!(a.preferences(), before, "no new persistent preferences");
        type_text(&mut a, "1;x\n");
        let e = a.update(Message::Run(Operation::Import(InputFormat::Csv)));
        let (_, op, settings, _) = expect_process(e.clone());
        assert_eq!(op, Operation::Import(InputFormat::Csv));
        assert!(settings.csv.no_header && settings.csv.infer_types);
        complete(&mut a, e);
        assert_eq!(
            output(&a),
            "[\n  {\n    \"column1\": 1,\n    \"column2\": \"x\"\n  }\n]"
        );
        assert!(!a.output_from_other_tool());
        a.update(Message::SelectTool(ToolId::FromYaml));
        assert!(
            a.output_from_other_tool(),
            "the CSV result is not a YAML result"
        );
    }

    #[test]
    fn yaml_errors_have_a_location() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::FromYaml));
        type_text(&mut a, "a: 1\na: 2\n");
        let e = a.update(Message::Run(Operation::Import(InputFormat::Yaml)));
        complete(&mut a, e);
        let (level, text) = status(&a);
        assert_eq!(level, StatusLevel::Error);
        assert!(text.starts_with("invalid YAML at line 2"), "{text}");
    }

    #[test]
    fn repair_never_replaces_the_input_by_itself() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::Repair));
        type_text(&mut a, "{a: 'secret', /* c */}");
        let input = a.input.text();
        let e = a.update(Message::Run(Operation::Repair));
        complete(&mut a, e);
        assert_eq!(a.input.text(), input, "the input is unchanged");
        assert_eq!(output(&a), "{\"a\": \"secret\"  }");
        let (level, text) = status(&a);
        assert_eq!(level, StatusLevel::Success);
        assert!(text.starts_with("4 repairs in "), "{text}");
        assert!(
            text.contains("line 1, column 2: quoted an unquoted object key"),
            "{text}"
        );
        assert!(text.contains("1 more"), "{text}");
        assert!(!text.contains("secret"), "never content: {text}");
        // The input has unsaved edits: using the output asks first.
        assert!(a.repaired_output().is_some());
        a.update(Message::UseOutputAsInput);
        assert!(matches!(a.confirm, Some(Confirm::ReplaceWithOutput(_))));
        a.update(Message::ConfirmDismissed);
        assert_eq!(a.input.text(), input, "cancel keeps the input");
        a.update(Message::UseOutputAsInput);
        a.update(Message::ConfirmAccepted);
        assert_eq!(a.input.text(), "{\"a\": \"secret\"  }");
        assert!(a.input_dirty);
        // The output no longer matches the input: nothing more to use.
        assert!(a.repaired_output().is_none());
        a.update(Message::UseOutputAsInput);
        assert_eq!(status(&a).0, StatusLevel::Info);
    }

    #[test]
    fn repair_of_a_clean_file_replaces_without_asking_and_keeps_its_name() {
        let mut a = app();
        a.update(Message::FileLoaded(Ok(Loaded {
            path: PathBuf::from("lenient.json"),
            text: Arc::new("[1,]".into()),
        })));
        a.update(Message::SelectTool(ToolId::Repair));
        let e = a.update(Message::Run(Operation::Repair));
        complete(&mut a, e);
        a.update(Message::UseOutputAsInput);
        assert!(a.confirm.is_none());
        assert_eq!(a.input.text(), "[1]");
        assert_eq!(a.title(), "lenient.json • — SyntaxDesk");
        // Valid input is reported as such.
        let e = a.update(Message::Run(Operation::Repair));
        complete(&mut a, e);
        assert!(
            status(&a).1.contains("no repairs needed"),
            "{:?}",
            status(&a)
        );
    }

    #[test]
    fn patch_applies_the_second_document_and_names_it_in_errors() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::Patch));
        type_text(&mut a, r#"{"a":1,"b":2}"#);
        assert_eq!(a.update(Message::PatchFileRequested), Effect::PatchDialog);
        a.update(Message::CompareClipboardRequested);
        let e = a.update(Message::CompareClipboard(Some(
            r#"[{"op":"remove","path":"/a"}]"#.into(),
        )));
        run_effect(&mut a, e);
        assert_eq!(output(&a), "{\n  \"b\": 2\n}");
        assert_eq!(a.output.as_ref().unwrap().label, "Patched JSON");
        assert!(!a.output_from_other_tool());
        // A merge patch read from a file; failures name the patch and the operation.
        a.update(Message::PatchKindSelected(PatchKind::Merge));
        let e = a.update(Message::CompareFileLoaded(Ok(Loaded {
            path: PathBuf::from("changes.json"),
            text: Arc::new(r#"{"b":null,"c":[3]}"#.into()),
        })));
        run_effect(&mut a, e);
        assert_eq!(output(&a), "{\n  \"a\": 1,\n  \"c\": [\n    3\n  ]\n}");
        a.update(Message::PatchKindSelected(PatchKind::Json));
        let e = a.update(Message::CompareClipboard(Some(
            r#"[{"op":"test","path":"/a","value":"guess"}]"#.into(),
        )));
        run_effect(&mut a, e);
        let (level, text) = status(&a);
        assert_eq!(level, StatusLevel::Error);
        assert!(text.contains("clipboard text"), "{text}");
        assert!(text.contains("operation 0 (\"/a\")"), "{text}");
        assert!(!text.contains("guess"), "{text}");
        // Compare still compares in JSON Diff.
        a.update(Message::SelectTool(ToolId::Diff));
        let e = a.update(Message::CompareClipboard(Some("{}".into())));
        assert!(matches!(e, Effect::Compare { .. }), "{e:?}");
    }

    #[test]
    fn redact_validates_its_boxes_and_reports_a_count() {
        let mut a = app();
        a.update(Message::SelectTool(ToolId::Redact));
        type_text(&mut a, r#"{"Token":"t","user":{"mail":"m@x","name":"n"}}"#);
        assert_eq!(a.update(Message::RunRedact), Effect::None);
        assert_eq!(status(&a).0, StatusLevel::Info, "nothing to redact yet");
        a.update(Message::RedactPathChanged("$[".into()));
        assert_eq!(a.update(Message::RunRedact), Effect::None);
        assert_eq!(status(&a).0, StatusLevel::Error, "invalid query");
        a.update(Message::RedactKeysChanged(" token , ".into()));
        a.update(Message::RedactPathChanged(" $.user.mail ".into()));
        a.update(Message::RedactReplacementChanged("***".into()));
        let e = a.update(Message::RunRedact);
        run_effect(&mut a, e);
        assert_eq!(
            output(&a),
            "{\n  \"Token\": \"***\",\n  \"user\": {\n    \"mail\": \"***\",\n    \"name\": \"n\"\n  }\n}"
        );
        assert!(
            status(&a).1.starts_with("Redacted 2 values in "),
            "{:?}",
            status(&a)
        );
        // Match case: "token" no longer matches "Token".
        a.update(Message::RedactCaseToggled(true));
        let e = a.update(Message::RunRedact);
        run_effect(&mut a, e);
        assert!(output(&a).contains("\"Token\": \"t\""));
        let before = App::new(AppContext::new()).preferences();
        assert_eq!(
            a.preferences(),
            before,
            "redaction settings are never remembered"
        );
    }

    #[test]
    fn opening_lines_csv_or_yaml_files_shows_the_matching_tool() {
        for (name, tool) in [
            ("events.ndjson", ToolId::JsonLines),
            ("table.CSV", ToolId::FromCsv),
            ("config.yml", ToolId::FromYaml),
        ] {
            let mut a = app();
            a.update(Message::FileLoaded(Ok(Loaded {
                path: PathBuf::from(name),
                text: Arc::new("a".into()),
            })));
            assert_eq!(a.shell.tool, tool, "{name}");
            assert!(
                status(&a)
                    .1
                    .ends_with(&format!("Showing {}.", tools::tool(tool).name))
            );
        }
        let mut a = app();
        a.update(Message::SelectTool(ToolId::Minify));
        a.update(Message::FileLoaded(Ok(Loaded {
            path: PathBuf::from("data.json"),
            text: Arc::new("{}".into()),
        })));
        assert_eq!(a.shell.tool, ToolId::Minify, "JSON files keep the tool");
    }

    #[test]
    fn generators_label_and_highlight_their_language() {
        for (tool, label, extension, language) in [
            (ToolId::ToCSharp, "C#", "cs", Language::Plain),
            (ToolId::ToPython, "Python", "py", Language::Plain),
            (ToolId::ToRust, "Rust", "rs", Language::Plain),
            (ToolId::ToJsonLines, "JSON Lines", "jsonl", Language::Json),
        ] {
            let mut a = app();
            // JSON Lines output needs a top-level array.
            type_text(
                &mut a,
                if tool == ToolId::ToJsonLines {
                    "[1]"
                } else {
                    r#"{"a":1}"#
                },
            );
            a.update(Message::SelectTool(tool));
            let e = a.update(Message::Run(Operation::Convert));
            complete(&mut a, e);
            let out = a.output.as_ref().unwrap();
            assert_eq!(
                (out.label.as_str(), out.extension, out.language),
                (label, extension, language),
                "{tool:?}"
            );
            assert!(!a.output_from_other_tool(), "{tool:?}");
        }
    }
}

/// Find and Replace in the input editor (Task 1137).
mod find_and_replace {
    use super::*;

    fn cursor(a: &App) -> (usize, usize, Option<(usize, usize)>) {
        let c = a.input.cursor();
        (
            c.position.line,
            c.position.column,
            c.selection.map(|s| (s.line, s.column)),
        )
    }

    #[test]
    fn find_selects_matches_in_order_and_wraps() {
        let mut a = app();
        type_text(&mut a, "{\"id\": 1,\n \"ID\": 2,\n \"name\": \"id\"}");
        assert_eq!(a.update(Message::FindOpen(false)), Effect::FocusFind);
        a.update(Message::FindQueryChanged("id".into()));
        let find = a.find.clone().unwrap();
        assert_eq!(find.matches.len(), 3, "case-insensitive by default");
        // The cursor was at the end: the search wraps to the first match.
        assert_eq!(find.summary(), "1 of 3");
        assert_eq!(cursor(&a), (0, 4, Some((0, 2))));
        a.update(Message::FindNext);
        assert_eq!(cursor(&a), (1, 4, Some((1, 2))));
        a.update(Message::FindPrevious);
        a.update(Message::FindPrevious);
        assert_eq!(
            a.find.as_ref().unwrap().summary(),
            "3 of 3",
            "wraps backwards"
        );
        // Enter is next, Shift+Enter previous.
        a.update(Message::FindSubmitted);
        assert_eq!(a.find.as_ref().unwrap().current, Some(0));
        a.update(Message::ModifiersChanged(iced::keyboard::Modifiers::SHIFT));
        a.update(Message::FindSubmitted);
        assert_eq!(a.find.as_ref().unwrap().current, Some(2));
        a.update(Message::ModifiersChanged(iced::keyboard::Modifiers::empty()));
        a.update(Message::FindCaseToggled(true));
        assert_eq!(a.find.as_ref().unwrap().matches.len(), 2);
        // Searching never edits the input.
        assert!(a.input.text().contains("\"ID\""));
        assert_eq!(a.update(Message::Escape), Effect::None);
        assert!(a.find.is_none(), "Esc closes the Find bar");
    }

    #[test]
    fn a_one_line_selection_becomes_the_query() {
        let mut a = app();
        type_text(&mut a, "[\"alpha\", \"beta\", \"alpha\"]");
        a.input.move_to(text_editor::Cursor {
            position: text_editor::Position { line: 0, column: 7 },
            selection: Some(text_editor::Position { line: 0, column: 2 }),
        });
        a.update(Message::FindOpen(true));
        let find = a.find.as_ref().unwrap();
        assert_eq!(find.query, "alpha");
        assert!(find.replace);
        assert_eq!(find.summary(), "1 of 2");
    }

    #[test]
    fn replace_one_then_the_rest_with_confirmation() {
        let mut a = app();
        type_text(
            &mut a,
            "{\"a\": \"x\",\r\n \"b\": \"x\",\r\n \"c\": \"xx\"}",
        );
        a.update(Message::FindOpen(true));
        a.update(Message::FindQueryChanged("x".into()));
        a.update(Message::FindReplacementChanged("yes".into()));
        assert_eq!(a.find.as_ref().unwrap().matches.len(), 4);
        let revision = a.input_revision;
        a.update(Message::ReplaceCurrent);
        assert!(a.input_revision > revision && a.input_dirty);
        assert!(
            a.input.text().starts_with("{\"a\": \"yes\","),
            "{}",
            a.input.text()
        );
        let find = a.find.as_ref().unwrap();
        assert_eq!(find.matches.len(), 3);
        assert_eq!(find.summary(), "1 of 3", "the next match is selected");
        // Replace All asks first; declining changes nothing.
        a.update(Message::ReplaceAllRequested);
        assert_eq!(a.confirm, Some(Confirm::ReplaceAll(3)));
        assert!(
            a.confirm
                .as_ref()
                .unwrap()
                .prompt()
                .0
                .contains("cannot be undone")
        );
        let before = a.input.text();
        a.update(Message::ConfirmDismissed);
        assert_eq!(a.input.text(), before);
        a.update(Message::ReplaceAllRequested);
        a.update(Message::ConfirmAccepted);
        assert_eq!(
            a.input.text(),
            "{\"a\": \"yes\",\r\n \"b\": \"yes\",\r\n \"c\": \"yesyes\"}",
            "line endings are kept"
        );
        assert_eq!(
            status(&a),
            (StatusLevel::Success, "Replaced 3 matches.".into())
        );
        assert_eq!(a.find.as_ref().unwrap().summary(), "No matches");
        a.update(Message::ReplaceAllRequested);
        assert!(a.confirm.is_none(), "nothing to replace");
    }

    #[test]
    fn replacing_with_nothing_deletes_the_match() {
        let mut a = app();
        type_text(&mut a, "[1, 22, 3]");
        a.update(Message::FindOpen(true));
        a.update(Message::FindQueryChanged("2".into()));
        a.update(Message::ReplaceCurrent);
        assert_eq!(a.input.text(), "[1, 2, 3]");
    }

    #[test]
    fn the_read_only_preview_is_not_searched() {
        let mut a = app();
        let big = format!("[{}1]", "1,".repeat(EDITOR_MAX_BYTES));
        a.update(Message::FileLoaded(Ok(Loaded {
            path: PathBuf::from("big.json"),
            text: Arc::new(big),
        })));
        assert_eq!(a.update(Message::FindOpen(false)), Effect::None);
        assert!(a.find.is_none());
        assert!(
            status(&a).1.contains("read-only preview"),
            "{:?}",
            status(&a)
        );
        // A Find bar open before a large file is loaded closes.
        let mut a = app();
        type_text(&mut a, "[1]");
        a.update(Message::FindOpen(false));
        a.update(Message::Pasted(Some(format!(
            "[{}1]",
            "1,".repeat(EDITOR_MAX_BYTES)
        ))));
        a.update(Message::ConfirmAccepted);
        assert!(a.large_input.is_some());
        assert!(a.find.is_none());
    }

    #[test]
    fn matches_follow_edits_and_are_capped() {
        let mut a = app();
        type_text(&mut a, "aaaa");
        a.update(Message::FindOpen(false));
        a.update(Message::FindQueryChanged("a".into()));
        assert_eq!(a.find.as_ref().unwrap().matches.len(), 4);
        // Typing at the end of the input (not over the selected match).
        a.update(Message::InputAction(Action::Move(Motion::DocumentEnd)));
        type_text(&mut a, "a");
        assert_eq!(a.find.as_ref().unwrap().matches.len(), 5);
        let mut a = app();
        type_text(&mut a, &"b".repeat(MAX_FIND_MATCHES + 5));
        a.update(Message::FindOpen(true));
        a.update(Message::FindQueryChanged("b".into()));
        let find = a.find.as_ref().unwrap();
        assert!(find.capped && find.matches.len() == MAX_FIND_MATCHES);
        assert!(find.summary().ends_with(&format!("of {MAX_FIND_MATCHES}+")));
        a.update(Message::ReplaceAllRequested);
        assert_eq!(a.confirm, Some(Confirm::ReplaceAll(MAX_FIND_MATCHES + 5)));
    }
}
