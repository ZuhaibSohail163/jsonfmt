//! The compact status bar: the state of the last or running operation on the left, facts
//! about the input on the right (ADR 0015 §6). Every value is real: counts come from
//! `App::input_stats`, kept current on each change, so drawing never scans the document.

use iced::widget::{Space, button, container, row, text};
use iced::{Alignment, Element, Length};
use jsonfmt_core::{IndentStyle, human_bytes};

use crate::app::{App, INPUT_PREVIEW_BYTES, Message, StatusLevel};
use crate::theme::{metrics, styles};
use crate::ui::icons::{Icon, glyph};

/// Below this window width only the cursor, line count and size are shown on the right.
const FULL_FACTS_WIDTH: f32 = 1000.0;

/// The facts on the right of the status bar, in display order.
pub fn facts(app: &App) -> Vec<String> {
    let mut facts = Vec::new();
    if let Some((line, column)) = app.cursor {
        facts.push(format!("Ln {line}, Col {column}"));
    }
    let stats = app.input_stats;
    let lines = if stats.lines == 1 {
        "1 line".to_string()
    } else {
        format!("{} lines", stats.lines)
    };
    facts.push(lines);
    facts.push(human_bytes(stats.bytes as u64));
    if app.large_input.is_some() {
        facts.push(format!(
            "Preview: first {}, read-only",
            human_bytes(INPUT_PREVIEW_BYTES as u64)
        ));
    }
    if app.shell.window.width >= FULL_FACTS_WIDTH {
        facts.push("UTF-8".into());
        facts.push(match app.settings.indent {
            IndentStyle::Spaces(n) => format!("Spaces: {n}"),
            IndentStyle::Tab => "Tabs".into(),
        });
        facts.push(app.tool().focus.input_format().to_string());
    }
    facts
}

pub fn status_bar(app: &App) -> Element<'_, Message> {
    let mut left = row![]
        .spacing(metrics::SPACE_S)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    if let Some(job) = &app.running {
        left = left
            .push(glyph(Icon::Loader, metrics::ICON).style(styles::text_accent))
            .push(text(format!("{} in progress…", job.op.label())).size(metrics::TEXT_SMALL))
            .push(
                button(text("Cancel (Esc)").size(metrics::TEXT_SMALL))
                    .padding([2, 8])
                    .style(styles::button_secondary)
                    .on_press(Message::Cancel),
            );
    } else if let Some(status) = &app.status {
        type TextStyle = fn(&iced::Theme) -> text::Style;
        let (icon, icon_style, text_style): (Icon, TextStyle, TextStyle) = match status.level {
            StatusLevel::Info => (Icon::Info, styles::text_muted, |t| text::Style {
                color: Some(crate::theme::tokens(t).text),
            }),
            StatusLevel::Success => (
                Icon::CircleCheck,
                styles::icon_success,
                styles::text_success,
            ),
            StatusLevel::Warning => (
                Icon::TriangleAlert,
                styles::icon_warning,
                styles::text_warning,
            ),
            StatusLevel::Error => (Icon::CircleX, styles::icon_error, styles::text_error),
        };
        // Messages can hold long paths without spaces: wrap inside the bar.
        left = left
            .push(glyph(icon, metrics::ICON).style(icon_style))
            .push(
                text(status.text.as_str())
                    .size(metrics::TEXT_SMALL)
                    .style(text_style)
                    .wrapping(super::EDITOR_WRAPPING)
                    .width(Length::Fill),
            )
            .push(super::tip(
                button(glyph(Icon::Close, metrics::TEXT_SMALL))
                    .padding(4)
                    .style(styles::button_ghost)
                    .on_press(Message::DismissStatus),
                "Dismiss".to_string(),
            ));
    } else {
        left = left.push(
            text("Ready")
                .size(metrics::TEXT_SMALL)
                .style(styles::text_muted),
        );
    }

    let mut right = row![].spacing(metrics::SPACE_S).align_y(Alignment::Center);
    for (i, fact) in facts(app).into_iter().enumerate() {
        if i > 0 {
            right = right.push(
                text("|")
                    .size(metrics::TEXT_SMALL)
                    .style(styles::text_muted),
            );
        }
        right = right.push(
            text(fact)
                .size(metrics::TEXT_SMALL)
                .style(styles::text_muted),
        );
    }

    container(
        // The zero-width spacer gives the bar its minimum height; long messages make it taller.
        row![
            Space::new().height(metrics::STATUS_BAR_HEIGHT - 8.0),
            left,
            Space::new().width(metrics::SPACE_S),
            right
        ]
        .spacing(metrics::SPACE_S)
        .align_y(Alignment::Center),
    )
    .padding([4, 10])
    .width(Length::Fill)
    .style(styles::status_bar)
    .into()
}
