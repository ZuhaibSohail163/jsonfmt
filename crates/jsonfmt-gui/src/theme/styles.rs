//! Shared widget styles (ADR 0015). Every view uses these functions instead of styling
//! widgets one by one, so a token change restyles the whole application. Each function reads
//! the tokens of the theme it is given, so it works in Midnight Dark, Cloud Light and the
//! System theme alike.
//!
//! States: hover lightens or darkens by one surface step, pressed uses the border color (or
//! the pressed accent), keyboard focus shows a 1 px ring in `accent_hover` (text fields and
//! editors; iced 0.14 gives buttons no keyboard focus), disabled uses `text_disabled`.

use iced::widget::overlay::menu;
use iced::widget::{
    button, checkbox, container, pick_list, rule, scrollable, text, text_editor, text_input,
};
use iced::{Background, Border, Color, Shadow, Theme};

use super::metrics::{RADIUS, RADIUS_S};
use super::{Tokens, tokens};

fn border(color: Color, width: f32, radius: f32) -> Border {
    Border {
        color,
        width,
        radius: radius.into(),
    }
}

fn button_style(background: Option<Color>, text_color: Color, outline: Border) -> button::Style {
    button::Style {
        background: background.map(Background::Color),
        text_color,
        border: outline,
        shadow: Shadow::default(),
        snap: true,
    }
}

// ---- buttons ---------------------------------------------------------------------------------

/// The one primary action of a toolbar (Format, Run query): accent fill, white label.
pub fn button_primary(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let none = border(Color::TRANSPARENT, 0.0, RADIUS);
    match status {
        button::Status::Active => button_style(Some(t.accent), t.on_accent, none),
        button::Status::Hovered => button_style(Some(t.accent_fill_hover), t.on_accent, none),
        button::Status::Pressed => button_style(Some(t.accent_pressed), t.on_accent, none),
        button::Status::Disabled => button_style(
            Some(t.elevated),
            t.text_disabled,
            border(t.border, 1.0, RADIUS),
        ),
    }
}

/// Neutral actions (Minify, Validate, Open…): surface fill with a subtle outline.
pub fn button_secondary(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    match status {
        button::Status::Active => {
            button_style(Some(t.surface), t.text, border(t.border, 1.0, RADIUS))
        }
        button::Status::Hovered => {
            button_style(Some(t.elevated), t.text, border(t.border, 1.0, RADIUS))
        }
        button::Status::Pressed => {
            button_style(Some(t.border), t.text, border(t.border, 1.0, RADIUS))
        }
        button::Status::Disabled => button_style(
            Some(t.surface),
            t.text_disabled,
            border(t.border, 1.0, RADIUS),
        ),
    }
}

/// Icon buttons, menu-bar entries and other chrome: no fill until hovered.
pub fn button_ghost(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let none = border(Color::TRANSPARENT, 0.0, RADIUS_S);
    match status {
        button::Status::Active => button_style(None, t.text_muted, none),
        button::Status::Hovered => button_style(Some(t.elevated), t.text, none),
        button::Status::Pressed => button_style(Some(t.border), t.text, none),
        button::Status::Disabled => button_style(None, t.text_disabled, none),
    }
}

/// A sidebar entry; the active tool has the accent fill (UI2), others highlight on hover.
pub fn sidebar_item(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens(theme);
        let none = border(Color::TRANSPARENT, 0.0, RADIUS);
        if active {
            return button_style(Some(t.accent), t.on_accent, none);
        }
        match status {
            button::Status::Active => button_style(None, t.text, none),
            button::Status::Hovered => button_style(Some(t.elevated), t.text, none),
            button::Status::Pressed => button_style(Some(t.border), t.text, none),
            button::Status::Disabled => button_style(None, t.text_disabled, none),
        }
    }
}

/// A view switch (Text / Tree, Diff / JSON Patch): the selected one in accent text.
pub fn tab(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens(theme);
        let none = border(Color::TRANSPARENT, 0.0, RADIUS_S);
        let color = if selected {
            t.accent_text
        } else {
            t.text_muted
        };
        match status {
            button::Status::Hovered | button::Status::Pressed if !selected => {
                button_style(Some(t.elevated), t.text, none)
            }
            button::Status::Disabled => button_style(None, t.text_disabled, none),
            _ => button_style(None, color, none),
        }
    }
}

// ---- containers ------------------------------------------------------------------------------

fn container_style(t: &Tokens, background: Color, outline: Border) -> container::Style {
    container::Style {
        text_color: Some(t.text),
        background: Some(Background::Color(background)),
        border: outline,
        shadow: Shadow::default(),
        snap: true,
    }
}

/// The window behind everything.
pub fn app_background(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container_style(t, t.background, Border::default())
}

/// The sidebar (separated from the workspace by a rule, not a box).
pub fn sidebar(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container_style(t, t.background, Border::default())
}

/// An editor panel (Input, Output, the JSONPath bar): outlined, background fill.
pub fn panel(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container_style(t, t.background, border(t.border, 1.0, RADIUS))
}

/// The header row of a panel (title, file name, panel actions).
pub fn panel_header(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container_style(t, t.surface, Border::default())
}

/// The compact status bar.
pub fn status_bar(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container_style(t, t.surface, border(t.border, 1.0, RADIUS))
}

/// Modal dialogs and drop-down surfaces.
pub fn dialog(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if t.is_dark { 0.5 } else { 0.15 }),
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        ..container_style(t, t.surface, border(t.border, 1.0, RADIUS))
    }
}

/// Tooltips (they also name every icon-only button).
pub fn tooltip(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container_style(t, t.elevated, border(t.border, 1.0, RADIUS_S))
}

/// The tool icon tile in the workspace header (white glyph on the accent, as in UI2).
pub fn header_icon(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        text_color: Some(t.on_accent),
        ..container_style(t, t.accent, border(Color::TRANSPARENT, 0.0, RADIUS))
    }
}

/// The status icon tile of a dialog header (the glyph carries the status color).
pub fn icon_tile(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container_style(t, t.elevated, border(t.border, 1.0, RADIUS))
}

/// A terminal command or other verbatim text in a dialog: editor background, outlined.
pub fn code_block(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container_style(t, t.background, border(t.border, 1.0, RADIUS_S))
}

/// The dimmed backdrop behind a modal dialog.
pub fn scrim(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container::Style {
        background: Some(Background::Color(Color::from_rgba(
            0.0,
            0.0,
            0.0,
            if t.is_dark { 0.6 } else { 0.35 },
        ))),
        ..container::Style::default()
    }
}

// ---- text ------------------------------------------------------------------------------------

fn text_color(color: Color) -> text::Style {
    text::Style { color: Some(color) }
}

pub fn text_muted(theme: &Theme) -> text::Style {
    text_color(tokens(theme).text_muted)
}

/// Accent-colored text (links, the selected view).
pub fn text_accent(theme: &Theme) -> text::Style {
    text_color(tokens(theme).accent_text)
}

pub fn text_success(theme: &Theme) -> text::Style {
    text_color(tokens(theme).success_text)
}

pub fn text_warning(theme: &Theme) -> text::Style {
    text_color(tokens(theme).warning_text)
}

pub fn text_error(theme: &Theme) -> text::Style {
    text_color(tokens(theme).error_text)
}

/// Status icons (non-text contrast suffices).
pub fn icon_success(theme: &Theme) -> text::Style {
    text_color(tokens(theme).success)
}

pub fn icon_warning(theme: &Theme) -> text::Style {
    text_color(tokens(theme).warning)
}

pub fn icon_error(theme: &Theme) -> text::Style {
    text_color(tokens(theme).error)
}

// ---- inputs ----------------------------------------------------------------------------------

/// Text fields (tool search, JSONPath): surface fill; focus ring in `accent_hover`.
pub fn text_field(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let t = tokens(theme);
    let outline = match status {
        text_input::Status::Focused { .. } => border(t.accent_hover, 1.0, RADIUS),
        text_input::Status::Hovered => border(t.text_muted, 1.0, RADIUS),
        text_input::Status::Active | text_input::Status::Disabled => border(t.border, 1.0, RADIUS),
    };
    text_input::Style {
        background: Background::Color(t.surface),
        border: outline,
        icon: t.text_muted,
        placeholder: t.text_muted,
        value: if matches!(status, text_input::Status::Disabled) {
            t.text_disabled
        } else {
            t.text
        },
        selection: t.selection,
    }
}

/// Drop-downs (indentation, conversion target, menus of the menu bar).
pub fn drop_down(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let t = tokens(theme);
    let (background, outline) = match status {
        pick_list::Status::Active => (t.surface, border(t.border, 1.0, RADIUS)),
        pick_list::Status::Hovered => (t.elevated, border(t.border, 1.0, RADIUS)),
        pick_list::Status::Opened { .. } => (t.elevated, border(t.accent_hover, 1.0, RADIUS)),
    };
    pick_list::Style {
        text_color: t.text,
        placeholder_color: t.text,
        handle_color: t.text_muted,
        background: Background::Color(background),
        border: outline,
    }
}

/// The open list of a drop-down.
pub fn drop_down_menu(theme: &Theme) -> menu::Style {
    let t = tokens(theme);
    menu::Style {
        background: Background::Color(t.elevated),
        border: border(t.border, 1.0, RADIUS),
        text_color: t.text,
        selected_text_color: t.on_accent,
        selected_background: Background::Color(t.accent),
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if t.is_dark { 0.5 } else { 0.15 }),
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
    }
}

pub fn check_box(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let t = tokens(theme);
    let (checked, hovered, disabled) = match status {
        checkbox::Status::Active { is_checked } => (is_checked, false, false),
        checkbox::Status::Hovered { is_checked } => (is_checked, true, false),
        checkbox::Status::Disabled { is_checked } => (is_checked, false, true),
    };
    let (background, outline) = match (checked, disabled) {
        (_, true) => (t.surface, border(t.border, 1.0, RADIUS_S)),
        (true, false) => (
            if hovered {
                t.accent_fill_hover
            } else {
                t.accent
            },
            border(Color::TRANSPARENT, 0.0, RADIUS_S),
        ),
        (false, false) => (
            t.surface,
            border(
                if hovered {
                    t.accent_hover
                } else {
                    t.text_muted
                },
                1.0,
                RADIUS_S,
            ),
        ),
    };
    checkbox::Style {
        background: Background::Color(background),
        icon_color: t.on_accent,
        border: outline,
        text_color: Some(if disabled { t.text_disabled } else { t.text }),
    }
}

/// The input and output editors: no own outline (the panel draws it).
pub fn editor(theme: &Theme, status: text_editor::Status) -> text_editor::Style {
    let t = tokens(theme);
    text_editor::Style {
        background: Background::Color(t.background),
        border: border(Color::TRANSPARENT, 0.0, 0.0),
        placeholder: t.text_muted,
        value: if matches!(status, text_editor::Status::Disabled) {
            t.text_disabled
        } else {
            t.text
        },
        selection: t.selection,
    }
}

/// Scrollbars: a thin scroller that darkens or lightens on hover, no rail fill.
pub fn scroll_area(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let t = tokens(theme);
    let hovered = matches!(
        status,
        scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
    );
    let mut style = scrollable::default(theme, status);
    for rail in [&mut style.vertical_rail, &mut style.horizontal_rail] {
        rail.background = None;
        rail.border = Border::default();
        rail.scroller.background = Background::Color(if hovered { t.text_muted } else { t.border });
        rail.scroller.border = border(Color::TRANSPARENT, 0.0, RADIUS);
    }
    style
}

/// Separators (sidebar edge, between toolbar groups, the split handle at rest).
pub fn separator(theme: &Theme) -> rule::Style {
    let t = tokens(theme);
    rule::Style {
        color: t.border,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

// ---- shell -----------------------------------------------------------------------------------

/// The in-window menu bar under the native title bar.
pub fn menu_bar(theme: &Theme) -> container::Style {
    let t = tokens(theme);
    container_style(t, t.surface, Border::default())
}

/// A title of the menu bar; `open` while its menu is shown.
pub fn menu_title(open: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let t = tokens(theme);
        let none = border(Color::TRANSPARENT, 0.0, RADIUS_S);
        match status {
            _ if open => button_style(Some(t.elevated), t.text, none),
            button::Status::Hovered => button_style(Some(t.elevated), t.text, none),
            button::Status::Pressed => button_style(Some(t.border), t.text, none),
            button::Status::Active => button_style(None, t.text, none),
            button::Status::Disabled => button_style(None, t.text_disabled, none),
        }
    }
}

/// An entry of an open menu: accent row on hover, as in the sidebar.
pub fn menu_item(theme: &Theme, status: button::Status) -> button::Style {
    let t = tokens(theme);
    let none = border(Color::TRANSPARENT, 0.0, RADIUS_S);
    match status {
        button::Status::Hovered | button::Status::Pressed => {
            button_style(Some(t.accent), t.on_accent, none)
        }
        button::Status::Active => button_style(None, t.text, none),
        button::Status::Disabled => button_style(None, t.text_disabled, none),
    }
}

/// The draggable divider between the input and output panels.
pub fn split(theme: &Theme) -> iced::widget::pane_grid::Style {
    use iced::widget::pane_grid::{Highlight, Line};
    let t = tokens(theme);
    iced::widget::pane_grid::Style {
        hovered_region: Highlight {
            background: Background::Color(t.selection),
            border: border(t.accent, 1.0, RADIUS),
        },
        picked_split: Line {
            color: t.accent,
            width: 2.0,
        },
        hovered_split: Line {
            color: t.accent_hover,
            width: 2.0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::super::contrast::ratio;
    use super::super::{CLOUD, MIDNIGHT};
    use super::*;

    fn themes() -> [Theme; 2] {
        [MIDNIGHT.theme(), CLOUD.theme()]
    }

    fn label_contrast(s: &button::Style) -> f32 {
        match s.background {
            Some(Background::Color(bg)) => ratio(s.text_color, bg),
            _ => f32::INFINITY,
        }
    }

    /// Every enabled button label is readable on its own fill (or, without a fill, on each
    /// surface the button can sit on).
    #[test]
    fn button_labels_meet_wcag_aa_in_every_state() {
        let states = [
            button::Status::Active,
            button::Status::Hovered,
            button::Status::Pressed,
        ];
        type ButtonStyle = fn(&Theme, button::Status) -> button::Style;
        let styles: [(&str, ButtonStyle); 3] = [
            ("primary", button_primary),
            ("secondary", button_secondary),
            ("ghost", button_ghost),
        ];
        for theme in themes() {
            let t = tokens(&theme);
            for (name, style) in styles {
                for status in states {
                    let s = style(&theme, status);
                    let on_fill = label_contrast(&s);
                    let worst = if on_fill.is_finite() {
                        on_fill
                    } else {
                        [t.background, t.surface]
                            .iter()
                            .map(|&bg| ratio(s.text_color, bg))
                            .fold(f32::INFINITY, f32::min)
                    };
                    assert!(worst >= 4.5, "{}: {name} {status:?} {worst:.2}:1", t.name);
                }
            }
            for active in [true, false] {
                for status in states {
                    let s = sidebar_item(active)(&theme, status);
                    // On its own fill, or on the sidebar background without one.
                    let on_fill = label_contrast(&s);
                    let r = if on_fill.is_finite() {
                        on_fill
                    } else {
                        ratio(s.text_color, t.background)
                    };
                    assert!(
                        r >= 4.5,
                        "{}: sidebar item {active} {status:?} {r:.2}:1",
                        t.name
                    );
                }
            }
        }
    }

    /// Hover, pressed and disabled are each visibly different from the resting state.
    #[test]
    fn interactive_states_are_distinct() {
        for theme in themes() {
            for style in [button_primary, button_secondary, button_ghost] {
                let rest = style(&theme, button::Status::Active);
                for status in [
                    button::Status::Hovered,
                    button::Status::Pressed,
                    button::Status::Disabled,
                ] {
                    assert_ne!(style(&theme, status), rest, "{status:?}");
                }
            }
            let field = text_field(&theme, text_input::Status::Active);
            let focused = text_field(&theme, text_input::Status::Focused { is_hovered: false });
            assert_ne!(field.border.color, focused.border.color);
            assert_eq!(focused.border.color, tokens(&theme).accent_hover);
        }
    }

    #[test]
    fn styles_follow_the_active_theme() {
        let dark = panel(&MIDNIGHT.theme());
        let light = panel(&CLOUD.theme());
        assert_eq!(
            dark.background,
            Some(Background::Color(MIDNIGHT.background))
        );
        assert_eq!(light.background, Some(Background::Color(CLOUD.background)));
        assert_eq!(
            text_error(&MIDNIGHT.theme()).color,
            Some(MIDNIGHT.error_text)
        );
        assert_eq!(text_error(&CLOUD.theme()).color, Some(CLOUD.error_text));
    }
}
