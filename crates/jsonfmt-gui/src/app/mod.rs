//! The GUI state machine (Tasks 1030, 1031, 1073, 1074). `App::update` is
//! pure: it mutates state and returns an [`Effect`] describing any side
//! effect; `effects::run_effect` turns effects into iced tasks. This keeps
//! every transition unit-testable without a window (Task 1039).
//!
//! * `state`: value types (status, confirmations, jobs, output) and limits.
//! * `message`: [`Message`] and [`Effect`].
//! * this module: [`App`] and all transitions.

mod message;
mod shell;
mod state;

pub use message::{Effect, Message};
pub use shell::*;
pub use state::*;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::text_editor;
use jsonfmt_core::domain::outline;
use jsonfmt_core::domain::update::{RELEASE_PAGE_PREFIX, UPDATE_GUIDE};
use jsonfmt_core::{
    AppContext, CommandOutput, DomainError, FormatOptions, IndentStyle, InputFormat, JsonDocument,
    JsonPathQuery, OutputFormat, QueryOptions, RedactOptions, human_bytes, with_trailing_newline,
};

use crate::highlight::Language;
use crate::preferences::{self, Preferences};
use crate::theme::Tokens;
use crate::tools::{self, ToolId};
use crate::tree::TreeView;
use crate::worker::{Comparison, Operation, Settings};
use iced::window;

pub struct App {
    /// Selected tool, sidebar, menus and layout (SyntaxDesk shell).
    pub shell: Shell,
    /// Size of the whole input, updated on every change.
    pub input_stats: InputStats,
    /// Cursor of the input editor as 1-based line and character column; `None` for the
    /// read-only preview of a large input, where it would not describe the document.
    pub cursor: Option<(usize, usize)>,
    pub ctx: AppContext,
    pub input: text_editor::Content,
    pub large_input: Option<LargeInput>,
    pub input_path: Option<PathBuf>,
    pub input_revision: u64,
    pub input_dirty: bool,
    pub output: Option<Output>,
    pub output_view: text_editor::Content,
    pub status: Option<Status>,
    pub running: Option<Running>,
    pub next_job_id: u64,
    pub settings: Settings,
    /// The indentation picker shows "Custom…" and the 1–16 spaces picker.
    pub custom_indent: bool,
    pub theme: ThemeChoice,
    pub confirm: Option<Confirm>,
    pub targets: Vec<OutputFormat>,
    pub loading_file: bool,
    /// Text of the JSONPath query box (Task 1059).
    pub query_text: String,
    /// Show normalized paths with query results.
    pub query_paths: bool,
    /// Tree view of the input, once built (Task 1061).
    pub tree: Option<TreeView>,
    /// Whether the right pane shows the output text or the tree.
    pub right_pane: RightPane,
    /// Name of the second document of the running comparison (Task 1060).
    pub compare_with: Option<String>,
    /// The last comparison, while the output shows one of its renderings.
    pub comparison: Option<CompareResult>,
    /// Which rendering of a comparison the output shows (JSON Diff tool).
    pub diff_view: DiffView,
    /// The result of the last Validate (JSON Validator tool).
    pub validation: Option<Validation>,
    /// The About / update dialog, while open (Task 1063).
    pub update_dialog: Option<UpdateDialog>,
    /// Saving the remembered preferences (ADR 0016).
    pub prefs: PreferenceSync,
    /// JSON Redact (Task 1131): what to redact. Never saved: like the document, it can name
    /// sensitive fields.
    pub redact: RedactInput,
    /// The Find bar, while open (Task 1137).
    pub find: Option<Find>,
    /// Shift is held (Shift+Enter in the Find box finds the previous match).
    pub shift_held: bool,
}

/// The JSON Redact tool's text boxes and option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactInput {
    /// Member names, separated by commas.
    pub keys: String,
    /// One JSONPath query (optional).
    pub path: String,
    pub replacement: String,
    pub case_sensitive: bool,
}

impl Default for RedactInput {
    fn default() -> Self {
        Self {
            keys: String::new(),
            path: String::new(),
            replacement: jsonfmt_core::DEFAULT_REPLACEMENT.to_string(),
            case_sensitive: false,
        }
    }
}

impl std::fmt::Debug for App {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("App")
            .field("input_revision", &self.input_revision)
            .field("input_dirty", &self.input_dirty)
            .field("running", &self.running)
            .field("status", &self.status)
            .field("confirm", &self.confirm)
            .finish_non_exhaustive()
    }
}

impl App {
    pub fn new(ctx: AppContext) -> Self {
        let targets = ctx.supported_targets();
        let settings = Settings {
            target: targets.first().copied().unwrap_or(OutputFormat::Xml),
            ..Settings::default()
        };
        Self {
            shell: Shell::default(),
            input_stats: InputStats::default(),
            cursor: Some((1, 1)),
            ctx,
            input: text_editor::Content::new(),
            large_input: None,
            input_path: None,
            input_revision: 0,
            input_dirty: false,
            output: None,
            output_view: text_editor::Content::new(),
            status: None,
            running: None,
            next_job_id: 1,
            settings,
            custom_indent: false,
            theme: ThemeChoice::default(),
            confirm: None,
            targets,
            loading_file: false,
            query_text: String::new(),
            query_paths: false,
            tree: None,
            right_pane: RightPane::Output,
            compare_with: None,
            comparison: None,
            diff_view: DiffView::default(),
            validation: None,
            update_dialog: None,
            prefs: PreferenceSync::default(),
            redact: RedactInput::default(),
            find: None,
            shift_held: false,
        }
    }

    /// The tree was built from an older input revision.
    pub fn tree_is_stale(&self) -> bool {
        self.tree
            .as_ref()
            .is_some_and(|t| t.revision != self.input_revision)
    }

    pub fn input_is_empty(&self) -> bool {
        self.input_stats.blank
    }

    /// Recounts the input after a change. The editor holds at most `EDITOR_MAX_BYTES`, so
    /// this stays cheap; a large input is counted once when it is loaded.
    fn refresh_input_stats(&mut self) {
        self.input_stats = match &self.large_input {
            Some(large) => InputStats::of_text(&large.text),
            None => {
                let mut stats = InputStats {
                    bytes: 0,
                    lines: self.input.line_count().max(1),
                    blank: true,
                };
                let mut lines = self.input.lines().peekable();
                while let Some(line) = lines.next() {
                    stats.bytes += line.text.len();
                    stats.blank &= line.text.trim().is_empty();
                    if lines.peek().is_some() {
                        stats.bytes += line.ending.as_str().len().max(1);
                    }
                }
                stats
            }
        };
        self.refresh_cursor();
        self.refresh_find();
    }

    /// Converts the editor's cursor (line, byte offset in the line) to the 1-based line and
    /// character column shown in the status bar.
    fn refresh_cursor(&mut self) {
        if self.large_input.is_some() {
            self.cursor = None;
            return;
        }
        let at = self.input.cursor().position;
        let column = self.input.line(at.line).map_or(0, |line| {
            let mut end = at.column.min(line.text.len());
            while !line.text.is_char_boundary(end) {
                end -= 1;
            }
            line.text[..end].chars().count()
        });
        self.cursor = Some((at.line + 1, column + 1));
    }

    /// Tokens of the theme in use (Midnight Dark or Cloud Light).
    pub fn tokens(&self) -> &'static Tokens {
        self.theme.tokens(self.shell.os_mode)
    }

    pub fn iced_theme(&self) -> iced::Theme {
        self.tokens().theme()
    }

    /// The selected tool's registry entry.
    pub fn tool(&self) -> &'static tools::Tool {
        tools::tool(self.shell.tool)
    }

    /// The output was produced by an operation of another tool than the selected one.
    pub fn output_from_other_tool(&self) -> bool {
        use tools::Focus;
        let Some(out) = &self.output else {
            return false;
        };
        match (self.tool().focus, out.producer) {
            (Focus::Run(op), Activity::Transform(done)) => op != done,
            (Focus::Convert(f) | Focus::Generate(f), Activity::Transform(Operation::Convert)) => {
                out.extension != f.file_extension()
            }
            (Focus::Query, Activity::Query) | (Focus::Compare, Activity::Compare) => false,
            (
                Focus::Lines,
                Activity::Transform(
                    Operation::ValidateLines
                    | Operation::MinifyLines
                    | Operation::Import(InputFormat::JsonLines),
                ),
            ) => false,
            (Focus::Import(f), Activity::Transform(Operation::Import(done))) => f != done,
            (Focus::Patch, Activity::Patch) | (Focus::Redact, Activity::Redact) => false,
            (Focus::Tree, _) => false,
            _ => true,
        }
    }

    pub fn output_is_stale(&self) -> bool {
        self.output
            .as_ref()
            .is_some_and(|o| o.revision != self.input_revision)
    }

    pub fn title(&self) -> String {
        let name = self
            .input_path
            .as_deref()
            .and_then(Path::file_name)
            .map_or_else(
                || "Untitled".to_string(),
                |n| n.to_string_lossy().into_owned(),
            );
        let dirty = if self.input_dirty { " •" } else { "" };
        format!("{name}{dirty} — SyntaxDesk")
    }

    fn set_status(&mut self, level: StatusLevel, text: impl Into<String>) {
        self.status = Some(Status {
            level,
            text: text.into(),
        });
    }

    fn current_input(&self) -> String {
        match &self.large_input {
            Some(large) => large.text.as_ref().clone(),
            None => self.input.text(),
        }
    }

    fn input_changed(&mut self) {
        self.input_revision += 1;
        self.input_dirty = true;
        self.refresh_input_stats();
        // A diagnostic about the old text no longer applies.
        if matches!(
            self.status,
            Some(Status {
                level: StatusLevel::Error,
                ..
            })
        ) {
            self.status = None;
        }
    }

    /// Handles `message` and returns the side effect to run. Any change to a remembered
    /// preference also schedules a (debounced) save.
    pub fn update(&mut self, message: Message) -> Effect {
        let effect = match message {
            Message::PreferencesDue => self.preferences_due(),
            Message::PreferencesSaved { generation, result } => {
                self.preferences_saved(generation, result)
            }
            Message::ModifiersChanged(modifiers) => {
                self.shift_held = modifiers.shift();
                Effect::None
            }
            message => self.handle(message),
        };
        self.track_preferences(effect)
    }

    fn handle(&mut self, message: Message) -> Effect {
        // While a confirmation is open only dialog answers and background
        // completions are processed; everything else waits for an answer.
        if self.confirm.is_some()
            && !matches!(
                message,
                Message::ConfirmAccepted
                    | Message::ConfirmDismissed
                    | Message::Escape
                    | Message::Enter
                    | Message::KeyPressed(..)
                    | Message::JobFinished { .. }
                    | Message::TreeBuilt { .. }
                    | Message::CompareFinished { .. }
                    | Message::CompareFileLoaded(_)
                    | Message::FileLoaded(_)
                    | Message::Saved { .. }
                    | Message::OutputAction(_)
                    | Message::TreeScrolled { .. }
                    | Message::CloseRequested(_)
                    | Message::UpdateChecked { .. }
                    | Message::UpdateLinkOpened(_)
                    | Message::WindowResized(_)
                    | Message::SystemThemeChanged(_)
                    | Message::PaneResized(..)
                    | Message::CloseMenus
            )
        {
            return Effect::None;
        }
        // The update dialog is modal as well: only its own messages, keys and
        // background completions get through.
        if self.confirm.is_none()
            && self.update_dialog.is_some()
            && !matches!(
                message,
                Message::HelpSelected(_)
                    | Message::UpdateCheckRequested
                    | Message::UpdatePrereleasesToggled(_)
                    | Message::UpdateInstructions(_)
                    | Message::UpdateChecked { .. }
                    | Message::UpdateOpenLink(_)
                    | Message::UpdateLinkOpened(_)
                    | Message::UpdateCopy(_)
                    | Message::UpdateDialogClosed
                    | Message::Escape
                    | Message::Enter
                    | Message::KeyPressed(..)
                    | Message::JobFinished { .. }
                    | Message::TreeBuilt { .. }
                    | Message::CompareFinished { .. }
                    | Message::CompareFileLoaded(_)
                    | Message::FileLoaded(_)
                    | Message::Saved { .. }
                    | Message::OutputAction(_)
                    | Message::TreeScrolled { .. }
                    | Message::CloseRequested(_)
                    | Message::WindowResized(_)
                    | Message::SystemThemeChanged(_)
                    | Message::PaneResized(..)
                    | Message::CloseMenus
            )
        {
            return Effect::None;
        }
        // So are the settings and shortcuts dialogs of the shell.
        if self.confirm.is_none()
            && self.update_dialog.is_none()
            && self.shell.dialog.is_some()
            && !matches!(
                message,
                Message::CloseDialog
                    | Message::ThemeSelected(_)
                    | Message::IndentSelected(_)
                    | Message::CustomIndentChosen
                    | Message::CustomIndentSelected(_)
                    | Message::ResetPreferences
                    | Message::SortKeysToggled(_)
                    | Message::CsvFormulaSelected(_)
                    | Message::Escape
                    | Message::Enter
                    | Message::KeyPressed(..)
                    | Message::JobFinished { .. }
                    | Message::TreeBuilt { .. }
                    | Message::CompareFinished { .. }
                    | Message::CompareFileLoaded(_)
                    | Message::FileLoaded(_)
                    | Message::Saved { .. }
                    | Message::OutputAction(_)
                    | Message::TreeScrolled { .. }
                    | Message::CloseRequested(_)
                    | Message::WindowResized(_)
                    | Message::SystemThemeChanged(_)
                    | Message::PaneResized(..)
                    | Message::CloseMenus
            )
        {
            return Effect::None;
        }

        match message {
            // Handled by `update` before any dialog or confirmation can hold them back.
            Message::PreferencesDue
            | Message::PreferencesSaved { .. }
            | Message::ModifiersChanged(_) => Effect::None,
            Message::InputAction(action) => {
                if self.large_input.is_some() {
                    // Large-file preview is read-only; allow scrolling/selection.
                    if !action.is_edit() {
                        self.input.perform(action);
                    }
                    return Effect::None;
                }
                let is_edit = action.is_edit();
                self.input.perform(action);
                if is_edit {
                    self.input_changed();
                } else {
                    self.refresh_cursor();
                }
                Effect::None
            }
            Message::OutputAction(action) => {
                if !action.is_edit() {
                    self.output_view.perform(action);
                }
                Effect::None
            }
            Message::Run(op) => self.start(op),
            Message::RunRedact => self.start_redact(),
            Message::RedactKeysChanged(text) => {
                self.redact.keys = text;
                Effect::None
            }
            Message::RedactPathChanged(text) => {
                self.redact.path = text;
                Effect::None
            }
            Message::RedactReplacementChanged(text) => {
                self.redact.replacement = text;
                Effect::None
            }
            Message::RedactCaseToggled(on) => {
                self.redact.case_sensitive = on;
                Effect::None
            }
            Message::CsvDelimiterSelected(delimiter) => {
                self.settings.csv.delimiter = delimiter;
                Effect::None
            }
            Message::CsvHeaderToggled(on) => {
                self.settings.csv.no_header = !on;
                Effect::None
            }
            Message::CsvTypesToggled(on) => {
                self.settings.csv.infer_types = on;
                Effect::None
            }
            Message::PatchKindSelected(kind) => {
                self.settings.patch = kind;
                Effect::None
            }
            Message::UseOutputAsInput => self.use_output_as_input(),
            Message::FindOpen(replace) => self.open_find(replace),
            Message::FindQueryChanged(query) => {
                if let Some(find) = &mut self.find {
                    find.query = query;
                }
                self.refresh_find();
                self.select_match_from_cursor();
                Effect::None
            }
            Message::FindReplacementChanged(text) => {
                if let Some(find) = &mut self.find {
                    find.replacement = text;
                }
                Effect::None
            }
            Message::FindCaseToggled(on) => {
                if let Some(find) = &mut self.find {
                    find.case_sensitive = on;
                }
                self.refresh_find();
                self.select_match_from_cursor();
                Effect::None
            }
            Message::FindSubmitted => {
                self.step_match(!self.shift_held);
                Effect::None
            }
            Message::FindNext => {
                self.step_match(true);
                Effect::None
            }
            Message::FindPrevious => {
                self.step_match(false);
                Effect::None
            }
            Message::ReplaceCurrent => {
                self.replace_current();
                Effect::None
            }
            Message::ReplaceAllRequested => {
                self.request_replace_all();
                Effect::None
            }
            Message::FindClose => {
                self.find = None;
                Effect::None
            }
            Message::QueryChanged(text) => {
                self.query_text = text;
                Effect::None
            }
            Message::QueryPathsToggled(on) => {
                self.query_paths = on;
                Effect::None
            }
            Message::RunQuery => self.start_query(),
            Message::ShowTree => {
                // Only the Formatter (Tree tab) and the Tree Viewer show the tree; from any other
                // workspace this deliberate action opens the Tree Viewer.
                if !matches!(self.shell.tool, ToolId::Formatter | ToolId::TreeViewer) {
                    self.shell.tool = ToolId::TreeViewer;
                }
                self.start_tree()
            }
            Message::TreeBuilt { id, result } => {
                self.finish_tree(id, result);
                Effect::None
            }
            Message::TreeToggle(id) => {
                if let Some(tree) = &mut self.tree {
                    tree.toggle(&id);
                }
                Effect::None
            }
            Message::TreeShowMore(id) => {
                if let Some(tree) = &mut self.tree {
                    tree.show_more(&id);
                }
                Effect::None
            }
            Message::TreeCollapseAll => {
                if let Some(tree) = &mut self.tree {
                    tree.collapse_all();
                }
                Effect::None
            }
            Message::TreeScrolled { offset, height } => {
                if let Some(tree) = &mut self.tree {
                    tree.scrolled(offset, height);
                }
                Effect::None
            }
            Message::DiffViewSelected(view) => {
                self.diff_view = view;
                if self
                    .output
                    .as_ref()
                    .is_some_and(|o| o.producer == Activity::Compare)
                {
                    self.show_comparison();
                }
                Effect::None
            }
            Message::ShowPane(pane) => {
                if pane == RightPane::Tree && (self.tree.is_none() || self.tree_is_stale()) {
                    return self.start_tree();
                }
                self.right_pane = pane;
                Effect::None
            }
            Message::CompareFileRequested => {
                if self.can_compare() {
                    Effect::CompareDialog
                } else {
                    Effect::None
                }
            }
            Message::PatchFileRequested => {
                if self.can_compare() {
                    Effect::PatchDialog
                } else {
                    Effect::None
                }
            }
            Message::ComparePicked(None) => Effect::None,
            Message::ComparePicked(Some(path)) => {
                self.set_status(StatusLevel::Info, format!("Reading {}…", path.display()));
                Effect::ReadCompareFile(path)
            }
            Message::CompareFileLoaded(result) => match result {
                Ok(loaded) => {
                    let name = loaded.path.file_name().map_or_else(
                        || loaded.path.display().to_string(),
                        |n| n.to_string_lossy().into_owned(),
                    );
                    self.start_second(name, loaded.text.as_ref().clone())
                }
                Err(e) => {
                    self.set_status(
                        StatusLevel::Error,
                        format!("Could not open the comparison file: {e}"),
                    );
                    Effect::None
                }
            },
            Message::CompareClipboardRequested => {
                if self.can_compare() {
                    Effect::ReadClipboardForCompare
                } else {
                    Effect::None
                }
            }
            Message::CompareClipboard(None) => {
                self.set_status(
                    StatusLevel::Error,
                    "The clipboard is empty, holds no text, or could not be read.",
                );
                Effect::None
            }
            Message::CompareClipboard(Some(text)) => {
                self.start_second("clipboard text".into(), text)
            }
            Message::CompareFinished { id, result } => {
                self.finish_compare(id, result);
                Effect::None
            }
            Message::JobFinished { id, result } => {
                self.finish(id, result);
                Effect::None
            }
            Message::Cancel => {
                if let Some(job) = self.running.take() {
                    self.set_status(StatusLevel::Info, format!("{} cancelled.", job.op.label()));
                }
                Effect::None
            }
            Message::IndentSelected(indent) => {
                self.settings.indent = indent;
                self.custom_indent = false;
                Effect::None
            }
            Message::ResetPreferences => {
                self.apply_preferences(Preferences::default());
                self.set_status(StatusLevel::Info, "Settings reset to their defaults.");
                Effect::None
            }
            Message::CustomIndentChosen => {
                // Keep the current width; a custom width counts spaces, so Tab starts at 2.
                if self.settings.indent == IndentStyle::Tab {
                    self.settings.indent = IndentStyle::Spaces(2);
                }
                self.custom_indent = true;
                Effect::None
            }
            Message::CustomIndentSelected(n) => {
                // The core decides what is valid (1..=16), so the GUI cannot drift from the CLI.
                if let Ok(indent) = IndentStyle::spaces(n) {
                    self.settings.indent = indent;
                    self.custom_indent = true;
                }
                Effect::None
            }
            Message::SortKeysToggled(on) => {
                self.settings.sort_keys = on;
                Effect::None
            }
            Message::TargetSelected(target) => {
                self.settings.target = target;
                Effect::None
            }
            Message::CsvFormulaSelected(policy) => {
                self.settings.csv_formula = policy;
                Effect::None
            }
            Message::ThemeSelected(theme) => {
                self.theme = theme;
                Effect::None
            }
            Message::OpenRequested => {
                if self.input_dirty {
                    self.confirm = Some(Confirm::DiscardForOpen);
                    Effect::None
                } else {
                    Effect::OpenDialog
                }
            }
            Message::OpenPicked(None) | Message::SavePicked(None) => Effect::None,
            Message::OpenPicked(Some(path)) => {
                self.loading_file = true;
                self.set_status(StatusLevel::Info, format!("Opening {}…", path.display()));
                Effect::ReadFile(path)
            }
            Message::FileLoaded(result) => {
                self.loading_file = false;
                match result {
                    Ok(loaded) => {
                        self.load(loaded);
                        return self.select_tool_for_input();
                    }
                    Err(e) => {
                        self.set_status(StatusLevel::Error, format!("Could not open file: {e}"))
                    }
                }
                Effect::None
            }
            Message::SaveRequested => match &self.output {
                None => {
                    self.set_status(
                        StatusLevel::Info,
                        "Nothing to save yet. Format, minify or convert first.",
                    );
                    Effect::None
                }
                Some(out) => Effect::SaveDialog {
                    suggested_name: self.suggested_name(out.extension),
                },
            },
            Message::SavePicked(Some(path)) => self.write_output(path, false),
            Message::Saved { path, result } => {
                match result {
                    Ok(()) => {
                        self.set_status(StatusLevel::Success, format!("Saved {}.", path.display()))
                    }
                    Err(TaskError::Domain(DomainError::OutputExists { .. })) => {
                        self.confirm = Some(Confirm::Overwrite(path))
                    }
                    Err(e) => self.set_status(
                        StatusLevel::Error,
                        format!("Save failed; any existing file was left unchanged. {e}"),
                    ),
                }
                Effect::None
            }
            Message::CopyOutput => match &self.output {
                Some(out) if !out.full.is_empty() => {
                    let text = Arc::clone(&out.full);
                    self.set_status(
                        StatusLevel::Success,
                        format!(
                            "Copied {} to the clipboard.",
                            human_bytes(text.len() as u64)
                        ),
                    );
                    Effect::CopyToClipboard(text)
                }
                _ => {
                    self.set_status(StatusLevel::Info, "Nothing to copy: the output is empty.");
                    Effect::None
                }
            },
            Message::PasteRequested => Effect::ReadClipboard,
            Message::Pasted(None) => {
                self.set_status(
                    StatusLevel::Error,
                    "The clipboard is empty, holds no text, or could not be read.",
                );
                Effect::None
            }
            // Toolbar Paste REPLACES the whole input. Inserting at the cursor
            // (the old behavior) spliced a second document into the middle of
            // the first whenever the hidden cursor sat mid-document. Cmd/Ctrl+V
            // inside the editor keeps normal insert-at-cursor semantics.
            Message::Pasted(Some(text)) => {
                if text.is_empty() {
                    self.set_status(
                        StatusLevel::Info,
                        "The clipboard text is empty; input unchanged.",
                    );
                } else if self.current_input() == text {
                    // Idempotent: a repeated or double-clicked Paste never
                    // duplicates content or asks a pointless question.
                    self.set_status(
                        StatusLevel::Info,
                        "The input already matches the clipboard text.",
                    );
                } else if self.input_dirty && !self.input_is_empty() {
                    self.confirm = Some(Confirm::ReplaceWithPaste(Arc::new(text)));
                } else {
                    self.replace_input_with_paste(&text);
                }
                Effect::None
            }
            Message::NewRequested => {
                if self.input_dirty {
                    self.confirm = Some(Confirm::DiscardForNew);
                } else {
                    self.clear();
                }
                Effect::None
            }
            Message::CloseRequested(id) => {
                if self.input_dirty {
                    self.confirm = Some(Confirm::DiscardForClose(id));
                    Effect::None
                } else {
                    self.close_window(id)
                }
            }
            Message::ConfirmAccepted | Message::Enter => match self.confirm.take() {
                // The edits stay (and stay marked unsaved) until a file is
                // actually loaded, so cancelling the dialog loses nothing.
                Some(Confirm::DiscardForOpen) => Effect::OpenDialog,
                Some(Confirm::DiscardForNew) => {
                    self.clear();
                    Effect::None
                }
                Some(Confirm::DiscardForClose(id)) => self.close_window(id),
                Some(Confirm::Overwrite(path)) => self.write_output(path, true),
                Some(Confirm::ReplaceWithPaste(text)) => {
                    self.replace_input_with_paste(&text);
                    Effect::None
                }
                Some(Confirm::ReplaceWithOutput(text)) => {
                    self.replace_input_with_output(&text);
                    Effect::None
                }
                Some(Confirm::ReplaceAll(_)) => {
                    self.replace_all();
                    Effect::None
                }
                None => Effect::None,
            },
            Message::ConfirmDismissed => {
                self.confirm = None;
                Effect::None
            }
            Message::Escape => {
                if self.confirm.take().is_some()
                    || self.update_dialog.take().is_some()
                    || self.shell.dialog.take().is_some()
                    || self.shell.open_menu.take().is_some()
                {
                    return Effect::None;
                }
                // Then the Find bar, before a running operation is cancelled.
                if self.find.take().is_some() {
                    return Effect::None;
                }
                if self.running.is_some() {
                    return self.update(Message::Cancel);
                }
                Effect::None
            }
            Message::KeyPressed(key, modifiers) => match crate::shortcuts::map(&key, modifiers) {
                Some(Message::Escape) => self.update(Message::Escape),
                Some(mapped) => {
                    // A shortcut acts directly; an open menu would be out of date.
                    self.shell.open_menu = None;
                    self.update(mapped)
                }
                None => Effect::None,
            },
            Message::DismissStatus => {
                self.status = None;
                Effect::None
            }
            Message::HelpSelected(item) => {
                self.update_dialog.get_or_insert_with(UpdateDialog::default);
                match item {
                    HelpItem::About => Effect::None,
                    HelpItem::CheckForUpdates => self.start_update_check(),
                }
            }
            Message::UpdateCheckRequested => self.start_update_check(),
            Message::UpdatePrereleasesToggled(on) => {
                if let Some(d) = &mut self.update_dialog
                    && d.check != UpdateCheck::Checking
                {
                    d.include_prereleases = on;
                }
                Effect::None
            }
            Message::UpdateInstructions(show) => {
                if let Some(d) = &mut self.update_dialog
                    && matches!(&d.check, UpdateCheck::Done(r) if r.update_available())
                {
                    d.instructions = show;
                    d.notice = None;
                }
                Effect::None
            }
            Message::UpdateChecked { id, result } => {
                // A closed dialog or a newer check makes this result stale.
                if let Some(d) = &mut self.update_dialog
                    && d.check_id == id
                    && d.check == UpdateCheck::Checking
                {
                    d.check = match result {
                        Ok(report) => UpdateCheck::Done(report),
                        Err(e) => UpdateCheck::Failed(e),
                    };
                }
                Effect::None
            }
            Message::UpdateOpenLink(url) => {
                let Some(d) = &mut self.update_dialog else {
                    return Effect::None;
                };
                if (url.starts_with(RELEASE_PAGE_PREFIX) || url == UPDATE_GUIDE)
                    && !url.chars().any(char::is_whitespace)
                {
                    d.notice = None;
                    Effect::OpenLink(url)
                } else {
                    d.notice = Some((
                        "That address is not a SyntaxDesk release page; it was not opened.".into(),
                        true,
                    ));
                    Effect::None
                }
            }
            Message::UpdateLinkOpened(result) => {
                if let Some(d) = &mut self.update_dialog {
                    d.notice = Some(match result {
                        Ok(()) => ("Opened in your web browser.".into(), false),
                        Err(e) => (format!("{e}. Use \"Copy link\" instead."), true),
                    });
                }
                Effect::None
            }
            Message::UpdateCopy(text) => {
                if let Some(d) = &mut self.update_dialog {
                    d.notice = Some(("Copied to the clipboard.".into(), false));
                }
                Effect::CopyToClipboard(Arc::new(text))
            }
            Message::UpdateDialogClosed => {
                self.update_dialog = None;
                Effect::None
            }
            message @ (Message::SelectTool(_)
            | Message::SearchChanged(_)
            | Message::SearchSubmitted
            | Message::FocusSearch
            | Message::ToggleSidebar
            | Message::ToggleCategory(_)
            | Message::ToggleMenu(_)
            | Message::CloseMenus
            | Message::MenuAction(_)
            | Message::ConvertTo(_)
            | Message::PaneResized(..)
            | Message::WindowResized(_)
            | Message::SystemThemeChanged(_)
            | Message::ToggleTheme
            | Message::ShowDialog(_)
            | Message::CloseDialog
            | Message::ExitRequested
            | Message::SelectAllInput) => self.update_shell(message),
        }
    }

    /// Transitions of the application shell. Switching tools, searching, menus and layout
    /// never change the input, its unsaved state, the output or a running operation.
    fn update_shell(&mut self, message: Message) -> Effect {
        match message {
            Message::SelectTool(id) => {
                self.shell.tool = id;
                // A converter or generator stands for its format: Convert (and
                // Cmd/Ctrl+Shift+E) then produce that format.
                if let Some(target) = tools::tool(id).focus.target()
                    && self.targets.contains(&target)
                {
                    return self.update(Message::TargetSelected(target));
                }
            }
            Message::SearchChanged(text) => self.shell.search = text,
            Message::SearchSubmitted => {
                let first = tools::search(&self.shell.search).next().map(|t| t.id);
                if let Some(first) = first {
                    return self.update(Message::SelectTool(first));
                }
            }
            Message::FocusSearch => {
                self.shell.open_menu = None;
                self.shell.open_sidebar();
                return Effect::FocusSearch;
            }
            Message::ToggleSidebar => self.shell.toggle_sidebar(),
            Message::ToggleCategory(category) => self.shell.toggle_category(category),
            Message::ToggleMenu(menu) => self.shell.toggle_menu(menu),
            Message::CloseMenus => self.shell.open_menu = None,
            Message::MenuAction(inner) => {
                self.shell.open_menu = None;
                return self.update(*inner);
            }
            Message::ConvertTo(target) => {
                if self.targets.contains(&target) {
                    self.settings.target = target;
                    return self.start(Operation::Convert);
                }
            }
            Message::PaneResized(_, ratio) => self.shell.set_split(ratio),
            Message::WindowResized(size) => self.shell.resized(size),
            Message::SystemThemeChanged(mode) => self.shell.os_mode = mode,
            Message::ToggleTheme => {
                self.theme = if self.tokens().is_dark {
                    ThemeChoice::Light
                } else {
                    ThemeChoice::Dark
                };
            }
            Message::ShowDialog(dialog) => {
                self.shell.open_menu = None;
                self.shell.dialog = Some(dialog);
            }
            Message::CloseDialog => self.shell.dialog = None,
            Message::ExitRequested => return Effect::RequestClose,
            Message::SelectAllInput => {
                self.input.perform(text_editor::Action::SelectAll);
                self.refresh_cursor();
            }
            // Every other message is handled by `update` itself.
            _ => {}
        }
        Effect::None
    }

    /// Starts an update check from the dialog (opening it if needed). Only
    /// one check runs at a time.
    fn start_update_check(&mut self) -> Effect {
        let id = self.next_job_id;
        let dialog = self.update_dialog.get_or_insert_with(UpdateDialog::default);
        if dialog.check == UpdateCheck::Checking {
            return Effect::None;
        }
        self.next_job_id += 1;
        dialog.check = UpdateCheck::Checking;
        dialog.check_id = id;
        dialog.notice = None;
        dialog.instructions = false;
        Effect::CheckForUpdates {
            id,
            channel: dialog.channel(),
        }
    }

    /// Checks that a job can start and registers it as running. Returns the
    /// job id, or `None` (with an explanatory status) when it cannot start.
    fn begin(&mut self, activity: Activity) -> Option<u64> {
        if self.loading_file {
            self.set_status(
                StatusLevel::Info,
                "Please wait until the file has finished loading.",
            );
            return None;
        }
        if self.input_is_empty() && !accepts_empty_input(activity) {
            self.set_status(StatusLevel::Info, "Type, paste or open some JSON first.");
            return None;
        }
        let id = self.next_job_id;
        self.next_job_id += 1;
        // A newer request supersedes any running one; its result will be ignored.
        self.running = Some(Running {
            id,
            op: activity,
            revision: self.input_revision,
            target: self.settings.target,
            started: Instant::now(),
        });
        self.set_status(StatusLevel::Info, format!("{}…", activity.label()));
        Some(id)
    }

    fn start(&mut self, op: Operation) -> Effect {
        match self.begin(Activity::Transform(op)) {
            Some(id) => Effect::Process {
                id,
                op,
                settings: self.settings,
                input: self.current_input(),
            },
            None => Effect::None,
        }
    }

    /// Validates the query on the UI thread (cheap, bounded length) so a typo
    /// is reported at once, then evaluates it on a worker thread.
    fn start_query(&mut self) -> Effect {
        // Surrounding blanks are a typing artifact in a text box; RFC 9535
        // itself does not allow them (the CLI is strict).
        let text = self.query_text.trim();
        if text.is_empty() {
            self.set_status(
                StatusLevel::Info,
                "Type a JSONPath query first, for example $.items[*].name",
            );
            return Effect::None;
        }
        let query = match JsonPathQuery::parse(text) {
            Ok(q) => q,
            Err(e) => {
                self.set_status(StatusLevel::Error, e.to_string());
                return Effect::None;
            }
        };
        match self.begin(Activity::Query) {
            Some(id) => Effect::Query {
                id,
                query,
                options: QueryOptions {
                    indent: self.settings.indent,
                    sort_keys: self.settings.sort_keys,
                    with_paths: self.query_paths,
                },
                input: self.current_input(),
            },
            None => Effect::None,
        }
    }

    /// Accepts the result of job `id` if it is still the current job and the
    /// input has not changed since it started; otherwise explains and returns
    /// `None`. Every background job goes through this, so no stale result can
    /// ever replace newer state (Task 1073).
    fn accept(&mut self, id: u64) -> Option<Running> {
        // Cancelled or superseded: never touch state with an old result.
        let job = self.running.as_ref().filter(|j| j.id == id).cloned()?;
        self.running = None;
        if job.revision != self.input_revision {
            self.set_status(
                StatusLevel::Info,
                format!(
                    "The input changed while {} was running; result discarded. Run it again.",
                    job.op.label().to_lowercase()
                ),
            );
            return None;
        }
        Some(job)
    }

    fn finish(&mut self, id: u64, result: Result<Arc<CommandOutput>, TaskError>) {
        let Some(job) = self.accept(id) else {
            return;
        };
        let elapsed = format_duration(job.started.elapsed());
        if job.op == Activity::Transform(Operation::Validate) {
            self.validation = validation_of(&result, job.revision);
        }
        match result {
            Err(e) => self.set_status(StatusLevel::Error, e.to_string()),
            Ok(output) => match output.as_ref() {
                CommandOutput::Valid(report) => {
                    self.set_status(
                        StatusLevel::Success,
                        format!("Valid JSON (top-level {}).", report.kind),
                    );
                }
                CommandOutput::Text(text) => {
                    let (label, extension, language) = match job.op {
                        Activity::Transform(Operation::Convert) => (
                            job.target.display_name().to_string(),
                            job.target.file_extension(),
                            Language::of(job.target),
                        ),
                        Activity::Transform(Operation::MinifyLines) => {
                            ("JSON Lines".to_string(), "jsonl", Language::Json)
                        }
                        Activity::Patch => ("Patched JSON".to_string(), "json", Language::Json),
                        _ => ("JSON".to_string(), "json", Language::Json),
                    };
                    self.set_output(Arc::new(text.clone()), label, extension, language, job.op);
                    let note = self.truncation_note();
                    self.set_status(
                        StatusLevel::Success,
                        format!("{} done in {elapsed}.{note}", job.op.label()),
                    );
                }
                CommandOutput::Lines(report) => {
                    self.set_status(
                        StatusLevel::Success,
                        format!(
                            "Valid JSON Lines ({}).",
                            plural(report.records, "record", "records")
                        ),
                    );
                }
                CommandOutput::Repair(report) => {
                    self.set_output(
                        Arc::new(report.text.clone()),
                        format!("Repaired JSON · {}", report.summary()),
                        "json",
                        Language::Json,
                        job.op,
                    );
                    let note = self.truncation_note();
                    let text = if report.repairs.is_empty() {
                        format!("The input is already valid JSON: no repairs needed.{note}")
                    } else {
                        // Locations and kinds only, never content (Task 1129).
                        const SHOWN: usize = 3;
                        let mut list: Vec<String> = report
                            .repairs
                            .iter()
                            .take(SHOWN)
                            .map(ToString::to_string)
                            .collect();
                        if report.repairs.len() > SHOWN {
                            list.push(format!("{} more", report.repairs.len() - SHOWN));
                        }
                        format!(
                            "{} in {elapsed}: {}. Save the output, or use it as the input.{note}",
                            capitalize(&report.summary()),
                            list.join("; ")
                        )
                    };
                    self.set_status(StatusLevel::Success, text);
                }
                CommandOutput::Redact(report) => {
                    let count = plural(report.redacted, "value", "values");
                    self.set_output(
                        Arc::new(report.text.clone()),
                        format!("Redacted JSON · {count}"),
                        "json",
                        Language::Json,
                        job.op,
                    );
                    let note = self.truncation_note();
                    self.set_status(
                        StatusLevel::Success,
                        format!("Redacted {count} in {elapsed}.{note}"),
                    );
                }
                CommandOutput::Query(report) => {
                    let matches = plural(report.matches, "match", "matches");
                    self.set_output(
                        Arc::new(report.text.clone()),
                        format!("JSONPath query · {matches}"),
                        "json",
                        Language::Json,
                        job.op,
                    );
                    let note = self.truncation_note();
                    self.set_status(
                        StatusLevel::Success,
                        format!("Query found {matches} in {elapsed}.{note}"),
                    );
                }
            },
        }
    }

    /// The second document arrived (file or clipboard): the JSON Patch tool applies it as a
    /// patch, every other tool compares with it.
    fn start_second(&mut self, name: String, text: String) -> Effect {
        if self.shell.tool == ToolId::Patch {
            self.start_patch(name, text)
        } else {
            self.start_compare(name, text)
        }
    }

    /// Applies `patch` to the input on a worker thread (Task 1130).
    fn start_patch(&mut self, patch_name: String, patch: String) -> Effect {
        match self.begin(Activity::Patch) {
            Some(id) => Effect::Patch {
                id,
                document: self.current_input(),
                patch,
                patch_name,
                kind: self.settings.patch,
                format: FormatOptions {
                    indent: self.settings.indent,
                    sort_keys: self.settings.sort_keys,
                },
            },
            None => Effect::None,
        }
    }

    /// Checks the JSON Redact boxes on the UI thread (a bad query is reported at once), then
    /// redacts on a worker thread (Task 1131).
    fn start_redact(&mut self) -> Effect {
        let keys: Vec<String> = self
            .redact
            .keys
            .split(',')
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .map(str::to_string)
            .collect();
        let path = self.redact.path.trim();
        let paths = if path.is_empty() {
            Vec::new()
        } else {
            match JsonPathQuery::parse(path) {
                Ok(q) => vec![q],
                Err(e) => {
                    self.set_status(StatusLevel::Error, e.to_string());
                    return Effect::None;
                }
            }
        };
        if keys.is_empty() && paths.is_empty() {
            self.set_status(
                StatusLevel::Info,
                "Enter the keys to redact (for example password, token) or a JSONPath query.",
            );
            return Effect::None;
        }
        match self.begin(Activity::Redact) {
            Some(id) => Effect::Redact {
                id,
                options: RedactOptions {
                    keys,
                    paths,
                    replacement: self.redact.replacement.clone(),
                    case_sensitive: self.redact.case_sensitive,
                    format: FormatOptions {
                        indent: self.settings.indent,
                        sort_keys: self.settings.sort_keys,
                    },
                },
                input: self.current_input(),
            },
            None => Effect::None,
        }
    }

    /// The output of JSON Repair that still matches the input, if any.
    pub fn repaired_output(&self) -> Option<&Arc<String>> {
        self.output
            .as_ref()
            .filter(|o| {
                o.producer == Activity::Transform(Operation::Repair)
                    && o.revision == self.input_revision
            })
            .map(|o| &o.full)
    }

    /// JSON Repair's deliberate "Use as input": the repaired JSON replaces the input (asking
    /// first when the input has unsaved edits). Nothing changes on its own.
    fn use_output_as_input(&mut self) -> Effect {
        if self.running.is_some() || self.loading_file {
            return Effect::None;
        }
        let Some(text) = self.repaired_output().cloned() else {
            self.set_status(
                StatusLevel::Info,
                "Repair the current input first; the input changed since the last repair.",
            );
            return Effect::None;
        };
        if self.current_input() == *text {
            self.set_status(StatusLevel::Info, "The input is already the repaired JSON.");
        } else if self.input_dirty {
            self.confirm = Some(Confirm::ReplaceWithOutput(text));
        } else {
            self.replace_input_with_output(&text);
        }
        Effect::None
    }

    /// Replaces the input with the repaired JSON. The file name stays (the title marks the
    /// input as changed); Save writes the output, so nothing is overwritten implicitly.
    fn replace_input_with_output(&mut self, text: &str) {
        let path = self.input_path.clone();
        self.replace_input_with_paste(text);
        self.input_path = path;
        self.set_status(
            StatusLevel::Success,
            format!(
                "Replaced the input with the repaired JSON ({}).",
                human_bytes(text.len() as u64)
            ),
        );
    }

    /// After opening a JSON Lines, CSV or YAML file, show the tool that reads it, unless the
    /// selected tool already does. JSON files keep the selected tool.
    fn select_tool_for_input(&mut self) -> Effect {
        let Some(name) = self
            .input_path
            .as_deref()
            .and_then(Path::file_name)
            .and_then(|n| n.to_str())
        else {
            return Effect::None;
        };
        let wanted = match InputFormat::from_file_name(name) {
            InputFormat::Json => return Effect::None,
            InputFormat::JsonLines => ToolId::JsonLines,
            InputFormat::Csv => ToolId::FromCsv,
            InputFormat::Yaml => ToolId::FromYaml,
        };
        if self.shell.tool == wanted {
            return Effect::None;
        }
        self.shell.tool = wanted;
        if let Some(status) = &mut self.status {
            status
                .text
                .push_str(&format!(" Showing {}.", tools::tool(wanted).name));
        }
        Effect::None
    }

    /// Opens the Find bar (Task 1137). The input must be editable: the read-only preview of a
    /// large file is not searched. A one-line selection becomes the query.
    fn open_find(&mut self, replace: bool) -> Effect {
        if self.large_input.is_some() {
            self.set_status(
                StatusLevel::Info,
                format!(
                    "Find and Replace work on editable input (up to {}); this file is a \
                     read-only preview.",
                    human_bytes(EDITOR_MAX_BYTES as u64)
                ),
            );
            return Effect::None;
        }
        let selected = self
            .input
            .selection()
            .filter(|s| !s.is_empty() && !s.contains(['\n', '\r']));
        let find = self.find.get_or_insert_with(Find::default);
        find.replace |= replace;
        if let Some(selected) = selected {
            find.query = selected;
        }
        self.refresh_find();
        self.select_match_from_cursor();
        Effect::FocusFind
    }

    /// Recomputes the matches after the query, the options or the input changed. The selected
    /// match stays selected when it still exists.
    fn refresh_find(&mut self) {
        if self.large_input.is_some() {
            self.find = None;
        }
        let Some(find) = &mut self.find else {
            return;
        };
        let previous = find.current.and_then(|i| find.matches.get(i).copied());
        find.matches.clear();
        find.capped = false;
        'lines: for (line, text) in self.input.lines().enumerate() {
            for (start, end) in find_in_line(&text.text, &find.query, find.case_sensitive) {
                if find.matches.len() == MAX_FIND_MATCHES {
                    find.capped = true;
                    break 'lines;
                }
                find.matches.push(FindMatch { line, start, end });
            }
        }
        find.current = previous.and_then(|p| find.matches.iter().position(|m| *m == p));
    }

    /// Selects the first match at or after the cursor (wrapping to the first match).
    fn select_match_from_cursor(&mut self) {
        let cursor = self.input.cursor();
        let from = cursor.selection.map_or(cursor.position, |s| {
            if (s.line, s.column) < (cursor.position.line, cursor.position.column) {
                s
            } else {
                cursor.position
            }
        });
        let Some(find) = &mut self.find else {
            return;
        };
        find.current = (!find.matches.is_empty()).then(|| {
            find.matches
                .iter()
                .position(|m| (m.line, m.start) >= (from.line, from.column))
                .unwrap_or(0)
        });
        self.show_current_match();
    }

    /// Selects the next (or previous) match, wrapping around.
    fn step_match(&mut self, forward: bool) {
        let Some(find) = &mut self.find else {
            return;
        };
        let count = find.matches.len();
        if count == 0 {
            return;
        }
        find.current = Some(match (find.current, forward) {
            (None, true) => 0,
            (None, false) => count - 1,
            (Some(i), true) => (i + 1) % count,
            (Some(i), false) => (i + count - 1) % count,
        });
        self.show_current_match();
    }

    /// Selects the current match in the editor, which scrolls it into view.
    fn show_current_match(&mut self) {
        let Some(m) = self
            .find
            .as_ref()
            .and_then(|f| f.current.and_then(|i| f.matches.get(i)))
            .copied()
        else {
            return;
        };
        self.input.move_to(text_editor::Cursor {
            position: text_editor::Position {
                line: m.line,
                column: m.end,
            },
            selection: Some(text_editor::Position {
                line: m.line,
                column: m.start,
            }),
        });
        self.refresh_cursor();
    }

    /// Replaces the selected match with the replacement text, then selects the next match.
    fn replace_current(&mut self) {
        if self.running.is_some() || self.loading_file || self.large_input.is_some() {
            return;
        }
        let Some((m, replacement)) = self.find.as_ref().and_then(|f| {
            f.current
                .and_then(|i| f.matches.get(i))
                .map(|m| (*m, f.replacement.clone()))
        }) else {
            self.step_match(true);
            return;
        };
        self.show_current_match();
        self.input
            .perform(text_editor::Action::Edit(if replacement.is_empty() {
                text_editor::Edit::Delete
            } else {
                text_editor::Edit::Paste(Arc::new(replacement.clone()))
            }));
        self.input_changed();
        // Continue after the replacement (a replacement containing the query is not
        // matched again).
        let after = (m.line, m.start + replacement.len());
        if let Some(find) = &mut self.find {
            find.current = (!find.matches.is_empty()).then(|| {
                find.matches
                    .iter()
                    .position(|n| (n.line, n.start) >= after)
                    .unwrap_or(0)
            });
        }
        self.show_current_match();
    }

    /// Asks before Replace All: it cannot be undone.
    fn request_replace_all(&mut self) {
        if self.running.is_some() || self.loading_file || self.large_input.is_some() {
            return;
        }
        let Some(find) = &self.find else {
            return;
        };
        if find.matches.is_empty() {
            self.set_status(StatusLevel::Info, "Nothing to replace: no matches.");
            return;
        }
        let count = if find.capped {
            // Count every match, not just the listed ones.
            self.input
                .lines()
                .map(|l| find_in_line(&l.text, &find.query, find.case_sensitive).len())
                .sum()
        } else {
            find.matches.len()
        };
        self.confirm = Some(Confirm::ReplaceAll(count));
    }

    /// Replaces every match in the input, keeping each line's own line ending.
    fn replace_all(&mut self) {
        let Some(find) = self.find.clone() else {
            return;
        };
        let mut text = String::with_capacity(self.input_stats.bytes);
        let mut replaced = 0;
        let mut lines = self.input.lines().peekable();
        while let Some(line) = lines.next() {
            let mut last = 0;
            for (start, end) in find_in_line(&line.text, &find.query, find.case_sensitive) {
                text.push_str(&line.text[last..start]);
                text.push_str(&find.replacement);
                last = end;
                replaced += 1;
            }
            text.push_str(&line.text[last..]);
            if lines.peek().is_some() {
                text.push_str(match line.ending {
                    text_editor::LineEnding::None => "\n",
                    ending => ending.as_str(),
                });
            }
        }
        drop(lines);
        self.input = text_editor::Content::with_text(&text);
        self.input_changed();
        self.set_status(
            StatusLevel::Success,
            format!("Replaced {}.", plural(replaced, "match", "matches")),
        );
    }

    /// Builds the tree view from the input on a worker thread (Task 1061).
    fn start_tree(&mut self) -> Effect {
        match self.begin(Activity::Tree) {
            Some(id) => Effect::BuildTree {
                id,
                input: self.current_input(),
            },
            None => Effect::None,
        }
    }

    fn finish_tree(&mut self, id: u64, result: Result<Arc<JsonDocument>, TaskError>) {
        let Some(job) = self.accept(id) else {
            return;
        };
        match result {
            Err(e) => self.set_status(StatusLevel::Error, e.to_string()),
            Ok(doc) => {
                let summary = format!(
                    "top-level {} with {}",
                    doc.kind(),
                    plural(outline::child_count(doc.value()), "child", "children")
                );
                self.tree = Some(TreeView::new(doc, job.revision));
                self.right_pane = RightPane::Tree;
                self.set_status(
                    StatusLevel::Success,
                    format!(
                        "Tree view of the input: {summary} (built in {}).",
                        format_duration(job.started.elapsed())
                    ),
                );
            }
        }
    }

    /// A comparison needs a first document (the input) and no running job.
    fn can_compare(&mut self) -> bool {
        if self.running.is_some() || self.loading_file {
            return false;
        }
        if self.input_is_empty() {
            self.set_status(
                StatusLevel::Info,
                "Type, paste or open the first document, then compare it with another.",
            );
            return false;
        }
        true
    }

    /// Compares the input (left) with `right` on a worker thread (Task 1060).
    fn start_compare(&mut self, right_name: String, right: String) -> Effect {
        match self.begin(Activity::Compare) {
            Some(id) => {
                self.compare_with = Some(right_name.clone());
                Effect::Compare {
                    id,
                    left: self.current_input(),
                    right,
                    right_name,
                    indent: self.settings.indent,
                }
            }
            None => Effect::None,
        }
    }

    fn finish_compare(&mut self, id: u64, result: Result<Arc<Comparison>, TaskError>) {
        let Some(job) = self.accept(id) else {
            return;
        };
        let name = self
            .compare_with
            .take()
            .unwrap_or_else(|| "the other document".into());
        match result {
            Err(failure) => self.set_status(StatusLevel::Error, failure.to_string()),
            Ok(reports) => {
                let summary = reports.diff.summary();
                self.comparison = Some(CompareResult {
                    reports,
                    with: name.clone(),
                    revision: job.revision,
                });
                self.show_comparison();
                let note = self.truncation_note();
                self.set_status(
                    StatusLevel::Success,
                    format!(
                        "Compared the input with {name}: {summary} ({}).{note}",
                        format_duration(job.started.elapsed())
                    ),
                );
            }
        }
    }

    /// Puts the selected rendering of the stored comparison in the output. The output keeps
    /// the revision the comparison was made from, so an edited input still marks it stale.
    fn show_comparison(&mut self) {
        let Some(cmp) = self.comparison.clone() else {
            return;
        };
        let summary = cmp.reports.diff.summary();
        let (text, label, extension, language) = match self.diff_view {
            DiffView::Differences => (
                cmp.reports.diff.text.clone(),
                format!("Comparison with {} · {summary}", cmp.with),
                "diff.txt",
                Language::Diff,
            ),
            DiffView::Patch => (
                cmp.reports.patch.text.clone(),
                format!("JSON Patch to {} · {summary}", cmp.with),
                "patch.json",
                Language::Json,
            ),
        };
        self.set_output(
            Arc::new(text),
            label,
            extension,
            language,
            Activity::Compare,
        );
        if let Some(out) = &mut self.output {
            out.revision = cmp.revision;
        }
        self.comparison = Some(cmp);
    }

    fn truncation_note(&self) -> String {
        if self.output.as_ref().is_some_and(|o| o.truncated) {
            format!(
                " Showing the first {}; Save or Copy uses the full output.",
                human_bytes(OUTPUT_PREVIEW_BYTES as u64)
            )
        } else {
            String::new()
        }
    }

    fn set_output(
        &mut self,
        full: Arc<String>,
        label: String,
        extension: &'static str,
        language: Language,
        producer: Activity,
    ) {
        if producer != Activity::Compare {
            // The output no longer shows a comparison.
            self.comparison = None;
        }
        let preview = prefix_at_char_boundary(&full, OUTPUT_PREVIEW_BYTES);
        let truncated = preview.len() < full.len();
        self.output_view = text_editor::Content::with_text(preview);
        self.output = Some(Output {
            full,
            label,
            extension,
            language,
            producer,
            revision: self.input_revision,
            truncated,
        });
        // New output is what the user asked to see.
        self.right_pane = RightPane::Output;
    }

    fn load(&mut self, loaded: Loaded) {
        let size = loaded.text.len();
        if size > EDITOR_MAX_BYTES {
            self.input = text_editor::Content::with_text(prefix_at_char_boundary(
                &loaded.text,
                INPUT_PREVIEW_BYTES,
            ));
            self.large_input = Some(LargeInput {
                text: Arc::clone(&loaded.text),
            });
        } else {
            self.input = text_editor::Content::with_text(&loaded.text);
            self.large_input = None;
        }
        self.input_revision += 1;
        self.input_dirty = false;
        self.refresh_input_stats();
        self.set_status(
            StatusLevel::Success,
            format!(
                "Opened {} ({}).",
                loaded.path.display(),
                human_bytes(size as u64)
            ),
        );
        self.input_path = Some(loaded.path);
    }

    /// Replaces the entire input with clipboard text (toolbar Paste). The
    /// cursor goes to the start of the document; the result is an unsaved,
    /// untitled document. Large text uses the same read-only preview policy
    /// as opening a large file.
    fn replace_input_with_paste(&mut self, text: &str) {
        if text.len() > EDITOR_MAX_BYTES {
            self.input =
                text_editor::Content::with_text(prefix_at_char_boundary(text, INPUT_PREVIEW_BYTES));
            self.large_input = Some(LargeInput {
                text: Arc::new(text.to_string()),
            });
        } else {
            self.input = text_editor::Content::with_text(text);
            self.large_input = None;
        }
        self.input_path = None;
        // Bumping the revision makes any running job's result stale.
        self.input_revision += 1;
        self.input_dirty = true;
        self.refresh_input_stats();
        self.set_status(
            StatusLevel::Success,
            format!(
                "Replaced the input with {} from the clipboard.",
                human_bytes(text.len() as u64)
            ),
        );
    }

    fn clear(&mut self) {
        self.input = text_editor::Content::new();
        self.large_input = None;
        self.input_path = None;
        self.input_revision += 1;
        self.input_dirty = false;
        self.output = None;
        self.output_view = text_editor::Content::new();
        self.running = None;
        self.status = None;
        self.tree = None;
        self.right_pane = RightPane::Output;
        self.compare_with = None;
        self.comparison = None;
        self.validation = None;
        self.refresh_input_stats();
    }

    fn write_output(&mut self, path: PathBuf, overwrite: bool) -> Effect {
        match &self.output {
            Some(out) => {
                let contents = Arc::new(with_trailing_newline(&out.full).into_owned());
                Effect::WriteFile {
                    path,
                    contents,
                    overwrite,
                }
            }
            None => Effect::None,
        }
    }

    fn suggested_name(&self, extension: &str) -> String {
        let stem = self
            .input_path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(
                || "output".to_string(),
                |s| s.to_string_lossy().into_owned(),
            );
        // Never suggest the input file itself as the output name.
        if extension == "json" && self.input_path.is_some() {
            format!("{stem}.formatted.json")
        } else {
            format!("{stem}.{extension}")
        }
    }
}

pub fn prefix_at_char_boundary(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// `1 match`, `3 matches`.
/// What the JSON Validator shows for a finished Validate. A crashed worker is not a verdict
/// about the JSON (ADR 0010), so it leaves no result.
fn validation_of(
    result: &Result<Arc<CommandOutput>, TaskError>,
    revision: u64,
) -> Option<Validation> {
    let outcome = match result {
        Ok(output) => match output.as_ref() {
            CommandOutput::Valid(report) => ValidationOutcome::Valid {
                kind: report.kind.to_string(),
            },
            _ => return None,
        },
        Err(TaskError::Domain(error)) => ValidationOutcome::Invalid {
            message: error.to_string(),
            location: error.location(),
        },
        Err(_) => return None,
    };
    Some(Validation { revision, outcome })
}

pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `text` with its first letter in upper case.
fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn format_duration(d: Duration) -> String {
    if d.as_secs() >= 1 {
        format!("{:.1} s", d.as_secs_f64())
    } else {
        format!("{} ms", d.as_millis())
    }
}

// --- remembered preferences (ADR 0016) ------------------------------------------

impl App {
    /// The current values of the remembered preferences.
    pub fn preferences(&self) -> Preferences {
        Preferences {
            theme: self.theme,
            indent: self.settings.indent,
            sort_keys: self.settings.sort_keys,
            csv_formula: self.settings.csv_formula,
            sidebar_expanded: self.shell.sidebar_expanded,
            split: self.shell.split,
        }
    }

    /// Start-up: applies the preferences read from `path` (before the first frame) and
    /// remembers them as saved. `path == None` turns saving off.
    pub fn restore_preferences(&mut self, path: Option<PathBuf>, loaded: preferences::Loaded) {
        self.apply_preferences(loaded.prefs);
        self.prefs = PreferenceSync {
            path,
            latest: self.preferences(),
            ..PreferenceSync::default()
        };
        if let Some(notice) = loaded.notice {
            self.set_status(StatusLevel::Warning, notice);
        }
    }

    fn apply_preferences(&mut self, prefs: Preferences) {
        self.theme = prefs.theme;
        self.settings.indent = prefs.indent;
        self.custom_indent = !is_preset(prefs.indent);
        self.settings.sort_keys = prefs.sort_keys;
        self.settings.csv_formula = prefs.csv_formula;
        self.shell.sidebar_expanded = prefs.sidebar_expanded;
        self.shell.set_split(prefs.split);
    }

    /// After every message: a changed preference starts the debounce timer (one at a time).
    fn track_preferences(&mut self, effect: Effect) -> Effect {
        let now = self.preferences();
        if now == self.prefs.latest {
            return effect;
        }
        self.prefs.latest = now;
        self.prefs.generation += 1;
        self.prefs.last_change = Some(Instant::now());
        if self.prefs.path.is_none() || self.prefs.timer {
            return effect;
        }
        self.prefs.timer = true;
        effect.and(Effect::PreferencesTimer(PREFERENCES_DEBOUNCE))
    }

    fn preferences_due(&mut self) -> Effect {
        self.prefs.timer = false;
        let quiet = self
            .prefs
            .last_change
            .map_or(PREFERENCES_DEBOUNCE, |t| t.elapsed());
        if quiet < PREFERENCES_DEBOUNCE {
            // Changed again while waiting: wait for the rest of the quiet period.
            self.prefs.timer = true;
            return Effect::PreferencesTimer(PREFERENCES_DEBOUNCE - quiet);
        }
        self.preferences_write()
            .map_or(Effect::None, Effect::SavePreferences)
    }

    /// A save of the latest preferences, unless they are already saved.
    fn preferences_write(&self) -> Option<PreferenceWrite> {
        let path = self.prefs.path.clone()?;
        (self.prefs.generation > self.prefs.saved).then(|| PreferenceWrite {
            path,
            generation: self.prefs.generation,
            contents: self.prefs.latest.to_toml(),
            gate: self.prefs.gate.clone(),
        })
    }

    fn preferences_saved(&mut self, generation: u64, result: Result<bool, TaskError>) -> Effect {
        match result {
            Ok(true) => self.prefs.saved = self.prefs.saved.max(generation),
            Ok(false) => {} // A newer save had already been written.
            Err(e) => self.set_status(
                StatusLevel::Warning,
                format!("Settings were not saved ({e}); the previous settings file is unchanged."),
            ),
        }
        Effect::None
    }

    /// Closes the window, saving preferences first if the last change is not saved yet.
    fn close_window(&self, id: window::Id) -> Effect {
        match self.preferences_write() {
            Some(write) => Effect::SaveThenClose(write, id),
            None => Effect::CloseWindow(id),
        }
    }
}

#[cfg(test)]
mod tests;

/// JSON Lines operations accept an empty or blank editor: empty input is an
/// empty dataset (0 records) and whitespace is a blank record, which the engine
/// reports with its position (docs/SPEC.md §4.14). Every other job needs input.
fn accepts_empty_input(activity: Activity) -> bool {
    matches!(
        activity,
        Activity::Transform(
            Operation::ValidateLines
                | Operation::MinifyLines
                | Operation::Import(InputFormat::JsonLines)
        )
    )
}
