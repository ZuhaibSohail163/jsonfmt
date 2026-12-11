//! Interface icons from the bundled Lucide icon font (ADR 0015; font, license and provenance
//! in assets/fonts/lucide/). Icons are text glyphs, so they take the color of the text style
//! around them and scale with the text size. No other icon crate or SVG renderer is used.
//!
//! Only the icons listed in [`Icon`] are used; each maps a Lucide icon name to its codepoint
//! in the bundled font (from the package's `font/codepoints.json`); the tests check every
//! codepoint against the font file itself.

use iced::alignment::{Horizontal, Vertical};
use iced::widget::text::{LineHeight, Shaping};
use iced::widget::{Text, button, container, text, tooltip};
use iced::{Element, Font, Length};

use crate::theme::{metrics, styles};

/// The Lucide font file (lucide-static 1.89.0, ISC; see assets/fonts/lucide/README.md).
/// Registered with the application at start-up (`iced::application(..).font(..)`).
pub const FONT_BYTES: &[u8] = include_bytes!("../../../../assets/fonts/lucide/lucide.ttf");

/// The family name inside the font file.
pub const FONT_FAMILY: &str = "lucide";

pub const FONT: Font = Font::with_name(FONT_FAMILY);

macro_rules! icons {
    ($($variant:ident = $name:literal, $codepoint:literal;)+) => {
        /// An interface icon (Lucide name in the comment of each use).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        // The table also names icons kept for coming workspaces (JSON Patch view, overflow
        // menus); the font contains them anyway, so listing them costs nothing.
        #[allow(dead_code)]
        pub enum Icon { $($variant,)+ }

        impl Icon {
            #[allow(dead_code, reason = "used by the tests and the design preview")]
            pub const ALL: &'static [Icon] = &[$(Icon::$variant,)+];

            #[allow(dead_code, reason = "used by the tests and the design preview")]
            /// The icon's name in the [Lucide icon library](https://lucide.dev/icons/).
            pub const fn lucide_name(self) -> &'static str {
                match self { $(Icon::$variant => $name,)+ }
            }

            /// The glyph's codepoint in the bundled font (Unicode private use area).
            pub const fn codepoint(self) -> char {
                match self { $(Icon::$variant => $codepoint,)+ }
            }
        }
    };
}

icons! {
    // Tools (sidebar and workspace headers)
    Braces = "braces", '\u{E36A}';
    Minify = "minimize-2", '\u{E11B}';
    ShieldCheck = "shield-check", '\u{E1FF}';
    ListTree = "list-tree", '\u{E408}';
    SearchCode = "search-code", '\u{E4AB}';
    GitCompare = "git-compare", '\u{E359}';
    CodeXml = "code-xml", '\u{E206}';
    Sheet = "sheet", '\u{E157}';
    FileText = "file-text", '\u{E0CC}';
    FileCode = "file-code", '\u{E0C3}';
    Layers = "layers", '\u{E529}';
    // Bottom navigation
    Settings = "settings", '\u{E154}';
    RefreshCw = "refresh-cw", '\u{E145}';
    Info = "info", '\u{E0F9}';
    // Shell chrome
    Search = "search", '\u{E151}';
    PanelLeftClose = "panel-left-close", '\u{E21C}';
    PanelLeftOpen = "panel-left-open", '\u{E21D}';
    ChevronDown = "chevron-down", '\u{E06D}';
    ChevronRight = "chevron-right", '\u{E06F}';
    ChevronUp = "chevron-up", '\u{E070}';
    Close = "x", '\u{E1B2}';
    More = "ellipsis", '\u{E0B6}';
    Check = "check", '\u{E06C}';
    Keyboard = "keyboard", '\u{E284}';
    Exit = "log-out", '\u{E10E}';
    // Documents and actions
    FolderOpen = "folder-open", '\u{E247}';
    FilePlus = "file-plus", '\u{E0C9}';
    ClipboardPaste = "clipboard-paste", '\u{E3E8}';
    Copy = "copy", '\u{E09E}';
    Save = "save", '\u{E14D}';
    FileJson = "file-json", '\u{E36B}';
    Format = "wand-sparkles", '\u{E357}';
    Run = "play", '\u{E13C}';
    TextView = "align-left", '\u{E185}';
    FileDiff = "file-diff", '\u{E317}';
    CollapseAll = "list-collapse", '\u{E59B}';
    // Themes
    Sun = "sun", '\u{E178}';
    Moon = "moon", '\u{E11E}';
    Monitor = "monitor", '\u{E11D}';
    // Status
    CircleCheck = "circle-check", '\u{E226}';
    CircleX = "circle-x", '\u{E084}';
    TriangleAlert = "triangle-alert", '\u{E193}';
    Loader = "loader-circle", '\u{E10A}';
}

/// `icon` as a text widget of `size` logical pixels, centered in a square box.
pub fn glyph<'a>(icon: Icon, size: f32) -> Text<'a> {
    text(icon.codepoint().to_string())
        .font(FONT)
        .size(size)
        .line_height(LineHeight::Relative(1.0))
        .shaping(Shaping::Basic)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
}

/// An icon-only button. It always has a tooltip, because the glyph alone does not say what the
/// button does (and iced 0.14 has no screen-reader labels). `None` disables the button.
pub fn icon_button<'a, M: Clone + 'a>(
    icon: Icon,
    label: &'a str,
    on_press: Option<M>,
) -> Element<'a, M> {
    let size = metrics::CONTROL_HEIGHT;
    let content = container(glyph(icon, metrics::ICON))
        .center_x(Length::Fixed(size))
        .center_y(Length::Fixed(size));
    let b = button(content)
        .padding(0)
        .style(styles::button_ghost)
        .on_press_maybe(on_press);
    tooltip(
        b,
        container(text(label).size(metrics::TEXT_SMALL))
            .padding([4, 8])
            .style(styles::tooltip),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use skrifa::MetadataProvider;
    use std::collections::HashSet;

    fn face() -> skrifa::FontRef<'static> {
        skrifa::FontRef::new(FONT_BYTES).expect("the bundled Lucide font parses")
    }

    #[test]
    fn the_font_family_matches_the_name_used_by_the_widgets() {
        let face = face();
        let families: Vec<String> = face
            .localized_strings(skrifa::string::StringId::FAMILY_NAME)
            .map(|s| s.to_string())
            .collect();
        assert!(families.iter().any(|f| f == FONT_FAMILY), "{families:?}");
    }

    /// Every codepoint has a real (non-empty) glyph in the bundled font. The font carries no
    /// glyph names (`post` table version 3), so the name-to-codepoint table is taken from the
    /// package's `font/codepoints.json` (assets/fonts/lucide/README.md), and the design-system
    /// preview shows each glyph next to its name.
    #[test]
    fn every_icon_has_a_glyph_in_the_bundled_font() {
        let face = face();
        let charmap = face.charmap();
        let metrics = face.glyph_metrics(
            skrifa::instance::Size::unscaled(),
            skrifa::instance::LocationRef::default(),
        );
        for &icon in Icon::ALL {
            let cp = icon.codepoint();
            let glyph = charmap
                .map(cp)
                .unwrap_or_else(|| panic!("{icon:?}: no glyph for U+{:04X}", cp as u32));
            let bbox = metrics.bounds(glyph);
            assert!(
                bbox.is_some_and(|b| b.x_max > b.x_min && b.y_max > b.y_min),
                "{icon:?}: empty glyph"
            );
        }
    }

    #[test]
    fn icons_are_unique() {
        let codepoints: HashSet<char> = Icon::ALL.iter().map(|i| i.codepoint()).collect();
        let names: HashSet<&str> = Icon::ALL.iter().map(|i| i.lucide_name()).collect();
        assert_eq!(codepoints.len(), Icon::ALL.len());
        assert_eq!(names.len(), Icon::ALL.len());
        assert!(
            Icon::ALL
                .iter()
                .all(|i| ('\u{E000}'..='\u{F8FF}').contains(&i.codepoint()))
        );
    }

    /// The font file is the verified upstream file (assets/fonts/lucide/README.md); replacing
    /// it must update the README, the notices and this hash together.
    #[test]
    fn the_bundled_font_is_the_documented_release() {
        let readme = include_str!("../../../../assets/fonts/lucide/README.md");
        assert!(
            readme.contains("f340014d4734ef96b1b6fc062d9d91143f368093e4b8e467997f51346e47b3e5")
        );
        assert_eq!(FONT_BYTES.len(), 1_065_624);
    }

    /// The release's third-party notices reproduce the font's license file in full
    /// (ISC and the MIT notice with the list of Feather-derived icons).
    #[test]
    fn the_notices_reproduce_the_font_license() {
        let license = include_str!("../../../../assets/fonts/lucide/LICENSE").replace("\r\n", "\n");
        let notices = include_str!("../../../../about.hbs").replace("\r\n", "\n");
        let escaped = license
            .trim_end()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        assert!(
            notices.contains(&escaped),
            "about.hbs lacks the exact Lucide LICENSE text"
        );
        assert!(notices.contains("lucide-static 1.89.0"));
    }
}
