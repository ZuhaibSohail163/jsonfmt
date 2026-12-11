//! Visual preview of the SyntaxDesk design system (ADR 0015, docs/DESIGN_SYSTEM.md): tokens,
//! control states, sidebar rows, status colors, an editor panel and every icon, rendered with
//! the real style functions in Midnight Dark and Cloud Light side by side.
//!
//!   cargo run -p jsonfmt-gui --example design_preview
//!   cargo run -p jsonfmt-gui --example design_preview -- --screenshot preview.png
//!
//! With `--screenshot`, the window captures itself (iced's own frame buffer; nothing else on the
//! screen is read) a few frames after opening, writes the PNG and closes. This is a development
//! aid only: it is not part of the application and shows sample labels, not application state.

#![allow(dead_code)]

#[path = "../src/highlight.rs"]
mod highlight;
#[path = "../src/theme/mod.rs"]
mod theme;
#[path = "../src/ui/mod.rs"]
mod ui;

use iced::widget::{
    Space, button, checkbox, column, container, pick_list, row, rule, text, text_input, themer,
};
use iced::{Alignment, Element, Length, Subscription, Task, Theme, window};

use theme::{CLOUD, MIDNIGHT, Tokens, fonts, metrics, styles};
use ui::icons::{self, Icon, glyph, icon_button};

#[derive(Debug, Clone)]
enum Message {
    Frame,
    Shot(window::Screenshot),
    Noop,
    Text(String),
}

struct Preview {
    screenshot: Option<String>,
    frames: u32,
    requested: bool,
}

fn main() -> iced::Result {
    let args: Vec<String> = std::env::args().collect();
    let screenshot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1).cloned());
    iced::application(
        move || Preview {
            screenshot: screenshot.clone(),
            frames: 0,
            requested: false,
        },
        update,
        view,
    )
    .title("SyntaxDesk design system preview")
    .font(icons::FONT_BYTES)
    .theme(|_: &Preview| Some(MIDNIGHT.theme()))
    .subscription(|p: &Preview| {
        if p.screenshot.is_some() && !p.requested {
            window::frames().map(|_| Message::Frame)
        } else {
            Subscription::none()
        }
    })
    .window(window::Settings {
        size: iced::Size::new(1320.0, 900.0),
        resizable: false,
        ..window::Settings::default()
    })
    .run()
}

fn update(p: &mut Preview, message: Message) -> Task<Message> {
    match message {
        Message::Frame => {
            p.frames += 1;
            if p.frames >= 8 && !p.requested {
                p.requested = true;
                return window::latest()
                    .and_then(window::screenshot)
                    .map(Message::Shot);
            }
            Task::none()
        }
        Message::Shot(shot) => {
            if let Some(path) = &p.screenshot {
                let png = encode_png(shot.size.width, shot.size.height, &shot.rgba);
                match std::fs::write(path, png) {
                    Ok(()) => eprintln!("wrote {path} ({}x{})", shot.size.width, shot.size.height),
                    Err(e) => eprintln!("{path}: {e}"),
                }
            }
            iced::exit()
        }
        Message::Noop | Message::Text(_) => Task::none(),
    }
}

type ButtonStyle = fn(&Theme, button::Status) -> button::Style;

fn view(_: &Preview) -> Element<'_, Message> {
    row![
        themer(Some(MIDNIGHT.theme()), sheet(&MIDNIGHT)),
        themer(Some(CLOUD.theme()), sheet(&CLOUD)),
    ]
    .into()
}

fn heading<'a>(label: &'a str) -> Element<'a, Message> {
    text(label.to_uppercase())
        .size(metrics::TEXT_CATEGORY)
        .font(fonts::UI_SEMIBOLD)
        .style(styles::text_muted)
        .into()
}

fn swatch<'a>(t: &'static Tokens, name: &'a str, color: iced::Color) -> Element<'a, Message> {
    let [r, g, b, _] = color.into_rgba8();
    column![
        container(Space::new())
            .width(36)
            .height(20)
            .style(move |_: &Theme| container::Style {
                background: Some(color.into()),
                border: iced::Border {
                    color: t.border,
                    width: 1.0,
                    radius: metrics::RADIUS_S.into(),
                },
                ..container::Style::default()
            }),
        text(name).size(10).style(styles::text_muted),
        text(format!("#{r:02X}{g:02X}{b:02X}"))
            .size(10)
            .font(fonts::MONO),
    ]
    .spacing(2)
    .width(52)
    .into()
}

/// A static copy of a button style in a given state (hover and pressed cannot be held in a
/// screenshot otherwise).
fn frozen<'a>(label: &'a str, style: ButtonStyle, status: button::Status) -> Element<'a, Message> {
    container(text(label).size(metrics::TEXT_BODY).font(fonts::UI))
        .padding([6, 12])
        .height(metrics::CONTROL_HEIGHT)
        .center_y(metrics::CONTROL_HEIGHT)
        .style(move |theme: &Theme| {
            let s = style(theme, status);
            container::Style {
                text_color: Some(s.text_color),
                background: s.background,
                border: s.border,
                ..container::Style::default()
            }
        })
        .into()
}

fn icon_label<'a>(icon: Icon, label: &'a str) -> Element<'a, Message> {
    row![
        glyph(icon, metrics::ICON),
        text(label).size(metrics::TEXT_BODY).font(fonts::UI)
    ]
    .spacing(metrics::SPACE_S)
    .align_y(Alignment::Center)
    .into()
}

fn sheet(t: &'static Tokens) -> Element<'static, Message> {
    let swatches = row![
        swatch(t, "background", t.background),
        swatch(t, "surface", t.surface),
        swatch(t, "elevated", t.elevated),
        swatch(t, "border", t.border),
        swatch(t, "accent", t.accent),
        swatch(t, "accent text", t.accent_text),
        swatch(t, "text", t.text),
        swatch(t, "muted", t.text_muted),
        swatch(t, "success", t.success_text),
        swatch(t, "warning", t.warning_text),
        swatch(t, "error", t.error_text),
    ]
    .spacing(metrics::SPACE_XS);

    let states = |name: &'static str, style: ButtonStyle| {
        row![
            text(name)
                .size(metrics::TEXT_SMALL)
                .width(70)
                .style(styles::text_muted),
            frozen("Rest", style, button::Status::Active),
            frozen("Hover", style, button::Status::Hovered),
            frozen("Pressed", style, button::Status::Pressed),
            frozen("Disabled", style, button::Status::Disabled),
        ]
        .spacing(metrics::SPACE_S)
        .align_y(Alignment::Center)
    };

    let toolbar = row![
        button(icon_label(Icon::Format, "Format"))
            .style(styles::button_primary)
            .height(metrics::CONTROL_HEIGHT)
            .on_press(Message::Noop),
        button(icon_label(Icon::Minify, "Minify"))
            .style(styles::button_secondary)
            .height(metrics::CONTROL_HEIGHT)
            .on_press(Message::Noop),
        button(icon_label(Icon::ShieldCheck, "Validate"))
            .style(styles::button_secondary)
            .height(metrics::CONTROL_HEIGHT)
            .on_press(Message::Noop),
        pick_list(["2 spaces", "4 spaces", "Tab"], Some("2 spaces"), |_| {
            Message::Noop
        })
        .style(styles::drop_down)
        .menu_style(styles::drop_down_menu),
        checkbox(true)
            .label("Sort keys")
            .style(styles::check_box)
            .on_toggle(|_| Message::Noop),
    ]
    .spacing(metrics::SPACE_S)
    .align_y(Alignment::Center);

    let sidebar_row = |icon: Icon, label: &'static str, active: bool| {
        button(icon_label(icon, label))
            .style(styles::sidebar_item(active))
            .width(Length::Fill)
            .padding([6, 10])
            .on_press(Message::Noop)
    };
    let sidebar = container(
        column![
            text_input("Search tools…   Ctrl+K", "")
                .on_input(Message::Text)
                .style(styles::text_field)
                .padding([7, 10]),
            heading("JSON"),
            sidebar_row(Icon::Braces, "JSON Formatter", true),
            sidebar_row(Icon::Minify, "JSON Minify", false),
            sidebar_row(Icon::ShieldCheck, "JSON Validator", false),
            sidebar_row(Icon::ListTree, "JSON Tree Viewer", false),
            heading("Converters"),
            sidebar_row(Icon::CodeXml, "JSON to XML", false),
        ]
        .spacing(metrics::SPACE_XS),
    )
    .width(metrics::SIDEBAR_WIDTH)
    .padding(metrics::SPACE_S)
    .style(styles::sidebar);

    let status = |icon: Icon,
                  label: &'static str,
                  icon_style: fn(&Theme) -> text::Style,
                  text_style: fn(&Theme) -> text::Style| {
        row![
            glyph(icon, metrics::ICON).style(icon_style),
            text(label).size(metrics::TEXT_SMALL).style(text_style)
        ]
        .spacing(metrics::SPACE_XS)
        .align_y(Alignment::Center)
    };
    let status_bar = container(
        row![
            status(
                Icon::CircleCheck,
                "Valid JSON",
                styles::icon_success,
                styles::text_success
            ),
            status(
                Icon::TriangleAlert,
                "Large file preview",
                styles::icon_warning,
                styles::text_warning
            ),
            status(
                Icon::CircleX,
                "Invalid JSON",
                styles::icon_error,
                styles::text_error
            ),
            Space::new().width(Length::Fill),
            text("UTF-8")
                .size(metrics::TEXT_SMALL)
                .style(styles::text_muted),
        ]
        .spacing(metrics::SPACE_L)
        .align_y(Alignment::Center),
    )
    .padding([4, 10])
    .height(metrics::STATUS_BAR_HEIGHT)
    .style(styles::status_bar);

    let panel = container(column![
        container(
            row![
                glyph(Icon::FileJson, metrics::ICON),
                text("Input")
                    .font(fonts::UI_SEMIBOLD)
                    .size(metrics::TEXT_BODY),
                text("Untitled.json")
                    .size(metrics::TEXT_SMALL)
                    .style(styles::text_muted),
                Space::new().width(Length::Fill),
                icon_button(Icon::FolderOpen, "Open file (Ctrl+O)", Some(Message::Noop)),
                icon_button(
                    Icon::Copy,
                    "Copy output (Ctrl+Shift+C)",
                    Some(Message::Noop)
                ),
                icon_button(Icon::Save, "Save output (Ctrl+S)", None::<Message>),
            ]
            .spacing(metrics::SPACE_S)
            .align_y(Alignment::Center)
        )
        .padding([2, 8])
        .style(styles::panel_header),
        container(
            column![
                code_line(
                    t,
                    &[(
                        "{",
                        highlight::Highlight::Token(jsonfmt_core::domain::TokenKind::Punctuation)
                    )]
                ),
                code_line(
                    t,
                    &[
                        (
                            "  \"name\"",
                            highlight::Highlight::Token(jsonfmt_core::domain::TokenKind::Key)
                        ),
                        (
                            ": ",
                            highlight::Highlight::Token(
                                jsonfmt_core::domain::TokenKind::Punctuation
                            )
                        ),
                        (
                            "\"SyntaxDesk\"",
                            highlight::Highlight::Token(jsonfmt_core::domain::TokenKind::String)
                        ),
                        (
                            ",",
                            highlight::Highlight::Token(
                                jsonfmt_core::domain::TokenKind::Punctuation
                            )
                        ),
                    ]
                ),
                code_line(
                    t,
                    &[
                        (
                            "  \"lines\"",
                            highlight::Highlight::Token(jsonfmt_core::domain::TokenKind::Key)
                        ),
                        (
                            ": ",
                            highlight::Highlight::Token(
                                jsonfmt_core::domain::TokenKind::Punctuation
                            )
                        ),
                        (
                            "14",
                            highlight::Highlight::Token(jsonfmt_core::domain::TokenKind::Number)
                        ),
                        (
                            ", ",
                            highlight::Highlight::Token(
                                jsonfmt_core::domain::TokenKind::Punctuation
                            )
                        ),
                        (
                            "\"ok\"",
                            highlight::Highlight::Token(jsonfmt_core::domain::TokenKind::Key)
                        ),
                        (
                            ": ",
                            highlight::Highlight::Token(
                                jsonfmt_core::domain::TokenKind::Punctuation
                            )
                        ),
                        (
                            "true",
                            highlight::Highlight::Token(jsonfmt_core::domain::TokenKind::Boolean)
                        ),
                        (
                            ", ",
                            highlight::Highlight::Token(
                                jsonfmt_core::domain::TokenKind::Punctuation
                            )
                        ),
                        (
                            "null",
                            highlight::Highlight::Token(jsonfmt_core::domain::TokenKind::Null)
                        ),
                    ]
                ),
                code_line(
                    t,
                    &[(
                        "}",
                        highlight::Highlight::Token(jsonfmt_core::domain::TokenKind::Punctuation)
                    )]
                ),
            ]
            .spacing(2)
        )
        .padding(10),
    ])
    .style(styles::panel);

    let icons = Icon::ALL
        .chunks(4)
        .fold(column![].spacing(6), |col, chunk| {
            col.push(
                chunk
                    .iter()
                    .fold(row![].spacing(metrics::SPACE_S), |r, &icon| {
                        r.push(
                            row![
                                glyph(icon, metrics::ICON),
                                text(icon.lucide_name()).size(11).font(fonts::MONO)
                            ]
                            .spacing(6)
                            .width(140)
                            .align_y(Alignment::Center),
                        )
                    }),
            )
        });

    let header = row![
        container(glyph(Icon::Braces, metrics::ICON_LARGE))
            .center_x(40)
            .center_y(40)
            .style(styles::header_icon),
        column![
            text("JSON Formatter")
                .size(metrics::TEXT_TITLE)
                .font(fonts::UI_SEMIBOLD),
            text("Format, indent and organize JSON data.")
                .size(metrics::TEXT_BODY)
                .style(styles::text_muted),
        ]
        .spacing(2),
        Space::new().width(Length::Fill),
        text(t.name)
            .size(metrics::TEXT_SMALL)
            .style(styles::text_accent),
    ]
    .spacing(metrics::SPACE_M)
    .align_y(Alignment::Center);

    let content = column![
        header,
        swatches,
        rule::horizontal(1).style(styles::separator),
        toolbar,
        states("Primary", styles::button_primary),
        states("Secondary", styles::button_secondary),
        states("Ghost", styles::button_ghost),
        row![
            sidebar,
            column![panel, status_bar].spacing(metrics::SPACE_S)
        ]
        .spacing(metrics::SPACE_M),
        rule::horizontal(1).style(styles::separator),
        icons,
    ]
    .spacing(metrics::SPACE_M)
    .padding(metrics::SPACE_L);

    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(styles::app_background)
        .into()
}

fn code_line(
    t: &'static Tokens,
    parts: &[(&'static str, highlight::Highlight)],
) -> Element<'static, Message> {
    parts
        .iter()
        .fold(row![], |r, &(s, h)| {
            let color = highlight::color(h, t.is_dark);
            r.push(
                text(s)
                    .font(fonts::MONO)
                    .size(metrics::TEXT_EDITOR)
                    .style(move |_: &Theme| text::Style { color: Some(color) }),
            )
        })
        .into()
}

// ---- a minimal PNG writer (stored deflate blocks; preview images only) ----------------------

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width * height * 4 + height) as usize);
    for y in 0..height as usize {
        raw.push(0); // no filter
        let row = width as usize * 4;
        raw.extend_from_slice(&rgba[y * row..(y + 1) * row]);
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}
