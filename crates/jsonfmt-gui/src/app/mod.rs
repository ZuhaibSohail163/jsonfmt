//! The GUI state machine (Tasks 1030, 1031, 1073, 1074). `App::update` is
//! pure: it mutates state and returns an [`Effect`] describing any side
//! effect; `effects::run_effect` turns effects into iced tasks. This keeps
//! every transition unit-testable without a window (Task 1039).
//!
//! * `state`: value types (status, confirmations, jobs, output) and limits.
//! * `message`: [`Message`] and [`Effect`].
//! * this module: [`App`] and all transitions.

mod message;
mod state;

pub use message::{Effect, Message};
pub use state::*;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::text_editor;
use jsonfmt_core::domain::outline;
use jsonfmt_core::domain::update::RELEASE_PAGE_PREFIX;
use jsonfmt_core::{
    AppContext, CommandOutput, DiffReport, DomainError, JsonDocument, JsonPathQuery, OutputFormat,
    QueryOptions, human_bytes, with_trailing_newline,
};

use crate::highlight::Language;
use crate::tree::TreeView;
use crate::worker::{Operation, Settings};

pub struct App {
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
    /// The About / update dialog, while open (Task 1063).
    pub update_dialog: Option<UpdateDialog>,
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
            theme: ThemeChoice::default(),
            confirm: None,
            targets,
            loading_file: false,
            query_text: String::new(),
            query_paths: false,
            tree: None,
            right_pane: RightPane::Output,
            compare_with: None,
            update_dialog: None,
        }
    }

    /// The tree was built from an older input revision.
    pub fn tree_is_stale(&self) -> bool {
        self.tree
            .as_ref()
            .is_some_and(|t| t.revision != self.input_revision)
    }

    pub fn input_is_empty(&self) -> bool {
        self.large_input.is_none() && self.input.text().trim().is_empty()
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
        format!("{name}{dirty} — JSON Formatter")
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

    pub fn update(&mut self, message: Message) -> Effect {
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
            )
        {
            return Effect::None;
        }

        match message {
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
            Message::QueryChanged(text) => {
                self.query_text = text;
                Effect::None
            }
            Message::QueryPathsToggled(on) => {
                self.query_paths = on;
                Effect::None
            }
            Message::RunQuery => self.start_query(),
            Message::ShowTree => self.start_tree(),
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
                    self.start_compare(name, loaded.text.as_ref().clone())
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
                self.start_compare("clipboard text".into(), text)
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
                    Ok(loaded) => self.load(loaded),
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
                    Effect::CloseWindow(id)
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
                Some(Confirm::DiscardForClose(id)) => Effect::CloseWindow(id),
                Some(Confirm::Overwrite(path)) => self.write_output(path, true),
                Some(Confirm::ReplaceWithPaste(text)) => {
                    self.replace_input_with_paste(&text);
                    Effect::None
                }
                None => Effect::None,
            },
            Message::ConfirmDismissed => {
                self.confirm = None;
                Effect::None
            }
            Message::Escape => {
                if self.confirm.take().is_some() || self.update_dialog.take().is_some() {
                    return Effect::None;
                }
                if self.running.is_some() {
                    return self.update(Message::Cancel);
                }
                Effect::None
            }
            Message::KeyPressed(key, modifiers) => match crate::shortcuts::map(&key, modifiers) {
                Some(mapped) => self.update(mapped),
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
                if url.starts_with(RELEASE_PAGE_PREFIX) && !url.chars().any(char::is_whitespace) {
                    d.notice = None;
                    Effect::OpenLink(url)
                } else {
                    d.notice = Some((
                        "That address is not a JSON Formatter release; it was not opened.".into(),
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
        }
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
        if self.input_is_empty() {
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
                        Activity::Transform(Operation::Convert) => {
                            let target = self.settings.target;
                            let language = if target == OutputFormat::JsonSchema {
                                Language::Json
                            } else {
                                Language::Plain
                            };
                            (
                                self.settings_label_for_convert(),
                                target.file_extension(),
                                language,
                            )
                        }
                        _ => ("JSON".to_string(), "json", Language::Json),
                    };
                    self.set_output(Arc::new(text.clone()), label, extension, language);
                    let note = self.truncation_note();
                    self.set_status(
                        StatusLevel::Success,
                        format!("{} done in {elapsed}.{note}", job.op.label()),
                    );
                }
                CommandOutput::Query(report) => {
                    let matches = plural(report.matches, "match", "matches");
                    self.set_output(
                        Arc::new(report.text.clone()),
                        format!("JSONPath query · {matches}"),
                        "json",
                        Language::Json,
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
                }
            }
            None => Effect::None,
        }
    }

    fn finish_compare(&mut self, id: u64, result: Result<Arc<DiffReport>, TaskError>) {
        let Some(job) = self.accept(id) else {
            return;
        };
        let name = self
            .compare_with
            .take()
            .unwrap_or_else(|| "the other document".into());
        match result {
            Err(failure) => self.set_status(StatusLevel::Error, failure.to_string()),
            Ok(report) => {
                let summary = report.summary();
                self.set_output(
                    Arc::new(report.text.clone()),
                    format!("Comparison with {name} · {summary}"),
                    "diff.txt",
                    Language::Diff,
                );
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

    fn settings_label_for_convert(&self) -> String {
        self.settings.target.display_name().to_string()
    }

    fn set_output(
        &mut self,
        full: Arc<String>,
        label: String,
        extension: &'static str,
        language: Language,
    ) {
        let preview = prefix_at_char_boundary(&full, OUTPUT_PREVIEW_BYTES);
        let truncated = preview.len() < full.len();
        self.output_view = text_editor::Content::with_text(preview);
        self.output = Some(Output {
            full,
            label,
            extension,
            language,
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
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn format_duration(d: Duration) -> String {
    if d.as_secs() >= 1 {
        format!("{:.1} s", d.as_secs_f64())
    } else {
        format!("{} ms", d.as_millis())
    }
}

#[cfg(test)]
mod tests;
