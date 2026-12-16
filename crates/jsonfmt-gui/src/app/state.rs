//! GUI state value types and size thresholds (Tasks 1030, 1040, 1074).
//! Plain data: no iced widgets except the window id carried by `Confirm`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::window;
use jsonfmt_core::domain::update::{ReleaseChannel, UpdateCheckError, UpdateReport};
use jsonfmt_core::{DomainError, IndentStyle, OutputFormat, human_bytes};

use crate::highlight::Language;
use crate::preferences::{Preferences, SaveGate};
use crate::theme::{CLOUD, MIDNIGHT, Tokens};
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

    /// The design-system theme to use. "System" follows the operating system's light or dark
    /// preference (`os`); while that is unknown it uses Midnight Dark, the primary theme.
    pub fn tokens(self, os: iced::theme::Mode) -> &'static Tokens {
        match self {
            Self::Light => &CLOUD,
            Self::Dark => &MIDNIGHT,
            Self::System if os == iced::theme::Mode::Light => &CLOUD,
            Self::System => &MIDNIGHT,
        }
    }
}

impl std::fmt::Display for ThemeChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::System => "System",
            Self::Light => "Cloud Light",
            Self::Dark => "Midnight Dark",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusLevel {
    Info,
    Success,
    /// Something did not work as intended, but nothing was lost (e.g. settings not saved).
    Warning,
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
    /// JSON Repair's "Use as input" would replace an input that has unsaved edits.
    ReplaceWithOutput(Arc<String>),
    /// Replace All of Find and Replace, with the number of matches.
    ReplaceAll(usize),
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
            Self::ReplaceAll(count) => (
                format!(
                    "Replace {count} {} in the input? This cannot be undone.",
                    if *count == 1 { "match" } else { "matches" }
                ),
                "Replace all",
            ),
            Self::ReplaceWithOutput(text) => (
                format!(
                    "The input has unsaved edits. Replace the whole input with the repaired JSON ({})?",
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
    /// Applying a patch from a second document (Task 1130).
    Patch,
    /// Redacting the input (Task 1131).
    Redact,
}

impl Activity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Transform(op) => op.label(),
            Self::Query => "Query",
            Self::Compare => "Compare",
            Self::Tree => "Tree view",
            Self::Patch => "Patch",
            Self::Redact => "Redact",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub id: u64,
    pub op: Activity,
    /// Input revision the job was started from.
    pub revision: u64,
    /// The conversion target when the job started: its output is labeled, saved and
    /// highlighted as this format even if another target is selected meanwhile.
    pub target: OutputFormat,
    pub started: Instant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    pub full: Arc<String>,
    /// The operation that produced it; shown when another tool is selected.
    pub producer: Activity,
    pub label: String,
    pub extension: &'static str,
    /// How the output pane highlights the text (Task 1062).
    pub language: Language,
    /// Input revision this output was produced from.
    pub revision: u64,
    pub truncated: bool,
}

/// Size of the whole input, kept up to date on every change so the status bar never has to
/// scan or copy the document while drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputStats {
    pub bytes: usize,
    pub lines: usize,
    /// Empty or only whitespace.
    pub blank: bool,
}

impl Default for InputStats {
    fn default() -> Self {
        Self {
            bytes: 0,
            lines: 1,
            blank: true,
        }
    }
}

impl InputStats {
    /// Statistics of a complete text (large inputs; counted once when loaded).
    pub fn of_text(text: &str) -> Self {
        Self {
            bytes: text.len(),
            lines: text.bytes().filter(|b| *b == b'\n').count() + 1,
            blank: text.trim().is_empty(),
        }
    }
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

/// How the JSON Diff tool shows a comparison. Both renderings come from the same core
/// comparison; the output (and so Copy and Save) is always the one shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiffView {
    /// One line per difference plus a summary (`jsonfmt diff`).
    #[default]
    Differences,
    /// RFC 6902 JSON Patch (`jsonfmt diff --format json-patch`).
    Patch,
}

/// The last comparison, kept while the output shows one of its renderings so the JSON Diff
/// tool can switch between them without comparing again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareResult {
    pub reports: Arc<crate::worker::Comparison>,
    /// "clipboard text" or the file name.
    pub with: String,
    /// Input revision the comparison was made from.
    pub revision: u64,
}

/// The result of the last Validate, shown by the JSON Validator workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation {
    /// Input revision that was validated.
    pub revision: u64,
    pub outcome: ValidationOutcome,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationOutcome {
    /// Valid; the top-level kind ("object", "array", …).
    Valid { kind: String },
    /// Invalid: the engine's message and, for syntax errors, where.
    Invalid {
        message: String,
        location: Option<(usize, usize)>,
    },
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
            Self::About => "About SyntaxDesk",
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
    /// The update instructions are shown instead of the summary (an available update only).
    pub instructions: bool,
    /// Feedback for the last link or copy action, and whether it is an error.
    pub notice: Option<(String, bool)>,
}

impl Default for UpdateDialog {
    fn default() -> Self {
        Self {
            include_prereleases: false,
            check: UpdateCheck::NotChecked,
            check_id: 0,
            instructions: false,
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
        assert_eq!(labels, ["System", "Cloud Light", "Midnight Dark"]);
        assert_eq!(ThemeChoice::default(), ThemeChoice::System);
    }
}

/// The indentation presets offered first; any other supported width is "Custom".
pub const INDENTS: [IndentStyle; 4] = [
    IndentStyle::Spaces(2),
    IndentStyle::Spaces(4),
    IndentStyle::Spaces(8),
    IndentStyle::Tab,
];

/// Whether `indent` is one of the [`INDENTS`] presets.
pub fn is_preset(indent: IndentStyle) -> bool {
    INDENTS.contains(&indent)
}

/// How long preferences must stay unchanged before they are saved (a divider drag or a burst
/// of clicks becomes one write).
pub const PREFERENCES_DEBOUNCE: Duration = Duration::from_millis(400);

/// Bookkeeping for saving preferences (ADR 0016). Each change gets a new generation; a save
/// carries the generation it wrote, and the [`SaveGate`] skips any save older than the newest
/// written one, so the file always ends with the latest preferences.
#[derive(Debug, Clone, Default)]
pub struct PreferenceSync {
    /// The settings file, or `None` when nothing is remembered (no per-user folder, tests).
    pub path: Option<PathBuf>,
    pub gate: SaveGate,
    /// The preferences as of the last change seen.
    pub latest: Preferences,
    pub generation: u64,
    /// The newest generation confirmed written.
    pub saved: u64,
    /// A debounce timer is running.
    pub timer: bool,
    pub last_change: Option<Instant>,
}

/// A save of the preferences, executed off the UI thread.
#[derive(Debug, Clone, PartialEq)]
pub struct PreferenceWrite {
    pub path: PathBuf,
    pub generation: u64,
    pub contents: String,
    pub gate: SaveGate,
}

pub use crate::highlight::find_in_line;

/// The id of the Find box, for focusing it.
pub const FIND_INPUT: &str = "syntaxdesk-find";
/// Matches beyond this many are not listed (the count says "10000+"); Replace All still
/// replaces every one.
pub const MAX_FIND_MATCHES: usize = 10_000;

/// Find and Replace in the input editor (Task 1137). Only for editable input (up to
/// [`EDITOR_MAX_BYTES`]); nothing here is remembered between sessions.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Find {
    pub query: String,
    pub replacement: String,
    /// The Replace row is shown.
    pub replace: bool,
    pub case_sensitive: bool,
    /// Matches in the input, in document order (at most [`MAX_FIND_MATCHES`]).
    pub matches: Vec<FindMatch>,
    /// More matches exist than are listed.
    pub capped: bool,
    /// Index of the selected match.
    pub current: Option<usize>,
}

/// One match: a line of the editor and the byte range in that line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FindMatch {
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

impl Find {
    /// "3 of 12", "No matches" or "" for an empty query.
    pub fn summary(&self) -> String {
        if self.query.is_empty() {
            return String::new();
        }
        let total = if self.capped {
            format!("{MAX_FIND_MATCHES}+")
        } else {
            self.matches.len().to_string()
        };
        match (self.matches.is_empty(), self.current) {
            (true, _) => "No matches".into(),
            (false, Some(i)) => format!("{} of {total}", i + 1),
            (false, None) => format!("{total} found"),
        }
    }
}

#[cfg(test)]
mod find_tests {
    use super::*;

    #[test]
    fn literal_matches_with_and_without_case() {
        assert_eq!(find_in_line("aXa xa", "xa", true), [(4, 6)]);
        assert_eq!(find_in_line("aXa xa", "xa", false), [(1, 3), (4, 6)]);
        assert_eq!(find_in_line("aaaa", "aa", true), [(0, 2), (2, 4)]);
        assert_eq!(find_in_line("aaaa", "aa", false), [(0, 2), (2, 4)]);
        assert!(find_in_line("abc", "", false).is_empty());
        assert!(find_in_line("ab", "abc", false).is_empty());
        // Non-ASCII text keeps byte ranges on character boundaries.
        assert_eq!(find_in_line("Ärger ärger", "ÄR", false), [(0, 3), (7, 10)]);
        assert_eq!(find_in_line("😀x😀", "😀", false), [(0, 4), (5, 9)]);
    }

    #[test]
    fn summary_counts() {
        let mut f = Find::default();
        assert_eq!(f.summary(), "");
        f.query = "a".into();
        assert_eq!(f.summary(), "No matches");
        f.matches = vec![
            FindMatch {
                line: 0,
                start: 0,
                end: 1
            };
            3
        ];
        assert_eq!(f.summary(), "3 found");
        f.current = Some(1);
        assert_eq!(f.summary(), "2 of 3");
        f.capped = true;
        assert_eq!(f.summary(), format!("2 of {MAX_FIND_MATCHES}+"));
    }
}
