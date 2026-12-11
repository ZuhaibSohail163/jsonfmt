//! Widgets only: no JSON logic and no state changes (Tasks 1032-1034, 1038, 1059-1062;
//! SyntaxDesk shell, ADR 0015). Styling comes from `theme::styles`, icons from `ui::icons`.
//!
//! * `chrome`: menu bar and sidebar.
//! * `workspace`: header, toolbar, input/output panels, JSONPath bar, tree list.
//! * `status`: the status bar.
//! * `dialogs`: confirmations, About / updates, Settings, Keyboard shortcuts.

mod chrome;
mod dialogs;
mod status;
mod workspace;

use iced::widget::text_editor::{Binding, KeyPress};
use iced::widget::{center, column, container, opaque, row, rule, stack, text, tooltip};
use iced::{Element, Length};

use crate::app::{App, Message};
use crate::theme::{metrics, styles};

/// The platform's command key, as shown in menus and tooltips.
pub const MOD: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

/// Line wrapping of the input and output editors. Compact JSON has no spaces, so word
/// wrapping alone cannot break it and the widget has no horizontal scrollbar: everything past
/// the right edge was hidden. Wrap at words, and inside a "word" when it does not fit.
pub(crate) const EDITOR_WRAPPING: text::Wrapping = text::Wrapping::WordOrGlyph;

/// `content` with a tooltip below it.
pub fn tip<'a>(content: impl Into<Element<'a, Message>>, label: String) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(label).size(metrics::TEXT_SMALL))
            .padding([4, 8])
            .max_width(360)
            .style(styles::tooltip),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let main = container(column![
        chrome::menu_bar(app),
        rule::horizontal(1).style(styles::separator),
        row![
            chrome::sidebar(app),
            rule::vertical(1).style(styles::separator),
            workspace::workspace(app),
        ]
        .height(Length::Fill),
    ])
    .width(Length::Fill)
    .height(Length::Fill)
    .style(styles::app_background);

    let dialog = if let Some(confirm) = &app.confirm {
        Some(dialogs::confirm(confirm))
    } else if let Some(update) = &app.update_dialog {
        Some(dialogs::update_dialog(update))
    } else {
        app.shell
            .dialog
            .map(|dialog| dialogs::shell_dialog(app, dialog))
    };
    match dialog {
        Some(dialog) => modal(main.into(), dialog),
        None => main.into(),
    }
}

/// Shows `dialog` centered over a dimmed, inert `main`.
fn modal<'a>(main: Element<'a, Message>, dialog: Element<'a, Message>) -> Element<'a, Message> {
    stack![
        main,
        opaque(center(dialog).padding(16).style(styles::scrim))
    ]
    .into()
}

/// Key bindings for the editors: app shortcuts win, everything else keeps the editor's
/// default behavior.
fn editor_binding(dialog_open: bool) -> impl Fn(KeyPress) -> Option<Binding<Message>> {
    move |press: KeyPress| {
        if dialog_open {
            return match crate::shortcuts::map(&press.key, press.modifiers) {
                Some(m @ (Message::Enter | Message::Escape)) => Some(Binding::Custom(m)),
                _ => None,
            };
        }
        match crate::shortcuts::map(&press.key, press.modifiers) {
            Some(Message::Enter) | None => Binding::from_key_press(press),
            Some(Message::Escape) => Some(Binding::Sequence(vec![
                Binding::Unfocus,
                Binding::Custom(Message::Escape),
            ])),
            Some(m) => Some(Binding::Custom(m)),
        }
    }
}

#[cfg(test)]
mod tests;
