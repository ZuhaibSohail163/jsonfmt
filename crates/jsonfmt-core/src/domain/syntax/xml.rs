//! XML token classification for highlighting the XML conversion (docs/SPEC.md §4.2).
//!
//! Line-local, like the JSON tokenizer: the converter writes every tag, comment and
//! declaration on one line, so no state is carried between lines. A construct that does
//! span lines in other XML (a long comment, CDATA, a tag split over lines) is classified
//! up to the end of its first line, and its continuation lines are shown as text.

use super::{Token, TokenKind, quoted};

/// Classifies the tokens of one line of XML; text content and whitespace are left plain.
///
/// ```
/// use jsonfmt_core::domain::{tokenize_xml_line, TokenKind};
/// let line = r#"<item id="7">a &amp; b</item>"#;
/// let kinds: Vec<(&str, TokenKind)> =
///     tokenize_xml_line(line).into_iter().map(|t| (&line[t.range], t.kind)).collect();
/// assert_eq!(kinds[1], ("item", TokenKind::Tag));
/// assert_eq!(kinds[2], ("id", TokenKind::Key));
/// assert_eq!(kinds[4], ("\"7\"", TokenKind::String));
/// assert_eq!(kinds[6], ("&amp;", TokenKind::Keyword));
/// ```
pub fn tokenize_xml_line(line: &str) -> Vec<Token> {
    let bytes = line.as_bytes();
    let mut tokens = Vec::new();
    let mut push = |range: std::ops::Range<usize>, kind| tokens.push(Token { range, kind });
    let mut i = 0;
    while i < bytes.len() {
        let rest = &bytes[i..];
        if rest.starts_with(b"<!--") {
            let end = find(bytes, i + 4, b"-->").map_or(bytes.len(), |e| e + 3);
            push(i..end, TokenKind::Comment);
            i = end;
        } else if rest.starts_with(b"<![CDATA[") {
            let end = find(bytes, i + 9, b"]]>").map_or(bytes.len(), |e| e + 3);
            push(i..end, TokenKind::String);
            i = end;
        } else if bytes[i] == b'<' {
            // `<`, `</`, `<?` or `<!` followed by a name, attributes and `>`, `/>` or `?>`.
            let open = if matches!(rest.get(1), Some(b'/' | b'?' | b'!')) {
                2
            } else {
                1
            };
            push(i..i + open, TokenKind::Punctuation);
            i += open;
            let name = name_end(bytes, i);
            if name > i {
                push(i..name, TokenKind::Tag);
                i = name;
            }
            i = attributes(bytes, i, &mut push);
        } else if bytes[i] == b'&' {
            // An entity or character reference such as `&amp;` or `&#xD;`.
            let end = bytes[i + 1..]
                .iter()
                .take(32)
                .position(|&b| b == b';')
                .map(|p| i + 1 + p + 1);
            match end {
                Some(end) if end > i + 2 => {
                    push(i..end, TokenKind::Keyword);
                    i = end;
                }
                _ => i += 1,
            }
        } else {
            i += 1;
        }
    }
    tokens
}

/// Attributes inside a tag, up to and including `>`, `/>` or `?>`; returns where it stopped.
fn attributes(
    bytes: &[u8],
    mut i: usize,
    push: &mut impl FnMut(std::ops::Range<usize>, TokenKind),
) -> usize {
    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\t' | b'\r' | b'\n' => i += 1,
            b'>' => {
                push(i..i + 1, TokenKind::Punctuation);
                return i + 1;
            }
            b'/' | b'?' if bytes.get(i + 1) == Some(&b'>') => {
                push(i..i + 2, TokenKind::Punctuation);
                return i + 2;
            }
            b'=' | b'/' | b'?' => {
                push(i..i + 1, TokenKind::Punctuation);
                i += 1;
            }
            q @ (b'"' | b'\'') => {
                let (end, _) = quoted(bytes, i, q, false, false);
                push(i..end, TokenKind::String);
                i = end;
            }
            // A new tag starts: this one was not closed on the line.
            b'<' => return i,
            _ => {
                // An attribute name ends at an ASCII delimiter or the line end, so on a char
                // boundary; a stray delimiter (`&`) is skipped as a whole character.
                let end = name_end(bytes, i);
                if end > i {
                    push(i..end, TokenKind::Key);
                    i = end;
                } else {
                    i = next_boundary(bytes, i);
                }
            }
        }
    }
    i
}

/// End of an XML name starting at `i` (any bytes up to a delimiter).
fn name_end(bytes: &[u8], mut i: usize) -> usize {
    while i < bytes.len()
        && !matches!(
            bytes[i],
            b' ' | b'\t' | b'\r' | b'\n' | b'<' | b'>' | b'/' | b'=' | b'?' | b'"' | b'\'' | b'&'
        )
    {
        i += 1;
    }
    i
}

/// The next char boundary after `i`.
fn next_boundary(bytes: &[u8], mut i: usize) -> usize {
    i += 1;
    while i < bytes.len() && (bytes[i] & 0xC0) == 0x80 {
        i += 1;
    }
    i
}

fn find(bytes: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| from + p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use TokenKind::*;

    fn kinds(line: &str) -> Vec<(&str, TokenKind)> {
        tokenize_xml_line(line)
            .into_iter()
            .map(|t| (&line[t.range], t.kind))
            .collect()
    }

    #[test]
    fn converter_output_lines() {
        assert_eq!(
            kinds(r#"<?xml version="1.0" encoding="UTF-8"?>"#),
            [
                ("<?", Punctuation),
                ("xml", Tag),
                ("version", Key),
                ("=", Punctuation),
                ("\"1.0\"", String),
                ("encoding", Key),
                ("=", Punctuation),
                ("\"UTF-8\"", String),
                ("?>", Punctuation),
            ]
        );
        assert_eq!(
            kinds("  <crlf>a&#xD;</crlf>"),
            [
                ("<", Punctuation),
                ("crlf", Tag),
                (">", Punctuation),
                ("&#xD;", Keyword),
                ("</", Punctuation),
                ("crlf", Tag),
                (">", Punctuation),
            ]
        );
        assert_eq!(
            kinds("<empty/>"),
            [("<", Punctuation), ("empty", Tag), ("/>", Punctuation)]
        );
        // Text content, including a continuation line of a multi-line value, stays plain.
        assert!(kinds("line2 \"quoted\" text").is_empty());
    }

    #[test]
    fn comments_cdata_and_unclosed_constructs() {
        assert_eq!(
            kinds("<!-- note --><a>"),
            [
                ("<!-- note -->", Comment),
                ("<", Punctuation),
                ("a", Tag),
                (">", Punctuation)
            ]
        );
        assert_eq!(kinds("<!-- open"), [("<!-- open", Comment)]);
        assert_eq!(kinds("<![CDATA[x<y"), [("<![CDATA[x<y", String)]);
        assert_eq!(
            kinds(r#"<a b="unterminated"#),
            [
                ("<", Punctuation),
                ("a", Tag),
                ("b", Key),
                ("=", Punctuation),
                ("\"unterminated", String)
            ]
        );
        assert_eq!(kinds("a & b"), []);
        assert_eq!(kinds("<"), [("<", Punctuation)]);
    }

    #[test]
    fn ranges_are_char_boundaries_for_any_text() {
        for line in [
            "<日本 語=\"値\">本</日本>",
            "<a é>",
            "<a 😀=\"x\"/>",
            "&😀;",
            "<!--é",
            "<a\u{301}>",
            "</",
            "<a =>",
        ] {
            for t in tokenize_xml_line(line) {
                assert!(line.is_char_boundary(t.range.start), "{line}");
                assert!(line.is_char_boundary(t.range.end), "{line}");
                assert!(t.range.start < t.range.end, "{line}");
            }
        }
    }
}
