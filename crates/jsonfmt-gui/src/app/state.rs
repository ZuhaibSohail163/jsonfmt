//! GUI state value types and size thresholds (Tasks 1030, 1040, 1074).
//! Plain data: no iced widgets except the window id carried by `Confirm`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use iced::window;
use jsonfmt_core::domain::update::{ReleaseChannel, UpdateCheckError, UpdateReport};
use jsonfmt_core::{DomainError, human_bytes};

use crate::highlight::Language;
use crate::worker::Operation;

/// Files larger than this open in read-only "large file" mode: the editor
/// shows a preview, operations use the full text (Task 1040).
pub const EDITOR_MAX_BYTES: usize = 2 * 1024 * 1024;
/// Size of the read-only preview shown for large inputs (was 64 KiB). Loading
/// text into the editor runs on the UI thread and costs about 1.3 s per MiB of
/// formatted JSON (0.26 s for minified) on a current desktop (release build,
/// 2026-12-04), so previews stop at 1 MiB, the same as outputs.
pub const INPUT_PREVIEW_BYTES: usize = 1024 * 1024;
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

/// What a background job is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// Format, minify, validate or convert.
    Transform(Operation),
    /// JSONPath query (Task 1059).
    Query,
    /// Structural comparison with a second document (Task 1060).
    Compare,
    /// Parsing the input for the tree view (Task 1061).
    Tree,
}

impl Activity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Transform(op) => op.label(),
            Self::Query => "Query",
            Self::Compare => "Compare",
            Self::Tree => "Tree view",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub id: u64,
    pub op: Activity,
    /// Input revision the job was started from.
    pub revision: u64,
    pub started: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub full: Arc<String>,
    pub label: String,
    pub extension: &'static str,
    /// How the output pane highlights the text (Task 1062).
    pub language: Language,
    /// Input revision this output was produced from.
    pub revision: u64,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LargeInput {
    pub text: Arc<String>,
}

/// What the right-hand pane shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RightPane {
    /// The output text of the last operation.
    #[default]
    Output,
    /// The tree view of the input (Task 1061).
    Tree,
}

/// Why a background task produced no result (ADR 0010, Task 1100). This is a
/// presentation type: engine errors keep their `DomainError` (and category)
/// unchanged, while a crashed worker thread, which only a bug can cause, is
/// reported as what it is instead of being disguised as an I/O error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskError {
    /// The engine rejected the input, or a file operation failed.
    Domain(DomainError),
    /// Like `Domain`, for one of several documents (comparisons): `name` is
    /// "input", a file name or "clipboard text".
    Document { name: String, error: DomainError },
    /// The worker thread for this task stopped without a result.
    Crashed(&'static str),
}

impl TaskError {
    /// The engine error, if this is one (`None` for a crashed worker).
    #[cfg(test)]
    pub fn domain(&self) -> Option<&DomainError> {
        match self {
            Self::Domain(e) | Self::Document { error: e, .. } => Some(e),
            Self::Crashed(_) => None,
        }
    }
}

impl From<DomainError> for TaskError {
    fn from(error: DomainError) -> Self {
        Self::Domain(error)
    }
}

impl std::fmt::Display for TaskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Domain(e) => write!(f, "{e}"),
            Self::Document { name, error } => write!(f, "{name}: {error}"),
            Self::Crashed(task) => write!(
                f,
                "internal error: the background {task} task stopped unexpectedly. \
                 This is a bug; your input was not changed. Please try again."
            ),
        }
    }
}

/// Entries of the Help menu (Task 1063).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpItem {
    CheckForUpdates,
    About,
}

impl HelpItem {
    pub const ALL: [HelpItem; 2] = [Self::CheckForUpdates, Self::About];
}

impl std::fmt::Display for HelpItem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::CheckForUpdates => "Check for updates…",
            Self::About => "About JSON Formatter",
        })
    }
}

/// Why an update check produced no report. A crashed worker stays a bug
/// report and is never shown as a network problem (ADR 0010).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateFailure {
    Check(UpdateCheckError),
    Crashed,
}

impl std::fmt::Display for UpdateFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Check(e) => write!(f, "{e}"),
            Self::Crashed => f.write_str(
                "internal error: the update check stopped unexpectedly. Please try again.",
            ),
        }
    }
}

/// Progress of the update check shown in the update dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheck {
    /// Opened from "About"; nothing has been requested.
    NotChecked,
    Checking,
    Done(Arc<UpdateReport>),
    Failed(UpdateFailure),
}

/// The About / update dialog. Checks run only when the user asks; closing
/// the dialog abandons a running check (its result is ignored).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateDialog {
    /// Offer pre-releases too (this dialog only; not saved).
    pub include_prereleases: bool,
    pub check: UpdateCheck,
    /// Id of the current check; results with another id are stale.
    pub check_id: u64,
    /// Feedback for the last link or copy action, and whether it is an error.
    pub notice: Option<(String, bool)>,
}

impl Default for UpdateDialog {
    fn default() -> Self {
        Self {
            include_prereleases: false,
            check: UpdateCheck::NotChecked,
            check_id: 0,
            notice: None,
        }
    }
}

impl UpdateDialog {
    pub fn channel(&self) -> ReleaseChannel {
        if self.include_prereleases {
            ReleaseChannel::Prerelease
        } else {
            ReleaseChannel::Stable
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_confirmation_has_a_prompt_and_action() {
        let cases = [
            (
                Confirm::DiscardForOpen,
                "open another file",
                "Discard and open",
            ),
            (Confirm::DiscardForNew, "Discard them?", "Discard"),
            (
                Confirm::DiscardForClose(window::Id::unique()),
                "Quit and discard",
                "Quit without saving",
            ),
            (
                Confirm::Overwrite(PathBuf::from("out.json")),
                "'out.json' already exists",
                "Replace",
            ),
            (
                Confirm::ReplaceWithPaste(Arc::new("x".repeat(2048))),
                "clipboard text (2.0 KiB)",
                "Replace input",
            ),
        ];
        for (confirm, prompt_part, action) in cases {
            let (prompt, accept) = confirm.prompt();
            assert!(prompt.contains(prompt_part), "{prompt}");
            assert_eq!(accept, action);
        }
    }

    #[test]
    fn activities_have_labels() {
        assert_eq!(Activity::Transform(Operation::Minify).label(), "Minify");
        assert_eq!(Activity::Query.label(), "Query");
        assert_eq!(Activity::Compare.label(), "Compare");
        assert_eq!(Activity::Tree.label(), "Tree view");
    }

    #[test]
    fn theme_choices_have_labels() {
        let labels: Vec<String> = ThemeChoice::ALL.iter().map(ToString::to_string).collect();
        assert_eq!(labels, ["System theme", "Light", "Dark"]);
        assert_eq!(ThemeChoice::default(), ThemeChoice::System);
    }
}
