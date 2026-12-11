//! TypeScript token classification for highlighting generated declarations (docs/SPEC.md
//! §4.5).
//!
//! Line-local: the generator writes `//` comments and one member per line. In other
//! TypeScript, the continuation lines of a `/* */` comment or a template literal are
//! classified as if they started a new line.

use super::{Token, TokenKind, quoted};

/// Reserved words shown as keywords.
const KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "async",
    "await",
    "class",
    "const",
    "declare",
    "default",
    "enum",
    "export",
    "extends",
    "from",
    "function",
    "implements",
    "import",
    "in",
    "infer",
    "interface",
    "is",
    "keyof",
    "let",
    "namespace",
    "new",
    "private",
    "protected",
    "public",
    "readonly",
    "return",
    "static",
    "type",
    "typeof",
    "unique",
    "var",
];

/// Built-in types.
const TYPES: &[&str] = &[
    "any",
    "bigint",
    "boolean",
    "never",
    "number",
    "object",
    "string",
    "symbol",
    "undefined",
    "unknown",
    "void",
];

/// Classifies the tokens of one line of TypeScript; whitespace is skipped.
///
/// A name or string followed by `:` or `?:` is a member name ([`TokenKind::Key`]); built-in
/// types and capitalized names are types.
///
/// ```
/// use jsonfmt_core::domain::{tokenize_typescript_line, TokenKind};
/// let line = "  email?: string | null; // optional";
/// let kinds: Vec<(&str, TokenKind)> =
///     tokenize_typescript_line(line).into_iter().map(|t| (&line[t.range], t.kind)).collect();
/// assert_eq!(kinds[0], ("email", TokenKind::Key));
/// assert_eq!(kinds[3], ("string", TokenKind::Type));
/// assert_eq!(kinds[5], ("null", TokenKind::Null));
/// assert_eq!(kinds[7], ("// optional", TokenKind::Comment));
/// ```
pub fn tokenize_typescript_line(line: &str) -> Vec<Token> {
    let bytes = line.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let b = bytes[i];
        let kind = match b {
            b' ' | b'\t' | b'\r' | b'\n' => {
                i += 1;
                continue;
            }
            b'/' if bytes.get(i + 1) == Some(&b'/') => {
                i = bytes.len();
                TokenKind::Comment
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                i = bytes[i + 2..]
                    .windows(2)
                    .position(|w| w == b"*/")
                    .map_or(bytes.len(), |p| i + 2 + p + 2);
                TokenKind::Comment
            }
            b'"' | b'\'' | b'`' => {
                i = quoted(bytes, i, b, true, false).0;
                if member_follows(bytes, i) {
                    TokenKind::Key
                } else {
                    TokenKind::String
                }
            }
            b'0'..=b'9' => {
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                    || (i < bytes.len()
                        && bytes[i] == b'.'
                        && bytes.get(i + 1).is_some_and(u8::is_ascii_digit))
                {
                    i += 1;
                }
                TokenKind::Number
            }
            b if b.is_ascii_alphabetic() || b == b'_' || b == b'$' || b >= 0x80 => {
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric()
                        || matches!(bytes[i], b'_' | b'$')
                        || bytes[i] >= 0x80)
                {
                    i += 1;
                }
                let word = &line[start..i];
                if member_follows(bytes, i) {
                    TokenKind::Key
                } else if word == "true" || word == "false" {
                    TokenKind::Boolean
                } else if word == "null" {
                    TokenKind::Null
                } else if KEYWORDS.contains(&word) {
                    TokenKind::Keyword
                } else if TYPES.contains(&word)
                    || word.starts_with(|c: char| c.is_ascii_uppercase())
                {
                    TokenKind::Type
                } else {
                    continue;
                }
            }
            _ if b.is_ascii_punctuation() => {
                i += 1;
                TokenKind::Punctuation
            }
            _ => {
                i += 1;
                continue;
            }
        };
        tokens.push(Token {
            range: start..i,
            kind,
        });
    }
    tokens
}

/// Whether a member separator (`:` or `?:`) follows `from`, after blanks.
fn member_follows(bytes: &[u8], mut from: usize) -> bool {
    while from < bytes.len() && matches!(bytes[from], b' ' | b'\t') {
        from += 1;
    }
    match bytes.get(from) {
        Some(b':') => true,
        Some(b'?') => bytes.get(from + 1) == Some(&b':'),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TokenKind::*;

    fn kinds(line: &str) -> Vec<(&str, TokenKind)> {
        tokenize_typescript_line(line)
            .into_iter()
            .map(|t| (&line[t.range], t.kind))
            .collect()
    }

    #[test]
    fn generator_output_lines() {
        assert_eq!(
            kinds("export interface Root {"),
            [
                ("export", Keyword),
                ("interface", Keyword),
                ("Root", Type),
                ("{", Punctuation)
            ]
        );
        assert_eq!(
            kinds("  children: ChildrenItem2[];"),
            [
                ("children", Key),
                (":", Punctuation),
                ("ChildrenItem2", Type),
                ("[", Punctuation),
                ("]", Punctuation),
                (";", Punctuation)
            ]
        );
        assert_eq!(
            kinds(r#"  "bom-like"?: string;"#),
            [
                (r#""bom-like""#, Key),
                ("?", Punctuation),
                (":", Punctuation),
                ("string", Type),
                (";", Punctuation)
            ]
        );
        assert_eq!(
            kinds("// Generated by jsonfmt from one JSON sample."),
            [("// Generated by jsonfmt from one JSON sample.", Comment)]
        );
        assert_eq!(
            kinds("export type Root = (string | number)[];")[..4],
            [
                ("export", Keyword),
                ("type", Keyword),
                ("Root", Type),
                ("=", Punctuation)
            ]
        );
        assert_eq!(kinds("  a: unknown[];")[2], ("unknown", Type));
    }

    #[test]
    fn literals_comments_and_unterminated_text() {
        assert_eq!(
            kinds("x = 1.5e3 /* c */ true"),
            [
                ("=", Punctuation),
                ("1.5e3", Number),
                ("/* c */", Comment),
                ("true", Boolean)
            ]
        );
        assert_eq!(kinds("/* open"), [("/* open", Comment)]);
        assert_eq!(kinds("'open"), [("'open", String)]);
        assert_eq!(kinds("`t ${x}`"), [("`t ${x}`", String)]);
        assert!(kinds("plainIdentifier").is_empty());
        assert!(kinds("   ").is_empty());
    }

    #[test]
    fn ranges_are_char_boundaries_for_any_text() {
        for line in [
            "  名前: string;",
            "  \"日本\"?: 語;",
            "😀",
            "é: Ü",
            "\"é",
            "x\u{301}: y",
            "/*é",
            "1é",
            "\u{a0}",
        ] {
            for t in tokenize_typescript_line(line) {
                assert!(line.is_char_boundary(t.range.start), "{line}");
                assert!(line.is_char_boundary(t.range.end), "{line}");
                assert!(t.range.start < t.range.end, "{line}");
            }
        }
    }
}
