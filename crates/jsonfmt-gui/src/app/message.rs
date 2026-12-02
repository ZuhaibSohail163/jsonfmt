//! Messages (`update` inputs) and effects (`update` outputs) of the GUI state
//! machine. `Effect`s are executed by `effects::run_effect` (Task 1039).

use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::text_editor::Action;
use iced::window;
use jsonfmt_core::{CommandOutput, CsvFormulaPolicy, DomainError, IndentStyle, OutputFormat};

use super::state::{Loaded, ThemeChoice};
use crate::worker::{Operation, Settings};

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
