//! Keyboard shortcuts (Task 1037). `Modifiers::command()` is Cmd on macOS
//! and Ctrl on Windows/Linux, so one table serves every platform. The table
//! is documented in docs/GUI.md and mirrored in the toolbar tooltips.

use iced::keyboard::{Key, Modifiers, key::Named};

use crate::app::Message;
use crate::worker::Operation;

/// (shortcut description, action) pairs shown in the help text.
/// The Replace shortcut: Cmd+Option+F on macOS (Cmd+H hides the app there), Ctrl+H elsewhere.
pub const REPLACE_KEYS: &str = if cfg!(target_os = "macos") {
    "Cmd+Option+F"
} else {
    "Ctrl+H"
};

pub const TABLE: [(&str, &str); 15] = [
    ("Cmd/Ctrl+Shift+F", "Format"),
    ("Cmd/Ctrl+Shift+M", "Minify"),
    ("Cmd/Ctrl+Shift+L", "Validate"),
    ("Cmd/Ctrl+Shift+E", "Convert to the selected format"),
    ("Cmd/Ctrl+O", "Open file"),
    ("Cmd/Ctrl+S", "Save output as…"),
    ("Cmd/Ctrl+Shift+C", "Copy output"),
    ("Cmd/Ctrl+N", "New (clear input)"),
    ("Cmd/Ctrl+K", "Search tools"),
    ("Cmd/Ctrl+B", "Collapse or expand the sidebar"),
    ("Cmd/Ctrl+F", "Find in the input"),
    (REPLACE_KEYS, "Find and replace in the input"),
    ("Shift+Enter", "Previous match (in the Find box)"),
    ("Esc", "Cancel running operation / close dialog or Find"),
    ("Enter", "Confirm dialog / next match (in the Find box)"),
];

/// Maps a key press to an application message, independent of focus.
pub fn map(key: &Key, modifiers: Modifiers) -> Option<Message> {
    match key.as_ref() {
        Key::Named(Named::Escape) => return Some(Message::Escape),
        Key::Named(Named::Enter) if modifiers.is_empty() => return Some(Message::Enter),
        _ => {}
    }
    let Key::Character(c) = key.as_ref() else {
        return None;
    };
    let c = c.to_ascii_lowercase();
    // Cmd+Option+F: Replace on macOS (Task 1137).
    if cfg!(target_os = "macos")
        && modifiers.command()
        && modifiers.alt()
        && !modifiers.shift()
        && c == "f"
    {
        return Some(Message::FindOpen(true));
    }
    if !modifiers.command() || modifiers.alt() {
        return None;
    }
    match (c.as_str(), modifiers.shift()) {
        ("f", true) => Some(Message::Run(Operation::Format)),
        ("m", true) => Some(Message::Run(Operation::Minify)),
        ("l", true) => Some(Message::Run(Operation::Validate)),
        ("e", true) => Some(Message::Run(Operation::Convert)),
        ("c", true) => Some(Message::CopyOutput),
        ("o", false) => Some(Message::OpenRequested),
        ("s", false) => Some(Message::SaveRequested),
        ("n", false) => Some(Message::NewRequested),
        ("k", false) => Some(Message::FocusSearch),
        ("b", false) => Some(Message::ToggleSidebar),
        ("f", false) => Some(Message::FindOpen(false)),
        ("h", false) if !cfg!(target_os = "macos") => Some(Message::FindOpen(true)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ch(s: &str) -> Key {
        Key::Character(s.into())
    }

    #[test]
    fn command_shortcuts_use_platform_modifier() {
        let cmd_shift = Modifiers::COMMAND | Modifiers::SHIFT;
        assert_eq!(
            map(&ch("f"), cmd_shift),
            Some(Message::Run(Operation::Format))
        );
        // Shift often reports the uppercase character.
        assert_eq!(
            map(&ch("F"), cmd_shift),
            Some(Message::Run(Operation::Format))
        );
        assert_eq!(
            map(&ch("m"), cmd_shift),
            Some(Message::Run(Operation::Minify))
        );
        assert_eq!(
            map(&ch("l"), cmd_shift),
            Some(Message::Run(Operation::Validate))
        );
        assert_eq!(
            map(&ch("e"), cmd_shift),
            Some(Message::Run(Operation::Convert))
        );
        assert_eq!(map(&ch("c"), cmd_shift), Some(Message::CopyOutput));
        assert_eq!(
            map(&ch("o"), Modifiers::COMMAND),
            Some(Message::OpenRequested)
        );
        assert_eq!(
            map(&ch("s"), Modifiers::COMMAND),
            Some(Message::SaveRequested)
        );
        assert_eq!(
            map(&ch("n"), Modifiers::COMMAND),
            Some(Message::NewRequested)
        );
    }

    #[test]
    fn plain_typing_and_editor_bindings_are_not_shortcuts() {
        assert_eq!(map(&ch("f"), Modifiers::empty()), None);
        assert_eq!(map(&ch("f"), Modifiers::SHIFT), None);
        // Cmd/Ctrl+C/V/X/A stay with the text editor.
        for k in ["c", "v", "x", "a"] {
            assert_eq!(map(&ch(k), Modifiers::COMMAND), None, "{k}");
        }
        assert_eq!(
            map(
                &ch("f"),
                Modifiers::COMMAND | Modifiers::SHIFT | Modifiers::ALT
            ),
            None
        );
    }

    #[test]
    fn the_other_platform_modifier_does_not_trigger() {
        // On macOS Ctrl is not the command key; elsewhere the Logo key is not.
        let other = if cfg!(target_os = "macos") {
            Modifiers::CTRL
        } else {
            Modifiers::LOGO
        };
        assert_eq!(map(&ch("o"), other), None);
    }

    #[test]
    fn navigation_shortcuts() {
        assert_eq!(
            map(&ch("k"), Modifiers::COMMAND),
            Some(Message::FocusSearch)
        );
        assert_eq!(
            map(&ch("K"), Modifiers::COMMAND),
            Some(Message::FocusSearch)
        );
        assert_eq!(
            map(&ch("b"), Modifiers::COMMAND),
            Some(Message::ToggleSidebar)
        );
        // Only with the command key alone.
        assert_eq!(map(&ch("k"), Modifiers::COMMAND | Modifiers::SHIFT), None);
        assert_eq!(map(&ch("b"), Modifiers::COMMAND | Modifiers::SHIFT), None);
        assert_eq!(map(&ch("k"), Modifiers::empty()), None);
    }

    /// Every documented shortcut is distinct, and each key combination maps to exactly one
    /// action: the navigation keys do not take over an existing shortcut.
    #[test]
    fn shortcuts_do_not_conflict() {
        let keys: std::collections::HashSet<_> = TABLE.iter().map(|(k, _)| *k).collect();
        assert_eq!(keys.len(), TABLE.len());
        let mut seen = Vec::new();
        for c in 'a'..='z' {
            for mods in [Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT] {
                if let Some(m) = map(&ch(&c.to_string()), mods) {
                    assert!(!seen.contains(&m), "{m:?} on two keys");
                    seen.push(m);
                }
            }
        }
        // Esc, Enter and Shift+Enter have no command key; Replace on macOS uses Option.
        let without_command = if cfg!(target_os = "macos") { 4 } else { 3 };
        assert_eq!(
            seen.len(),
            TABLE.len() - without_command,
            "every command shortcut is in TABLE"
        );
    }

    #[test]
    fn find_and_replace_shortcuts() {
        assert_eq!(
            map(&ch("f"), Modifiers::COMMAND),
            Some(Message::FindOpen(false))
        );
        let replace = if cfg!(target_os = "macos") {
            map(&ch("f"), Modifiers::COMMAND | Modifiers::ALT)
        } else {
            map(&ch("h"), Modifiers::COMMAND)
        };
        assert_eq!(replace, Some(Message::FindOpen(true)));
        // The other platform's key does nothing here.
        if cfg!(target_os = "macos") {
            assert_eq!(map(&ch("h"), Modifiers::COMMAND), None);
        } else {
            assert_eq!(map(&ch("f"), Modifiers::COMMAND | Modifiers::ALT), None);
        }
        // Cmd/Ctrl+Shift+F stays Format.
        assert_eq!(
            map(&ch("f"), Modifiers::COMMAND | Modifiers::SHIFT),
            Some(Message::Run(Operation::Format))
        );
    }

    #[test]
    fn escape_and_enter() {
        assert_eq!(
            map(&Key::Named(Named::Escape), Modifiers::empty()),
            Some(Message::Escape)
        );
        assert_eq!(
            map(&Key::Named(Named::Enter), Modifiers::empty()),
            Some(Message::Enter)
        );
        assert_eq!(map(&Key::Named(Named::Enter), Modifiers::SHIFT), None);
    }
}
