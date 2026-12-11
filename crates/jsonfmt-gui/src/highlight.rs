//! Syntax highlighting for the editors (Task 1062).
//!
//! iced's `text_editor` highlights line by line through the
//! [`highlighter::Highlighter`] trait and re-highlights only lines that
//! changed, so editing stays incremental. Token classes come from the shared
//! core (`jsonfmt_core::domain::tokenize_line`); this module only chooses
//! colors. Highlighting never changes the text: selection, cursor movement,
//! copy and paste behave exactly as without it.
//!
//! Colors are fixed per theme brightness and checked against the light and
//! dark editor backgrounds for WCAG AA contrast (4.5:1) in the tests below.

use std::ops::Range;

use iced::advanced::text::highlighter::{self, Format};
use iced::font::Weight;
use iced::{Color, Font, Theme};
use jsonfmt_core::OutputFormat;
use jsonfmt_core::domain::{
    TokenKind, tokenize_line, tokenize_typescript_line, tokenize_xml_line, tokenize_yaml_line,
};

/// What the text in an editor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    /// JSON: keys, strings, numbers, literals, punctuation, invalid text.
    Json,
    /// `jsonfmt diff` text: `+`, `-` and `~` lines.
    Diff,
    /// XML: tags, attributes, values, entity references, comments.
    Xml,
    /// YAML: keys, scalars by type, indicators, anchors and tags, comments.
    Yaml,
    /// TypeScript declarations: keywords, types, member names, literals, comments.
    TypeScript,
    /// No highlighting (CSV, plain text).
    Plain,
}

impl Language {
    /// The highlighting for an output in `format`, decided by the format that was actually
    /// produced (never by the selected tool). JSON Schema is JSON.
    pub fn of(format: OutputFormat) -> Self {
        match format {
            OutputFormat::Xml => Self::Xml,
            OutputFormat::Yaml => Self::Yaml,
            OutputFormat::TypeScript => Self::TypeScript,
            OutputFormat::JsonSchema => Self::Json,
            OutputFormat::Csv => Self::Plain,
        }
    }
}

/// A highlighted range's class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Highlight {
    Token(TokenKind),
    Added,
    Removed,
    Changed,
}

/// [`highlighter::Highlighter`] for [`Language`]s. JSON lines are independent
/// (strings cannot span lines), so no state is carried between lines.
#[derive(Debug)]
pub struct Highlighter {
    language: Language,
    current_line: usize,
}

impl highlighter::Highlighter for Highlighter {
    type Settings = Language;
    type Highlight = Highlight;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Highlight)>;

    fn new(settings: &Language) -> Self {
        Self {
            language: *settings,
            current_line: 0,
        }
    }

    fn update(&mut self, new_settings: &Language) {
        self.language = *new_settings;
        self.current_line = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.current_line = self.current_line.min(line);
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.current_line += 1;
        highlight_line(self.language, line).into_iter()
    }

    fn current_line(&self) -> usize {
        self.current_line
    }
}

/// The highlighted ranges of one line.
pub fn highlight_line(language: Language, line: &str) -> Vec<(Range<usize>, Highlight)> {
    match language {
        Language::Json => tokens(tokenize_line(line)),
        Language::Xml => tokens(tokenize_xml_line(line)),
        Language::Yaml => tokens(tokenize_yaml_line(line)),
        Language::TypeScript => tokens(tokenize_typescript_line(line)),
        Language::Diff => {
            let class = if line.starts_with("+ ") {
                Some(Highlight::Added)
            } else if line.starts_with("- ") {
                Some(Highlight::Removed)
            } else if line.starts_with("~ ") {
                Some(Highlight::Changed)
            } else {
                None
            };
            class.map(|c| (0..line.len(), c)).into_iter().collect()
        }
        Language::Plain => Vec::new(),
    }
}

fn tokens(tokens: Vec<jsonfmt_core::domain::Token>) -> Vec<(Range<usize>, Highlight)> {
    tokens
        .into_iter()
        .map(|t| (t.range, Highlight::Token(t.kind)))
        .collect()
}

/// `to_format` for `text_editor::highlight_with`: theme-dependent color; bold
/// for invalid text so it does not rely on color alone.
pub fn format(highlight: &Highlight, theme: &Theme) -> Format<Font> {
    Format {
        color: Some(color(*highlight, theme.extended_palette().is_dark)),
        font: matches!(highlight, Highlight::Token(TokenKind::Invalid)).then_some(Font {
            weight: Weight::Bold,
            ..Font::MONOSPACE
        }),
    }
}

const fn rgb(hex: u32) -> Color {
    Color::from_rgb8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The color of `highlight` on a light (`dark == false`) or dark background.
pub fn color(highlight: Highlight, dark: bool) -> Color {
    use Highlight::*;
    use TokenKind as T;
    let (light, dark_color) = match highlight {
        Token(T::Key) => (0x0451A5, 0x9CDCFE),
        Token(T::String) => (0xA31515, 0xCE9178),
        Token(T::Number) => (0x00704A, 0xB5CEA8),
        Token(T::Boolean) => (0x0000FF, 0x6FB0E6),
        Token(T::Null) => (0x795E26, 0xD7A8D4),
        Token(T::Punctuation) => (0x555555, 0xA8A8A8),
        Token(T::Invalid) => (0xC62828, 0xF48771),
        Token(T::Comment) => (0x3B7A2E, 0x8FBF7A),
        Token(T::Keyword) => (0xAF00DB, 0xD19FE8),
        Token(T::Tag) => (0x800000, 0x569CD6),
        Token(T::Type) => (0x1F6F8B, 0x4EC9B0),
        Added => (0x116329, 0x7EE787),
        Removed => (0x82071E, 0xFFA198),
        Changed => (0x7D4E00, 0xE3B341),
    };
    rgb(if dark { dark_color } else { light })
}

/// Every highlight class, for the contrast and distinctness tests here and in `theme`.
#[cfg(test)]
pub(crate) const ALL: [Highlight; 14] = [
    Highlight::Token(TokenKind::Key),
    Highlight::Token(TokenKind::String),
    Highlight::Token(TokenKind::Number),
    Highlight::Token(TokenKind::Boolean),
    Highlight::Token(TokenKind::Null),
    Highlight::Token(TokenKind::Punctuation),
    Highlight::Token(TokenKind::Invalid),
    Highlight::Token(TokenKind::Comment),
    Highlight::Token(TokenKind::Keyword),
    Highlight::Token(TokenKind::Tag),
    Highlight::Token(TokenKind::Type),
    Highlight::Added,
    Highlight::Removed,
    Highlight::Changed,
];

#[cfg(test)]
mod tests {
    use super::*;
    use iced::advanced::text::highlighter::Highlighter as _;
    use iced::theme::Palette;

    fn relative_luminance(c: Color) -> f32 {
        let lin = |v: f32| {
            if v <= 0.039_28 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
    }

    fn contrast(a: Color, b: Color) -> f32 {
        let (la, lb) = (relative_luminance(a), relative_luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    use super::ALL;

    /// Every color meets WCAG AA (4.5:1) on the editor background of the
    /// built-in light and dark themes.
    #[test]
    fn colors_are_readable_in_light_and_dark_themes() {
        for h in ALL {
            let light = contrast(color(h, false), Palette::LIGHT.background);
            let dark = contrast(color(h, true), Palette::DARK.background);
            assert!(light >= 4.5, "{h:?} on light: {light:.2}");
            assert!(dark >= 4.5, "{h:?} on dark: {dark:.2}");
        }
        assert!(Theme::Dark.extended_palette().is_dark);
        assert!(!Theme::Light.extended_palette().is_dark);
    }

    #[test]
    fn token_classes_have_distinct_colors() {
        for dark in [false, true] {
            let mut seen: Vec<Color> = Vec::new();
            for h in ALL {
                let c = color(h, dark);
                assert!(!seen.contains(&c), "{h:?} reuses a color (dark={dark})");
                seen.push(c);
            }
        }
    }

    #[test]
    fn json_diff_and_plain_lines() {
        let json = highlight_line(Language::Json, r#"  "a": [1, true, null, "x"],"#);
        let classes: Vec<Highlight> = json.iter().map(|(_, h)| *h).collect();
        assert_eq!(
            classes,
            [
                Highlight::Token(TokenKind::Key),
                Highlight::Token(TokenKind::Punctuation),
                Highlight::Token(TokenKind::Punctuation),
                Highlight::Token(TokenKind::Number),
                Highlight::Token(TokenKind::Punctuation),
                Highlight::Token(TokenKind::Boolean),
                Highlight::Token(TokenKind::Punctuation),
                Highlight::Token(TokenKind::Null),
                Highlight::Token(TokenKind::Punctuation),
                Highlight::Token(TokenKind::String),
                Highlight::Token(TokenKind::Punctuation),
                Highlight::Token(TokenKind::Punctuation),
            ]
        );
        assert_eq!(
            highlight_line(Language::Diff, "+ $['a']: 1"),
            [(0..11, Highlight::Added)]
        );
        assert_eq!(
            highlight_line(Language::Diff, "- x")[0].1,
            Highlight::Removed
        );
        assert_eq!(
            highlight_line(Language::Diff, "~ x")[0].1,
            Highlight::Changed
        );
        assert!(highlight_line(Language::Diff, "3 differences.").is_empty());
        assert!(highlight_line(Language::Plain, "{\"a\":1}").is_empty());
    }

    #[test]
    fn invalid_text_is_bold_and_others_keep_the_font() {
        let invalid = format(&Highlight::Token(TokenKind::Invalid), &Theme::Light);
        assert_eq!(invalid.font.map(|f| f.weight), Some(Weight::Bold));
        assert!(
            format(&Highlight::Token(TokenKind::Key), &Theme::Dark)
                .font
                .is_none()
        );
        assert_eq!(
            format(&Highlight::Token(TokenKind::Key), &Theme::Dark).color,
            Some(color(Highlight::Token(TokenKind::Key), true))
        );
    }

    #[test]
    fn highlighter_tracks_changed_lines() {
        let mut h = Highlighter::new(&Language::Json);
        for line in ["{", "  \"a\": 1", "}"] {
            let _ = h.highlight_line(line).count();
        }
        assert_eq!(h.current_line(), 3);
        h.change_line(1);
        assert_eq!(h.current_line(), 1, "re-highlight from the changed line");
        h.update(&Language::Plain);
        assert_eq!(h.current_line(), 0);
        assert_eq!(h.highlight_line("{\"a\":1}").count(), 0);
    }

    #[test]
    fn xml_yaml_and_typescript_lines() {
        let classes = |language, line| -> Vec<Highlight> {
            highlight_line(language, line)
                .into_iter()
                .map(|(_, h)| h)
                .collect()
        };
        use TokenKind as T;
        let tok = Highlight::Token;
        assert_eq!(
            classes(Language::Xml, "  <a>x</a>"),
            [
                tok(T::Punctuation),
                tok(T::Tag),
                tok(T::Punctuation),
                tok(T::Punctuation),
                tok(T::Tag),
                tok(T::Punctuation)
            ]
        );
        assert_eq!(
            classes(Language::Yaml, r#"  - "k": true"#),
            [
                tok(T::Punctuation),
                tok(T::Key),
                tok(T::Punctuation),
                tok(T::Boolean)
            ]
        );
        assert_eq!(
            classes(Language::TypeScript, "export interface Root {"),
            [
                tok(T::Keyword),
                tok(T::Keyword),
                tok(T::Type),
                tok(T::Punctuation)
            ]
        );
        assert!(classes(Language::Plain, "a,b,\"=1\"").is_empty());
    }

    /// Truncated output (a preview ends anywhere, even inside a character's line) is
    /// highlighted without panicking, and every range stays inside the line.
    #[test]
    fn truncated_lines_are_safe_in_every_language() {
        let samples = [
            r#"<?xml version="1.0" encoding="UTF-8"?><a b="é">&amp;😀</a><!-- c -->"#,
            r#"  - "ключ": "значение" # 注释 &a *b !c [1, {x: ~}]"#,
            r#"  "名前"?: string | null; /* c */ // d `t`"#,
        ];
        for language in [
            Language::Json,
            Language::Diff,
            Language::Xml,
            Language::Yaml,
            Language::TypeScript,
            Language::Plain,
        ] {
            for sample in samples {
                for (cut, _) in sample.char_indices() {
                    let line = &sample[..cut];
                    for (range, _) in highlight_line(language, line) {
                        assert!(range.start < range.end && range.end <= line.len());
                        assert!(line.is_char_boundary(range.start));
                        assert!(line.is_char_boundary(range.end));
                    }
                }
            }
        }
    }
}
