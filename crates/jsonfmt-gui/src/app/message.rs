//! Messages (`update` inputs) and effects (`update` outputs) of the GUI state
//! machine. `Effect`s are executed by `effects::run_effect` (Task 1039).

use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::text_editor::Action;
use iced::window;
use jsonfmt_core::{
    CommandOutput, CsvFormulaPolicy, DiffReport, IndentStyle, JsonDocument, JsonPathQuery,
    OutputFormat, QueryOptions,
};

use jsonfmt_core::domain::update::{ReleaseChannel, UpdateReport};

use super::state::{HelpItem, Loaded, RightPane, TaskError, ThemeChoice, UpdateFailure};
use crate::tree::NodeId;
use crate::worker::{Operation, Settings};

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
    /// Compare the input with a second document (Task 1060).
    CompareFileRequested,
    ComparePicked(Option<PathBuf>),
    CompareFileLoaded(Result<Loaded, TaskError>),
    CompareClipboardRequested,
    CompareClipboard(Option<String>),
    CompareFinished {
        id: u64,
        result: Result<Arc<DiffReport>, TaskError>,
    },
    JobFinished {
        id: u64,
        result: Result<Arc<CommandOutput>, TaskError>,
    },
    Cancel,
    IndentSelected(IndentStyle),
    SortKeysToggled(bool),
    TargetSelected(OutputFormat),
    CsvFormulaSelected(CsvFormulaPolicy),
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
    ReadCompareFile(PathBuf),
    ReadClipboardForCompare,
    /// Parse both documents and compare them on a worker thread.
    Compare {
        id: u64,
        left: String,
        right: String,
        right_name: String,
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
}
