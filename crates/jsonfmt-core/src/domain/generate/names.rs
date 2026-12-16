//! Identifier and string-literal helpers shared by the C#, Python and Rust
//! generators (Tasks 1134–1136). Generated identifiers are ASCII; string
//! literals escape everything outside printable ASCII, so the output is
//! plain ASCII text whatever the keys contain.

use std::collections::HashSet;

/// `first_name`, `first-name` and `firstName` all become `FirstName`;
/// characters other than ASCII letters and digits separate words.
pub(crate) fn pascal_case(s: &str) -> String {
    let mut out = String::new();
    for word in words(s) {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.push(first.to_ascii_uppercase());
            out.extend(chars.map(|c| c.to_ascii_lowercase()));
        }
    }
    out
}

/// `firstName`, `First-Name` and `HTTPServer` become `first_name`,
/// `first_name` and `http_server`.
pub(crate) fn snake_case(s: &str) -> String {
    words(s)
        .iter()
        .map(|w| w.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("_")
}

/// Splits on non-alphanumeric ASCII characters and on case changes
/// (`aB`, `ABc` → `A`, `Bc`, digit to letter).
fn words(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut word = String::new();
    for (i, &c) in chars.iter().enumerate() {
        if !c.is_ascii_alphanumeric() {
            if !word.is_empty() {
                out.push(std::mem::take(&mut word));
            }
            continue;
        }
        if let Some(&prev) = word.chars().last().as_ref() {
            let next_lower = chars.get(i + 1).is_some_and(char::is_ascii_lowercase);
            let boundary = (c.is_ascii_uppercase()
                && (prev.is_ascii_lowercase()
                    || prev.is_ascii_digit()
                    || (prev.is_ascii_uppercase() && next_lower)))
                || (c.is_ascii_alphabetic() && prev.is_ascii_digit());
            if boundary {
                out.push(std::mem::take(&mut word));
            }
        }
        word.push(c);
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// Hands out unique names: the base itself, then `base2`, `base3`, ...
/// (with `separator` between base and number).
#[derive(Debug, Default)]
pub(crate) struct Names {
    used: HashSet<String>,
}

impl Names {
    pub(crate) fn reserve(&mut self, name: &str) {
        self.used.insert(name.to_string());
    }

    pub(crate) fn claim(&mut self, base: &str, separator: &str) -> String {
        let mut name = base.to_string();
        let mut n = 2;
        while !self.used.insert(name.clone()) {
            name = format!("{base}{separator}{n}");
            n += 1;
        }
        name
    }
}

/// A type name from `hint`: PascalCase, prefixed when empty or starting with
/// a digit, suffixed with `Type` when it is in `reserved`.
pub(crate) fn type_base(hint: &str, reserved: &[&str]) -> String {
    let mut base = pascal_case(hint);
    if base.is_empty() {
        base = "Type".into();
    }
    if base.starts_with(|c: char| c.is_ascii_digit()) {
        base.insert(0, 'T');
    }
    if reserved.contains(&base.as_str()) {
        base.push_str("Type");
    }
    base
}

/// How a generator spells a Unicode escape in a string literal.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Escapes {
    /// `\uXXXX`, with surrogate pairs above U+FFFF (C#).
    Utf16,
    /// `\uXXXX` or `\UXXXXXXXX` (Python).
    Python,
    /// `\u{X}` (Rust).
    Rust,
}

/// A double-quoted string literal containing `s`; everything outside
/// printable ASCII is escaped.
pub(crate) fn string_literal(s: &str, escapes: Escapes) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ' '..='~' => out.push(c),
            c => match escapes {
                Escapes::Utf16 => {
                    let mut units = [0u16; 2];
                    for unit in c.encode_utf16(&mut units) {
                        out.push_str(&format!("\\u{unit:04X}"));
                    }
                }
                Escapes::Python if (c as u32) > 0xFFFF => {
                    out.push_str(&format!("\\U{:08X}", c as u32));
                }
                Escapes::Python => out.push_str(&format!("\\u{:04X}", c as u32)),
                Escapes::Rust => out.push_str(&format!("\\u{{{:X}}}", c as u32)),
            },
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_conversions() {
        for (input, pascal, snake) in [
            ("first_name", "FirstName", "first_name"),
            ("first-name", "FirstName", "first_name"),
            ("firstName", "FirstName", "first_name"),
            ("HTTPServer", "HttpServer", "http_server"),
            ("userID", "UserId", "user_id"),
            ("a1b", "A1B", "a1_b"),
            ("x2Y", "X2Y", "x2_y"),
            ("  ", "", ""),
            ("é", "", ""),
            ("ID", "Id", "id"),
        ] {
            assert_eq!(pascal_case(input), pascal, "{input}");
            assert_eq!(snake_case(input), snake, "{input}");
        }
    }

    #[test]
    fn unique_names() {
        let mut names = Names::default();
        names.reserve("Root");
        assert_eq!(names.claim("Root", ""), "Root2");
        assert_eq!(names.claim("item", "_"), "item");
        assert_eq!(names.claim("item", "_"), "item_2");
        assert_eq!(type_base("", &[]), "Type");
        assert_eq!(type_base("3d", &[]), "T3D");
        assert_eq!(type_base("list", &["List"]), "ListType");
    }

    #[test]
    fn literals_are_ascii() {
        let s = "a\"\\\n\t\u{7}\u{E9}\u{1F600}\u{2028}";
        // `%` stands for a backslash in the expected escapes.
        let expected = |text: &str| text.replace('%', "\\");
        assert_eq!(
            string_literal(s, Escapes::Utf16),
            expected(r#""a\"\\\n\t%u0007%u00E9%uD83D%uDE00%u2028""#)
        );
        assert_eq!(
            string_literal(s, Escapes::Python),
            expected(r#""a\"\\\n\t%u0007%u00E9%U0001F600%u2028""#)
        );
        assert_eq!(
            string_literal(s, Escapes::Rust),
            r#""a\"\\\n\t\u{7}\u{E9}\u{1F600}\u{2028}""#
        );
    }
}
