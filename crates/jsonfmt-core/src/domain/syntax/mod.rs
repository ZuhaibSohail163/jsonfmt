//! Token classification for syntax highlighting (Task 1062; XML, YAML and TypeScript in
//! v0.3.0). Presentation only: nothing here parses, validates or converts, and every
//! tokenizer accepts any text, including truncated or malformed output, without failing.
//!
//! The JSON tokenizer:
//!
//! [`tokenize_line`] classifies one line at a time. JSON strings cannot
//! contain raw line breaks, so lines are independent: an editor can
//! re-highlight only the lines that changed. A string is a *key* when the
//! next non-blank character on the same line is `:` (a key whose colon is on
//! the next line is shown as a string). Characters that cannot start a JSON
//! token are [`TokenKind::Invalid`], as is an unterminated string.
//! Classification is lexical only; it does not validate structure.

use std::ops::Range;

mod typescript;
mod xml;
mod yaml;

pub use typescript::tokenize_typescript_line;
pub use xml::tokenize_xml_line;
pub use yaml::tokenize_yaml_line;

/// The class of a token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    /// An object member name.
    Key,
    /// A string value.
    String,
    /// A number.
    Number,
    /// `true` or `false`.
    Boolean,
    /// `null`.
    Null,
    /// `{ } [ ] , :`
    Punctuation,
    /// A comment (YAML `#`, TypeScript `//` and `/* */`, XML `<!-- -->`); never in JSON.
    Comment,
    /// A reserved word (TypeScript `export`, `interface`, …), a YAML anchor, alias or tag, or
    /// an XML entity reference; never in JSON.
    Keyword,
    /// An XML element or processing-instruction name; never in JSON.
    Tag,
    /// A TypeScript type name or built-in type; never in JSON.
    Type,
    /// Text that cannot be JSON here (bad literal, stray character,
    /// unterminated string).
    Invalid,
}

/// A classified range of a line (byte offsets, always on char boundaries).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// Byte range within the line.
    pub range: Range<usize>,
    /// Its class.
    pub kind: TokenKind,
}

/// Classifies the tokens of one line of JSON text; whitespace is skipped.
///
/// ```
/// use jsonfmt_core::domain::{tokenize_line, TokenKind};
/// let kinds: Vec<TokenKind> = tokenize_line(r#"  "id": 42,"#).iter().map(|t| t.kind).collect();
/// assert_eq!(kinds, [TokenKind::Key, TokenKind::Punctuation, TokenKind::Number, TokenKind::Punctuation]);
/// ```
pub fn tokenize_line(line: &str) -> Vec<Token> {
    let bytes = line.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let kind = match bytes[i] {
            b' ' | b'\t' | b'\r' | b'\n' => {
                i += 1;
                continue;
            }
            b'{' | b'}' | b'[' | b']' | b',' | b':' => {
                i += 1;
                TokenKind::Punctuation
            }
            b'"' => {
                i += 1;
                let mut closed = false;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' => i += 2,
                        b'"' => {
                            i += 1;
                            closed = true;
                            break;
                        }
                        _ => i += 1,
                    }
                }
                i = i.min(bytes.len());
                if !closed {
                    TokenKind::Invalid
                } else if next_non_blank(bytes, i) == Some(b':') {
                    TokenKind::Key
                } else {
                    TokenKind::String
                }
            }
            b'-' | b'0'..=b'9' => {
                while i < bytes.len()
                    && matches!(bytes[i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                {
                    i += 1;
                }
                TokenKind::Number
            }
            b if b.is_ascii_alphabetic() => {
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                match &line[start..i] {
                    "true" | "false" => TokenKind::Boolean,
                    "null" => TokenKind::Null,
                    _ => TokenKind::Invalid,
                }
            }
            _ => {
                // One (possibly multi-byte) character that cannot start a token.
                i += line[i..].chars().next().map_or(1, char::len_utf8);
                TokenKind::Invalid
            }
        };
        tokens.push(Token {
            range: start..i,
            kind,
        });
    }
    tokens
}

pub(super) fn next_non_blank(bytes: &[u8], from: usize) -> Option<u8> {
    bytes[from.min(bytes.len())..]
        .iter()
        .copied()
        .find(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
}

/// Scans a string that opens with `quote` at `start`. `backslash`: `\` escapes the next byte
/// (JSON, YAML double quotes, TypeScript); `doubled`: a doubled quote is a literal quote (YAML
/// single quotes). Returns the end (after the closing quote, or the line end) and whether the
/// string was closed. The end is always a char boundary: it follows an ASCII quote or is the
/// line end.
pub(super) fn quoted(
    bytes: &[u8],
    start: usize,
    quote: u8,
    backslash: bool,
    doubled: bool,
) -> (usize, bool) {
    let mut i = start + 1;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' if backslash => i += 2,
            b if b == quote => {
                if doubled && bytes.get(i + 1) == Some(&quote) {
                    i += 2;
                } else {
                    return (i + 1, true);
                }
            }
            _ => i += 1,
        }
    }
    (bytes.len(), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(line: &str) -> Vec<(&str, TokenKind)> {
        tokenize_line(line)
            .into_iter()
            .map(|t| (&line[t.range], t.kind))
            .collect()
    }

    use TokenKind::*;

    #[test]
    fn classifies_every_token_kind() {
        assert_eq!(
            kinds(r#"{"k": "v", "n": -1.5e3, "b": true, "f": false, "z": null, "a": [1]}"#),
            [
                ("{", Punctuation),
                ("\"k\"", Key),
                (":", Punctuation),
                ("\"v\"", String),
                (",", Punctuation),
                ("\"n\"", Key),
                (":", Punctuation),
                ("-1.5e3", Number),
                (",", Punctuation),
                ("\"b\"", Key),
                (":", Punctuation),
                ("true", Boolean),
                (",", Punctuation),
                ("\"f\"", Key),
                (":", Punctuation),
                ("false", Boolean),
                (",", Punctuation),
                ("\"z\"", Key),
                (":", Punctuation),
                ("null", Null),
                (",", Punctuation),
                ("\"a\"", Key),
                (":", Punctuation),
                ("[", Punctuation),
                ("1", Number),
                ("]", Punctuation),
                ("}", Punctuation),
            ]
        );
    }

    #[test]
    fn escapes_keys_and_spacing() {
        assert_eq!(
            kinds(r#"  "a\"b"   :"c\\""#),
            [
                ("\"a\\\"b\"", Key),
                (":", Punctuation),
                ("\"c\\\\\"", String)
            ]
        );
        assert_eq!(
            kinds("\"x\""),
            [("\"x\"", String)],
            "key colon on another line"
        );
    }

    #[test]
    fn invalid_text_is_marked() {
        assert_eq!(kinds("\"open"), [("\"open", Invalid)]);
        assert_eq!(kinds("\"ends with \\"), [("\"ends with \\", Invalid)]);
        assert_eq!(kinds("True"), [("True", Invalid)]);
        assert_eq!(
            kinds("'x'"),
            [("'", Invalid), ("x", Invalid), ("'", Invalid)]
        );
        assert_eq!(kinds("é"), [("é", Invalid)]);
        assert_eq!(kinds("\u{a0}1"), [("\u{a0}", Invalid), ("1", Number)]);
        assert!(kinds("   ").is_empty());
    }

    #[test]
    fn ranges_are_char_boundaries_for_any_text() {
        for line in [
            "\"日本\": \"語\"",
            "😀",
            "\"\\u00e9\"",
            "x\u{301}",
            "\"é",
            "-",
            "\\",
        ] {
            for t in tokenize_line(line) {
                assert!(line.is_char_boundary(t.range.start) && line.is_char_boundary(t.range.end));
                assert!(t.range.start < t.range.end);
            }
        }
    }
}
