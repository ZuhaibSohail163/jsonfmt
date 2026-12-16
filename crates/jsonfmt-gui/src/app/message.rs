//! Messages (`update` inputs) and effects (`update` outputs) of the GUI state
//! machine. `Effect`s are executed by `effects::run_effect` (Task 1039).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::widget::text_editor::Action;
use iced::window;
use jsonfmt_core::{
    CommandOutput, CsvDelimiter, CsvFormulaPolicy, FormatOptions, IndentStyle, JsonDocument,
    JsonPathQuery, OutputFormat, PatchKind, QueryOptions, RedactOptions,
};

use jsonfmt_core::domain::update::{ReleaseChannel, UpdateReport};

use super::shell::{MenuId, ShellDialog};
use super::state::{
    DiffView, HelpItem, Loaded, PreferenceWrite, RightPane, TaskError, ThemeChoice, UpdateFailure,
};
use crate::tools::{Category, ToolId};
use crate::tree::NodeId;
use crate::worker::{Comparison, Operation, Settings};

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    InputAction(Action),
    OutputAction(Action),
    Run(Operation),
    /// Text of the JSONPath query box changed.
    QueryChanged(String),
    QueryPathsToggled(bool),
    /// Run the JSONPath query against the input (Task 1059).
    RunQuery,
    /// Parse the input and show it as a tree (Task 1061).
    ShowTree,
    TreeBuilt {
        id: u64,
        result: Result<Arc<JsonDocument>, TaskError>,
    },
    TreeToggle(NodeId),
    TreeShowMore(NodeId),
    TreeCollapseAll,
    /// Scroll offset and viewport height of the tree, for virtualization.
    TreeScrolled {
        offset: f32,
        height: f32,
    },
    ShowPane(RightPane),
    /// Show the comparison as the difference list or as a JSON Patch (JSON Diff tool).
    DiffViewSelected(DiffView),
    /// Compare the input with a second document (Task 1060).
    CompareFileRequested,
    ComparePicked(Option<PathBuf>),
    CompareFileLoaded(Result<Loaded, TaskError>),
    CompareClipboardRequested,
    CompareClipboard(Option<String>),
    CompareFinished {
        id: u64,
        result: Result<Arc<Comparison>, TaskError>,
    },
    JobFinished {
        id: u64,
        result: Result<Arc<CommandOutput>, TaskError>,
    },
    Cancel,
    /// A preset (2, 4, 8 spaces or Tab) from the indentation picker.
    IndentSelected(IndentStyle),
    /// "Custom…" in the indentation picker: reveals the 1–16 spaces picker.
    CustomIndentChosen,
    /// A width from the custom picker; values outside the core's range are ignored.
    CustomIndentSelected(u8),
    /// Settings > Reset to defaults: every remembered preference back to its default.
    ResetPreferences,
    /// The debounce delay after a preference change has passed.
    PreferencesDue,
    /// A preferences save finished: `Ok(false)` when a newer save had already been written.
    PreferencesSaved {
        generation: u64,
        result: Result<bool, TaskError>,
    },
    SortKeysToggled(bool),
    TargetSelected(OutputFormat),
    CsvFormulaSelected(CsvFormulaPolicy),
    // --- v0.3.0 tools (Tasks 1129–1132) ---
    /// CSV to JSON: the field delimiter.
    CsvDelimiterSelected(CsvDelimiter),
    /// CSV to JSON: whether the first row names the columns.
    CsvHeaderToggled(bool),
    /// CSV to JSON: turn numbers, booleans and empty cells into JSON values.
    CsvTypesToggled(bool),
    /// JSON Patch: JSON Patch (RFC 6902) or Merge Patch (RFC 7396).
    PatchKindSelected(PatchKind),
    /// JSON Patch: choose the patch file.
    PatchFileRequested,
    /// JSON Redact: member names to redact, separated by commas.
    RedactKeysChanged(String),
    /// JSON Redact: a JSONPath query whose matches are redacted.
    RedactPathChanged(String),
    RedactReplacementChanged(String),
    RedactCaseToggled(bool),
    RunRedact,
    /// JSON Repair: replace the input with the repaired output (asks first when the input has
    /// unsaved edits).
    UseOutputAsInput,
    // --- Find and Replace in the input (Task 1137) ---
    /// Open the Find bar (`true`: with the Replace row) and focus it.
    FindOpen(bool),
    FindQueryChanged(String),
    FindReplacementChanged(String),
    FindCaseToggled(bool),
    /// Enter in the Find box: next match, or the previous one with Shift held.
    FindSubmitted,
    FindNext,
    FindPrevious,
    /// Replace the selected match, then select the next one.
    ReplaceCurrent,
    /// Replace every match (asks first: it cannot be undone).
    ReplaceAllRequested,
    FindClose,
    /// The keyboard modifiers changed (Shift+Enter in the Find box).
    ModifiersChanged(iced::keyboard::Modifiers),
    ThemeSelected(ThemeChoice),
    OpenRequested,
    OpenPicked(Option<PathBuf>),
    FileLoaded(Result<Loaded, TaskError>),
    SaveRequested,
    SavePicked(Option<PathBuf>),
    Saved {
        path: PathBuf,
        result: Result<(), TaskError>,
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
    /// Help menu entry chosen (Task 1063).
    HelpSelected(HelpItem),
    /// "Check for updates" / "Check again" in the update dialog.
    UpdateCheckRequested,
    UpdatePrereleasesToggled(bool),
    /// Show (true) or leave (false) the update instructions of an available update.
    UpdateInstructions(bool),
    UpdateChecked {
        id: u64,
        result: Result<Arc<UpdateReport>, UpdateFailure>,
    },
    /// Open a release page or download link in the web browser. Only
    /// addresses under this repository's releases are accepted.
    UpdateOpenLink(String),
    UpdateLinkOpened(Result<(), String>),
    /// Copy a link or command from the update dialog.
    UpdateCopy(String),
    /// Close / Later / Cancel: closes the dialog and abandons a running check.
    UpdateDialogClosed,

    // --- SyntaxDesk shell (ADR 0015) ---
    /// A tool chosen in the sidebar or the search results.
    SelectTool(ToolId),
    SearchChanged(String),
    /// Enter in the search box: choose the first match.
    SearchSubmitted,
    /// Cmd/Ctrl+K: show the sidebar and focus the search box.
    FocusSearch,
    /// Cmd/Ctrl+B: collapse or expand the sidebar.
    ToggleSidebar,
    ToggleCategory(Category),
    /// Open a menu, or close it when it is open.
    ToggleMenu(MenuId),
    CloseMenus,
    /// A menu entry: closes the menu, then performs the message.
    MenuAction(Box<Message>),
    /// Convert or generate to this format (sets the target, then runs Convert).
    ConvertTo(OutputFormat),
    /// The divider between input and output was dragged.
    PaneResized(iced::widget::pane_grid::Split, f32),
    WindowResized(iced::Size),
    /// The operating system switched between light and dark.
    SystemThemeChanged(iced::theme::Mode),
    /// The theme button of the menu bar: switch between the dark and light theme.
    ToggleTheme,
    ShowDialog(ShellDialog),
    CloseDialog,
    /// File > Exit: like closing the window (asks about unsaved edits).
    ExitRequested,
    SelectAllInput,
}

/// A side effect requested by `update`, executed by `effects::run_effect`.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    None,
    Process {
        id: u64,
        op: Operation,
        settings: Settings,
        input: String,
    },
    /// Evaluate a validated JSONPath query on a worker thread.
    Query {
        id: u64,
        query: JsonPathQuery,
        options: QueryOptions,
        input: String,
    },
    /// Parse the input for the tree view on a worker thread.
    BuildTree {
        id: u64,
        input: String,
    },
    /// Pick, read or paste the second document of a comparison.
    CompareDialog,
    /// Pick the patch file of the JSON Patch tool (read like a comparison document).
    PatchDialog,
    /// Apply a patch to the input on a worker thread.
    Patch {
        id: u64,
        document: String,
        patch: String,
        patch_name: String,
        kind: PatchKind,
        format: FormatOptions,
    },
    /// Redact the input on a worker thread.
    Redact {
        id: u64,
        options: RedactOptions,
        input: String,
    },
    ReadCompareFile(PathBuf),
    ReadClipboardForCompare,
    /// Parse both documents and compare them on a worker thread.
    Compare {
        id: u64,
        left: String,
        right: String,
        right_name: String,
        /// Indentation of the JSON Patch view.
        indent: IndentStyle,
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
    /// Ask the release source for updates on a worker thread (the only
    /// network access of the GUI; only on explicit request).
    CheckForUpdates {
        id: u64,
        channel: ReleaseChannel,
    },
    /// Hand a validated release link to the system web browser.
    OpenLink(String),
    CopyToClipboard(Arc<String>),
    ReadClipboard,
    CloseWindow(window::Id),
    /// Save the latest preferences, then close: changes made just before closing are kept.
    SaveThenClose(PreferenceWrite, window::Id),
    /// Send [`Message::PreferencesDue`] after the delay (debounced saving).
    PreferencesTimer(Duration),
    /// Save the preferences on a worker thread.
    SavePreferences(PreferenceWrite),
    /// Several effects at once.
    Batch(Vec<Effect>),
    /// Focus the tool search box.
    FocusSearch,
    /// Focus the Find box.
    FocusFind,
    /// Ask to close the window (File > Exit), going through the close-request checks.
    RequestClose,
}

impl Effect {
    /// Both effects (`None` adds nothing).
    pub fn and(self, other: Effect) -> Effect {
        match (self, other) {
            (Effect::None, e) | (e, Effect::None) => e,
            (Effect::Batch(mut a), b) => {
                a.push(b);
                Effect::Batch(a)
            }
            (a, b) => Effect::Batch(vec![a, b]),
        }
    }
}
