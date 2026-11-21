//! Application state, messages and the state machine (Tasks 1030, 1031, 1073,
//! 1074). `update` is pure: it mutates state and returns an [`Effect`]
//! describing any side effect. `main.rs` turns effects into iced tasks.
//! This keeps every transition unit-testable without a window (Task 1039).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::text_editor::{self, Action};
use iced::window;
use jsonfmt_core::{
    AppContext, CommandOutput, CsvFormulaPolicy, DomainError, IndentStyle, OutputFormat,
    human_bytes, with_trailing_newline,
};

use crate::worker::{Operation, Settings};

/// Files larger than this open in read-only "large file" mode: the editor
/// shows a preview, operations use the full text (Task 1040).
pub const EDITOR_MAX_BYTES: usize = 2 * 1024 * 1024;
/// Size of the read-only preview shown for large inputs.
pub const INPUT_PREVIEW_BYTES: usize = 64 * 1024;
/// Outputs larger than this are previewed; Save/Copy still use the full text.
pub const OUTPUT_PREVIEW_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeChoice {
    pub const ALL: [ThemeChoice; 3] = [Self::System, Self::Light, Self::Dark];

    /// `None` lets iced follow the OS color scheme; iced falls back to a
    /// readable default theme when the OS preference cannot be detected.
    pub fn theme(self) -> Option<iced::Theme> {
        match self {
            Self::System => None,
            Self::Light => Some(iced::Theme::Light),
            Self::Dark => Some(iced::Theme::Dark),
        }
    }
}

impl std::fmt::Display for ThemeChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::System => "System theme",
            Self::Light => "Light",
            Self::Dark => "Dark",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusLevel {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub level: StatusLevel,
    pub text: String,
}

/// A file read from disk, ready to become the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    pub path: PathBuf,
    pub text: Arc<String>,
}

/// A pending yes/no question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirm {
    DiscardForOpen,
    DiscardForNew,
    DiscardForClose(window::Id),
    Overwrite(PathBuf),
    /// Toolbar Paste would replace an input that has unsaved edits.
    ReplaceWithPaste(Arc<String>),
}

impl Confirm {
    pub fn prompt(&self) -> (String, &'static str) {
        match self {
            Self::DiscardForOpen => (
                "The input has unsaved edits. Discard them and open another file?".into(),
                "Discard and open",
            ),
            Self::DiscardForNew => (
                "The input has unsaved edits. Discard them?".into(),
                "Discard",
            ),
            Self::DiscardForClose(_) => (
                "The input has unsaved edits. Quit and discard them?".into(),
                "Quit without saving",
            ),
            Self::Overwrite(p) => (
                format!("'{}' already exists. Replace it?", p.display()),
                "Replace",
            ),
            Self::ReplaceWithPaste(text) => (
                format!(
                    "The input has unsaved edits. Replace the whole input with the clipboard text ({})?",
                    human_bytes(text.len() as u64)
                ),
                "Replace input",
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub id: u64,
    pub op: Operation,
    /// Input revision the job was started from.
    pub revision: u64,
    pub started: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub full: Arc<String>,
    pub label: String,
    pub extension: &'static str,
    /// Input revision this output was produced from.
    pub revision: u64,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LargeInput {
    pub text: Arc<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    InputAction(Action),
    OutputAction(Action),
    Run(Operation),
    JobFinished {
        id: u64,
        result: Result<Arc<CommandOutput>, DomainError>,
    },
    Cancel,
    IndentSelected(IndentStyle),
    SortKeysToggled(bool),
    TargetSelected(OutputFormat),
    CsvFormulaSelected(CsvFormulaPolicy),
    ThemeSelected(ThemeChoice),
    OpenRequested,
    OpenPicked(Option<PathBuf>),
    FileLoaded(Result<Loaded, DomainError>),
    SaveRequested,
    SavePicked(Option<PathBuf>),
    Saved {
        path: PathBuf,
        result: Result<(), DomainError>,
    },
    CopyOutput,
    PasteRequested,
    Pasted(Option<String>),
    NewRequested,
    CloseRequested(window::Id),
    ConfirmAccepted,
    ConfirmDismissed,
    KeyPressed(iced::keyboard::Key, iced::keyboard::Modifiers),
    Escape,
    Enter,
    DismissStatus,
}

/// A side effect requested by `update`, executed by `main.rs`.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    None,
    Process {
        id: u64,
        op: Operation,
        settings: Settings,
        input: String,
    },
    OpenDialog,
    ReadFile(PathBuf),
    SaveDialog {
        suggested_name: String,
    },
    WriteFile {
        path: PathBuf,
        contents: Arc<String>,
        overwrite: bool,
    },
    CopyToClipboard(Arc<String>),
    ReadClipboard,
    CloseWindow(window::Id),
}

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
        }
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
                    | Message::FileLoaded(_)
                    | Message::Saved { .. }
                    | Message::OutputAction(_)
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
                    Err(DomainError::OutputExists { .. }) => {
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
                if self.confirm.take().is_none() && self.running.is_some() {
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
        }
    }

    fn start(&mut self, op: Operation) -> Effect {
        if self.loading_file {
            self.set_status(
                StatusLevel::Info,
                "Please wait until the file has finished loading.",
            );
            return Effect::None;
        }
        if self.input_is_empty() {
            self.set_status(StatusLevel::Info, "Type, paste or open some JSON first.");
            return Effect::None;
        }
        let id = self.next_job_id;
        self.next_job_id += 1;
        // A newer request supersedes any running one; its result will be ignored.
        self.running = Some(Running {
            id,
            op,
            revision: self.input_revision,
            started: Instant::now(),
        });
        self.set_status(StatusLevel::Info, format!("{}…", op.label()));
        Effect::Process {
            id,
            op,
            settings: self.settings,
            input: self.current_input(),
        }
    }

    fn finish(&mut self, id: u64, result: Result<Arc<CommandOutput>, DomainError>) {
        let Some(job) = self.running.as_ref().filter(|j| j.id == id).cloned() else {
            // Cancelled or superseded: never touch state with an old result.
            return;
        };
        self.running = None;
        if job.revision != self.input_revision {
            self.set_status(
                StatusLevel::Info,
                format!(
                    "The input changed while {} was running; result discarded. Run it again.",
                    job.op.label().to_lowercase()
                ),
            );
            return;
        }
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
                    let (label, extension) = match job.op {
                        Operation::Convert => (
                            self.settings_label_for_convert(),
                            self.settings.target.file_extension(),
                        ),
                        _ => ("JSON".to_string(), "json"),
                    };
                    self.set_output(Arc::new(text.clone()), label, extension);
                    let note = if self.output.as_ref().is_some_and(|o| o.truncated) {
                        format!(
                            " Showing the first {}; Save or Copy uses the full output.",
                            human_bytes(OUTPUT_PREVIEW_BYTES as u64)
                        )
                    } else {
                        String::new()
                    };
                    self.set_status(
                        StatusLevel::Success,
                        format!("{} done in {elapsed}.{note}", job.op.label()),
                    );
                }
            },
        }
    }

    fn settings_label_for_convert(&self) -> String {
        self.settings.target.display_name().to_string()
    }

    fn set_output(&mut self, full: Arc<String>, label: String, extension: &'static str) {
        let preview = prefix_at_char_boundary(&full, OUTPUT_PREVIEW_BYTES);
        let truncated = preview.len() < full.len();
        self.output_view = text_editor::Content::with_text(preview);
        self.output = Some(Output {
            full,
            label,
            extension,
            revision: self.input_revision,
            truncated,
        });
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

fn format_duration(d: Duration) -> String {
    if d.as_secs() >= 1 {
        format!("{:.1} s", d.as_secs_f64())
    } else {
        format!("{} ms", d.as_millis())
    }
}

#[cfg(test)]
mod tests;
