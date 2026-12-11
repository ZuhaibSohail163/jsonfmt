//! YAML token classification for highlighting the YAML conversion (docs/SPEC.md §4.4).
//!
//! Line-local: the converter writes block style with every key and string double-quoted, so
//! each line stands alone. In other YAML, the continuation lines of a block scalar (`|`, `>`)
//! or of a multi-line quoted string are classified as if they started a new line.

use super::{Token, TokenKind, quoted};

/// Classifies the tokens of one line of YAML; whitespace is skipped.
///
/// A scalar followed by `:` is a key. Plain (unquoted) scalars are classified like JSON
/// literals by the YAML 1.2 core schema: `null`/`~`, `true`/`false`, numbers; anything else
/// is a string.
///
/// ```
/// use jsonfmt_core::domain::{tokenize_yaml_line, TokenKind};
/// let line = r#"  - "id": 42 # note"#;
/// let kinds: Vec<TokenKind> = tokenize_yaml_line(line).iter().map(|t| t.kind).collect();
/// assert_eq!(
///     kinds,
///     [TokenKind::Punctuation, TokenKind::Key, TokenKind::Punctuation, TokenKind::Number, TokenKind::Comment]
/// );
/// ```
pub fn tokenize_yaml_line(line: &str) -> Vec<Token> {
    let bytes = line.as_bytes();
    let mut tokens = Vec::new();
    let mut push = |range: std::ops::Range<usize>, kind| tokens.push(Token { range, kind });
    let mut i = 0;
    // Brackets opened on this line: inside them `,` and brackets end plain scalars.
    let mut flow = 0usize;
    if (line.starts_with("---") || line.starts_with("..."))
        && bytes.get(3).is_none_or(|b| is_blank(*b))
    {
        push(0..3, TokenKind::Punctuation);
        i = 3;
    }
    while i < bytes.len() {
        let b = bytes[i];
        if is_blank(b) {
            i += 1;
            continue;
        }
        let next = bytes.get(i + 1).copied();
        let ends_indicator = next.is_none_or(is_blank);
        match b {
            b'#' => {
                push(i..bytes.len(), TokenKind::Comment);
                break;
            }
            b'-' | b'?' | b':' if ends_indicator || (b == b':' && flow > 0) => {
                push(i..i + 1, TokenKind::Punctuation);
                i += 1;
            }
            b'{' | b'[' => {
                flow += 1;
                push(i..i + 1, TokenKind::Punctuation);
                i += 1;
            }
            b'}' | b']' | b',' => {
                if b != b',' {
                    flow = flow.saturating_sub(1);
                }
                push(i..i + 1, TokenKind::Punctuation);
                i += 1;
            }
            b'|' | b'>' => {
                // Block scalar header: indicator with chomping/indentation modifiers.
                let mut end = i + 1;
                while end < bytes.len() && matches!(bytes[end], b'+' | b'-' | b'0'..=b'9') {
                    end += 1;
                }
                push(i..end, TokenKind::Punctuation);
                i = end;
            }
            b'&' | b'*' | b'!' => {
                // Anchor, alias or tag: up to whitespace (or a flow delimiter).
                let mut end = i + 1;
                while end < bytes.len()
                    && !is_blank(bytes[end])
                    && !(flow > 0 && matches!(bytes[end], b',' | b'[' | b']' | b'{' | b'}'))
                {
                    end += 1;
                }
                push(i..end, TokenKind::Keyword);
                i = end;
            }
            b'"' | b'\'' => {
                let (end, _) = quoted(bytes, i, b, b == b'"', b == b'\'');
                let kind = if colon_follows(bytes, end, flow) {
                    TokenKind::Key
                } else {
                    TokenKind::String
                };
                push(i..end, kind);
                i = end;
            }
            _ => {
                let (end, stop) = plain_end(bytes, i, flow);
                let kind = if stop < bytes.len() && bytes[stop] == b':' {
                    TokenKind::Key
                } else {
                    plain_kind(&line[i..end])
                };
                push(i..end, kind);
                i = stop;
            }
        }
    }
    tokens
}

fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

/// Whether a key indicator `:` follows `from` (after blanks).
fn colon_follows(bytes: &[u8], mut from: usize, flow: usize) -> bool {
    while from < bytes.len() && is_blank(bytes[from]) {
        from += 1;
    }
    bytes.get(from) == Some(&b':')
        && bytes
            .get(from + 1)
            .is_none_or(|&b| is_blank(b) || (flow > 0 && matches!(b, b',' | b']' | b'}')))
}

/// End of a plain scalar starting at `start` (trailing blanks trimmed) and where scanning
/// stopped: at `: `, ` #`, a flow delimiter inside brackets, or the line end. Both are char
/// boundaries because every stop is an ASCII byte or the line end.
fn plain_end(bytes: &[u8], start: usize, flow: usize) -> (usize, usize) {
    let mut j = start;
    while j < bytes.len() {
        let c = bytes[j];
        if c == b':' && colon_follows(bytes, j, flow) {
            break;
        }
        if c == b'#' && j > start && is_blank(bytes[j - 1]) {
            break;
        }
        if flow > 0 && matches!(c, b',' | b'[' | b']' | b'{' | b'}') {
            break;
        }
        j += 1;
    }
    if j == start {
        // Never reached (the caller handles every byte that stops a scalar at once), but
        // always make progress by a whole character.
        j += 1;
        while j < bytes.len() && (bytes[j] & 0xC0) == 0x80 {
            j += 1;
        }
        return (j, j);
    }
    let mut end = j;
    while end > start && is_blank(bytes[end - 1]) {
        end -= 1;
    }
    (end, j)
}

/// The class of a plain scalar under the YAML 1.2 core schema.
fn plain_kind(s: &str) -> TokenKind {
    match s {
        "null" | "Null" | "NULL" | "~" => TokenKind::Null,
        "true" | "True" | "TRUE" | "false" | "False" | "FALSE" => TokenKind::Boolean,
        _ if is_number(s) => TokenKind::Number,
        _ => TokenKind::String,
    }
}

fn is_number(s: &str) -> bool {
    let t = s.strip_prefix(['-', '+']).unwrap_or(s);
    if matches!(t, ".inf" | ".Inf" | ".INF") || matches!(s, ".nan" | ".NaN" | ".NAN") {
        return true;
    }
    if let Some(hex) = s.strip_prefix("0x") {
        return !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit());
    }
    if let Some(oct) = s.strip_prefix("0o") {
        return !oct.is_empty() && oct.bytes().all(|b| matches!(b, b'0'..=b'7'));
    }
    // [0-9]+ ( . [0-9]* )? ( [eE] [-+]? [0-9]+ )?  or  . [0-9]+ ...
    let b = t.as_bytes();
    let mut i = 0;
    let int = count_digits(b, &mut i);
    let mut frac = 0;
    if b.get(i) == Some(&b'.') {
        i += 1;
        frac = count_digits(b, &mut i);
    }
    if int == 0 && frac == 0 {
        return false;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'-' | b'+')) {
            i += 1;
        }
        if count_digits(b, &mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

fn count_digits(b: &[u8], i: &mut usize) -> usize {
    let start = *i;
    while *i < b.len() && b[*i].is_ascii_digit() {
        *i += 1;
    }
    *i - start
}

#[cfg(test)]
mod tests {
    use super::*;
    use TokenKind::*;

    fn kinds(line: &str) -> Vec<(&str, TokenKind)> {
        tokenize_yaml_line(line)
            .into_iter()
            .map(|t| (&line[t.range], t.kind))
            .collect()
    }

    #[test]
    fn converter_output_lines() {
        assert_eq!(
            kinds(r#""quote": "Ultrabook 14\"""#),
            [
                (r#""quote""#, Key),
                (":", Punctuation),
                (r#""Ultrabook 14\"""#, String)
            ]
        );
        assert_eq!(
            kinds(r#"  - "level": 1"#),
            [
                ("-", Punctuation),
                (r#""level""#, Key),
                (":", Punctuation),
                ("1", Number)
            ]
        );
        assert_eq!(
            kinds("      - - 2"),
            [("-", Punctuation), ("-", Punctuation), ("2", Number)]
        );
        assert_eq!(
            kinds(r#""owner": null"#),
            [(r#""owner""#, Key), (":", Punctuation), ("null", Null)]
        );
        assert_eq!(
            kinds(r#""a": []"#),
            [
                (r#""a""#, Key),
                (":", Punctuation),
                ("[", Punctuation),
                ("]", Punctuation)
            ]
        );
        assert_eq!(
            kinds(r#""max": -9223372036854775808"#)[2],
            ("-9223372036854775808", Number)
        );
        assert_eq!(kinds(r#""r": 3.14e-10"#)[2], ("3.14e-10", Number));
        assert_eq!(kinds(r#""ok": true"#)[2], ("true", Boolean));
        assert_eq!(kinds(r#""k":"#), [(r#""k""#, Key), (":", Punctuation)]);
    }

    #[test]
    fn general_yaml() {
        assert_eq!(
            kinds("name: plain text # note"),
            [
                ("name", Key),
                (":", Punctuation),
                ("plain text", String),
                ("# note", Comment)
            ]
        );
        assert_eq!(
            kinds("url: http://x.y/a#b"),
            [("url", Key), (":", Punctuation), ("http://x.y/a#b", String)]
        );
        assert_eq!(
            kinds("--- !tag &a"),
            [("---", Punctuation), ("!tag", Keyword), ("&a", Keyword)]
        );
        assert_eq!(
            kinds("s: |-"),
            [("s", Key), (":", Punctuation), ("|-", Punctuation)]
        );
        assert_eq!(
            kinds("f: {a: 1, b: [x, 0x1F]}"),
            [
                ("f", Key),
                (":", Punctuation),
                ("{", Punctuation),
                ("a", Key),
                (":", Punctuation),
                ("1", Number),
                (",", Punctuation),
                ("b", Key),
                (":", Punctuation),
                ("[", Punctuation),
                ("x", String),
                (",", Punctuation),
                ("0x1F", Number),
                ("]", Punctuation),
                ("}", Punctuation),
            ]
        );
        assert_eq!(kinds("'it''s'"), [("'it''s'", String)]);
        assert_eq!(kinds("x: ~")[2], ("~", Null));
        assert_eq!(kinds("x: .inf")[2], (".inf", Number));
        assert_eq!(kinds("x: 1.2.3")[2], ("1.2.3", String));
        assert_eq!(kinds("x: -")[2], ("-", Punctuation));
    }

    #[test]
    fn unterminated_and_odd_input_is_safe() {
        assert_eq!(kinds(r#""open"#), [(r#""open"#, String)]);
        assert_eq!(kinds(r#""ends \"#), [(r#""ends \"#, String)]);
        assert_eq!(
            kinds("]]],,"),
            [
                ("]", Punctuation),
                ("]", Punctuation),
                ("]", Punctuation),
                (",", Punctuation),
                (",", Punctuation)
            ]
        );
        assert!(kinds("   ").is_empty());
    }

    #[test]
    fn ranges_are_char_boundaries_for_any_text() {
        for line in [
            "\"日本\": \"語\"",
            "キー: 値 # コメント",
            "😀",
            "- é: ü",
            "&😀 *é !ü",
            "\"é",
            "x\u{301}: y",
            "{é, [ü]}",
            ": #",
        ] {
            for t in tokenize_yaml_line(line) {
                assert!(line.is_char_boundary(t.range.start), "{line}");
                assert!(line.is_char_boundary(t.range.end), "{line}");
                assert!(t.range.start < t.range.end, "{line}");
            }
        }
    }
}
