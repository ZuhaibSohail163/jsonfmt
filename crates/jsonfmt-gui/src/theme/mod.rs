//! SyntaxDesk design system (ADR 0015, docs/DESIGN_SYSTEM.md): color tokens for the
//! Midnight Dark and Cloud Light themes, spacing and size metrics, and fonts. Widgets never
//! pick colors themselves; they use the style functions in [`styles`], which read the
//! tokens of the active theme through [`tokens`].
//!
//! The approved token values are kept as specified. Where a specified color is too faint for
//! text on one of the three surfaces, a separate `*_text` token holds a darker (light theme)
//! or lighter (dark theme) shade, and the contrast tests below pin every text/surface pair.

pub mod styles;

use iced::font::Weight;
use iced::theme::Palette;
use iced::{Color, Font, Theme};

/// `0xRRGGBB` as an opaque color.
pub const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// `0xRRGGBB` with an alpha channel (0.0 transparent to 1.0 opaque).
pub const fn rgba(hex: u32, alpha: f32) -> Color {
    let c = rgb(hex);
    Color::from_rgba(c.r, c.g, c.b, alpha)
}

/// The color tokens of one theme.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tokens {
    pub name: &'static str,
    pub is_dark: bool,
    /// Window, editors and the sidebar.
    pub background: Color,
    /// Panels, toolbar controls and the status bar.
    pub surface: Color,
    /// Hovered controls, drop-down menus, the active sidebar row's backdrop.
    pub elevated: Color,
    /// Subtle separators and panel outlines (decorative; components are told apart by fill).
    pub border: Color,
    /// Fill of the primary action (Format, Run query) and of checked boxes.
    pub accent: Color,
    /// The specified accent-hover color: focus rings, hovered outlines and icons.
    pub accent_hover: Color,
    /// Fill of the primary button while hovered. Darker than `accent`, so its white label
    /// keeps 4.5:1 (white on the specified hover color #3B82F6 is only 3.7:1).
    pub accent_fill_hover: Color,
    /// Fill of the primary button while pressed.
    pub accent_pressed: Color,
    /// Accent-colored text and the active tool's label, readable on every surface.
    pub accent_text: Color,
    /// Text and icons on an `accent` fill.
    pub on_accent: Color,
    /// Text selection in inputs and editors.
    pub selection: Color,
    pub text: Color,
    pub text_muted: Color,
    /// Disabled labels (exempt from contrast requirements, but still distinguishable).
    pub text_disabled: Color,
    /// Status colors for icons, fills and outlines (at least 3:1 on every surface).
    pub success: Color,
    pub warning: Color,
    pub error: Color,
    /// Status colors for text (at least 4.5:1 on every surface).
    pub success_text: Color,
    pub warning_text: Color,
    pub error_text: Color,
}

/// Midnight Dark (the primary theme of the reference design).
pub const MIDNIGHT: Tokens = Tokens {
    name: "Midnight Dark",
    is_dark: true,
    background: rgb(0x0D1117),
    surface: rgb(0x161B22),
    elevated: rgb(0x21262D),
    border: rgb(0x30363D),
    accent: rgb(0x2563EB),
    accent_hover: rgb(0x3B82F6),
    accent_fill_hover: rgb(0x1D4ED8),
    accent_pressed: rgb(0x1E40AF),
    // #2563EB is 3.7:1 on the background; the logo's brace blue reads well everywhere.
    accent_text: rgb(0x60A5FA),
    on_accent: rgb(0xFFFFFF),
    selection: rgba(0x2563EB, 0.45),
    text: rgb(0xE6EDF3),
    text_muted: rgb(0x8B949E),
    text_disabled: rgb(0x6E7681),
    success: rgb(0x22C55E),
    warning: rgb(0xF59E0B),
    error: rgb(0xEF4444),
    success_text: rgb(0x22C55E),
    warning_text: rgb(0xF59E0B),
    // #EF4444 is 4.0:1 on the elevated surface.
    error_text: rgb(0xF87171),
};

/// Cloud Light.
pub const CLOUD: Tokens = Tokens {
    name: "Cloud Light",
    is_dark: false,
    background: rgb(0xFFFFFF),
    surface: rgb(0xF6F8FA),
    elevated: rgb(0xEAEFF5),
    border: rgb(0xD0D7DE),
    accent: rgb(0x2563EB),
    accent_hover: rgb(0x1D4ED8),
    accent_fill_hover: rgb(0x1D4ED8),
    accent_pressed: rgb(0x1E40AF),
    // #2563EB is 4.5:1 on white but only 4.48:1 on the elevated surface.
    accent_text: rgb(0x1D4ED8),
    on_accent: rgb(0xFFFFFF),
    selection: rgba(0x2563EB, 0.25),
    text: rgb(0x24292F),
    text_muted: rgb(0x57606A),
    text_disabled: rgb(0x8C959F),
    success: rgb(0x15803D),
    // The specification has no light warning color; #F59E0B is 2.1:1 on white.
    warning: rgb(0xB45309),
    error: rgb(0xDC2626),
    // The specified #15803D and #DC2626 drop below 4.5:1 on the elevated surface.
    success_text: rgb(0x166534),
    warning_text: rgb(0x92400E),
    error_text: rgb(0xB91C1C),
};

impl Tokens {
    /// The iced theme built from these tokens. iced derives the shades of its own widgets
    /// (pick-list menus, scrollbars, tooltips) from this palette; [`styles`] overrides the
    /// rest.
    pub fn theme(&self) -> Theme {
        // Built once per theme: iced asks for the theme on every frame, and building one
        // derives its whole extended palette.
        static CACHE: [std::sync::OnceLock<Theme>; 2] = [const { std::sync::OnceLock::new() }; 2];
        CACHE[usize::from(self.is_dark)]
            .get_or_init(|| self.build_theme())
            .clone()
    }

    fn build_theme(&self) -> Theme {
        Theme::custom(
            self.name,
            Palette {
                background: self.background,
                text: self.text,
                primary: self.accent,
                success: self.success,
                warning: self.warning,
                danger: self.error,
            },
        )
    }
}

/// The tokens of `theme`: Midnight for dark themes, Cloud for light ones. This also covers
/// iced's built-in themes, so a widget styled with [`styles`] is readable in any theme.
pub fn tokens(theme: &Theme) -> &'static Tokens {
    if theme.extended_palette().is_dark {
        &MIDNIGHT
    } else {
        &CLOUD
    }
}

/// Spacing, sizes and radii (a 4 px grid).
pub mod metrics {
    pub const SPACE_XS: f32 = 4.0;
    pub const SPACE_S: f32 = 8.0;
    pub const SPACE_M: f32 = 12.0;
    pub const SPACE_L: f32 = 16.0;
    pub const SPACE_XL: f32 = 24.0;
    /// Height of buttons, drop-downs and text fields.
    pub const CONTROL_HEIGHT: f32 = 32.0;
    pub const RADIUS_S: f32 = 4.0;
    pub const RADIUS: f32 = 6.0;
    pub const SIDEBAR_WIDTH: f32 = 220.0;
    /// Width of the collapsed (icons only) sidebar.
    pub const SIDEBAR_RAIL_WIDTH: f32 = 48.0;
    pub const STATUS_BAR_HEIGHT: f32 = 28.0;
    /// Text sizes in logical pixels.
    pub const TEXT_TITLE: f32 = 22.0;
    pub const TEXT_BODY: f32 = 14.0;
    pub const TEXT_SMALL: f32 = 12.0;
    /// Sidebar category headings (upper case).
    pub const TEXT_CATEGORY: f32 = 11.0;
    pub const TEXT_EDITOR: f32 = 14.0;
    pub const ICON: f32 = 16.0;
    pub const ICON_LARGE: f32 = 20.0;
}

/// Native system fonts (no bundled text fonts, decision 8). A named family that is missing
/// falls back to the generic family, so these are safe on every machine.
pub mod fonts {
    use super::{Font, Weight};

    /// Interface text: Segoe UI on Windows, Helvetica Neue on macOS (the system font itself
    /// cannot be requested by name), the desktop's default sans-serif on Linux.
    pub const UI: Font = if cfg!(target_os = "windows") {
        Font::with_name("Segoe UI")
    } else if cfg!(target_os = "macos") {
        Font::with_name("Helvetica Neue")
    } else {
        Font::DEFAULT
    };

    /// Headings, the active tool and panel titles.
    pub const UI_SEMIBOLD: Font = Font {
        weight: Weight::Semibold,
        ..UI
    };

    /// Editors and code: Consolas (every Windows), Menlo (every macOS), the default
    /// monospace font on Linux.
    pub const MONO: Font = if cfg!(target_os = "windows") {
        Font::with_name("Consolas")
    } else if cfg!(target_os = "macos") {
        Font::with_name("Menlo")
    } else {
        Font::MONOSPACE
    };
}

#[cfg(test)]
pub(crate) mod contrast {
    use iced::Color;

    fn linear(c: f32) -> f32 {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    }

    /// WCAG 2.x relative luminance.
    pub fn luminance(c: Color) -> f32 {
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }

    /// WCAG 2.x contrast ratio, 1.0 to 21.0.
    pub fn ratio(a: Color, b: Color) -> f32 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }
}

#[cfg(test)]
mod tests {
    use super::contrast::ratio;
    use super::*;
    use crate::highlight;

    /// WCAG AA for normal text.
    const TEXT: f32 = 4.5;
    /// WCAG AA for icons, focus indicators and status marks (1.4.11).
    const NON_TEXT: f32 = 3.0;

    fn surfaces(t: &Tokens) -> [(&'static str, Color); 3] {
        [
            ("background", t.background),
            ("surface", t.surface),
            ("elevated", t.elevated),
        ]
    }

    fn check(t: &Tokens, what: &str, color: Color, min: f32) {
        for (name, surface) in surfaces(t) {
            let r = ratio(color, surface);
            assert!(
                r >= min,
                "{}: {what} on {name} is {r:.2}:1, needs {min}:1",
                t.name
            );
        }
    }

    #[test]
    fn the_specified_token_values_are_kept() {
        let hex = |c: Color| {
            let [r, g, b, _] = c.into_rgba8();
            format!("#{r:02X}{g:02X}{b:02X}")
        };
        let m = &MIDNIGHT;
        let midnight = [
            m.background,
            m.surface,
            m.elevated,
            m.border,
            m.accent,
            m.accent_hover,
            m.text,
            m.text_muted,
            m.success,
            m.warning,
            m.error,
        ]
        .map(hex);
        assert_eq!(
            midnight,
            [
                "#0D1117", "#161B22", "#21262D", "#30363D", "#2563EB", "#3B82F6", "#E6EDF3",
                "#8B949E", "#22C55E", "#F59E0B", "#EF4444"
            ]
        );
        let c = &CLOUD;
        let cloud = [
            c.background,
            c.surface,
            c.elevated,
            c.border,
            c.accent,
            c.text,
            c.text_muted,
            c.success,
            c.error,
        ]
        .map(hex);
        assert_eq!(
            cloud,
            [
                "#FFFFFF", "#F6F8FA", "#EAEFF5", "#D0D7DE", "#2563EB", "#24292F", "#57606A",
                "#15803D", "#DC2626"
            ]
        );
    }

    #[test]
    fn text_tokens_meet_wcag_aa_on_every_surface() {
        for t in [&MIDNIGHT, &CLOUD] {
            check(t, "text", t.text, TEXT);
            check(t, "muted text", t.text_muted, TEXT);
            check(t, "accent text", t.accent_text, TEXT);
            check(t, "success text", t.success_text, TEXT);
            check(t, "warning text", t.warning_text, TEXT);
            check(t, "error text", t.error_text, TEXT);
        }
    }

    #[test]
    fn labels_on_accent_fills_meet_wcag_aa() {
        for t in [&MIDNIGHT, &CLOUD] {
            for (state, fill) in [
                ("normal", t.accent),
                ("hover", t.accent_fill_hover),
                ("pressed", t.accent_pressed),
            ] {
                let r = ratio(t.on_accent, fill);
                assert!(r >= TEXT, "{}: label on {state} accent is {r:.2}:1", t.name);
            }
        }
    }

    #[test]
    fn status_and_focus_colors_meet_the_non_text_minimum() {
        for t in [&MIDNIGHT, &CLOUD] {
            check(t, "success", t.success, NON_TEXT);
            check(t, "warning", t.warning, NON_TEXT);
            check(t, "error", t.error, NON_TEXT);
            check(t, "focus ring", t.accent_hover, NON_TEXT);
            // Accent fills (primary button, checked box, active tool) sit on the background
            // or a surface. On the elevated surface the accent only marks the selected item
            // of an open menu, whose white label (checked above) carries the meaning.
            for (name, surface) in [("background", t.background), ("surface", t.surface)] {
                let r = ratio(t.accent, surface);
                assert!(
                    r >= NON_TEXT,
                    "{}: accent fill on {name} is {r:.2}:1",
                    t.name
                );
            }
        }
    }

    #[test]
    fn disabled_text_is_dimmer_than_muted_text_but_visible() {
        for t in [&MIDNIGHT, &CLOUD] {
            let (muted, disabled) = (
                ratio(t.text_muted, t.background),
                ratio(t.text_disabled, t.background),
            );
            assert!(disabled < muted, "{}", t.name);
            assert!(disabled >= 2.0, "{}: disabled {disabled:.2}:1", t.name);
        }
    }

    /// Every syntax color (highlight.rs, all languages) stays readable on the editor
    /// backgrounds, which are the background and surface tokens.
    #[test]
    fn syntax_colors_meet_wcag_aa_on_the_editor_backgrounds() {
        let classes = highlight::ALL;
        for t in [&MIDNIGHT, &CLOUD] {
            for h in classes {
                let c = highlight::color(h, t.is_dark);
                for (name, bg) in [("background", t.background), ("surface", t.surface)] {
                    let r = ratio(c, bg);
                    assert!(r >= TEXT, "{}: {h:?} on {name} is {r:.2}:1", t.name);
                }
            }
        }
    }

    #[test]
    fn tokens_follow_the_theme_brightness() {
        assert_eq!(tokens(&MIDNIGHT.theme()), &MIDNIGHT);
        assert_eq!(tokens(&CLOUD.theme()), &CLOUD);
        assert_eq!(tokens(&Theme::Dark), &MIDNIGHT);
        assert_eq!(tokens(&Theme::Light), &CLOUD);
        assert!(MIDNIGHT.theme().extended_palette().is_dark);
        assert!(!CLOUD.theme().extended_palette().is_dark);
    }

    #[test]
    fn metrics_use_the_four_pixel_grid() {
        use metrics::*;
        for v in [
            SPACE_XS,
            SPACE_S,
            SPACE_M,
            SPACE_L,
            SPACE_XL,
            CONTROL_HEIGHT,
            RADIUS_S,
            SIDEBAR_WIDTH,
            SIDEBAR_RAIL_WIDTH,
            STATUS_BAR_HEIGHT,
        ] {
            assert_eq!(v % 4.0, 0.0, "{v}");
        }
        assert!((200.0..=230.0).contains(&SIDEBAR_WIDTH));
        assert!((30.0..=34.0).contains(&CONTROL_HEIGHT));
        assert!((13.0..=14.0).contains(&TEXT_BODY));
    }
}
