//! GUI state value types and size thresholds (Tasks 1030, 1040, 1074).
//! Plain data: no iced widgets except the window id carried by `Confirm`.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use iced::window;
use jsonfmt_core::human_bytes;

use crate::worker::Operation;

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
    fn theme_choices_have_labels() {
        let labels: Vec<String> = ThemeChoice::ALL.iter().map(ToString::to_string).collect();
        assert_eq!(labels, ["System theme", "Light", "Dark"]);
        assert_eq!(ThemeChoice::default(), ThemeChoice::System);
    }
}
