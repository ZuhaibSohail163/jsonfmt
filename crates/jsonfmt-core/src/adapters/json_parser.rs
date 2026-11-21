//! `SerdeJsonParser`: the `JsonParser` adapter backed by serde_json (Task 1022).
//!
//! Parsing happens in three steps, all bounded by [`Limits`]:
//!
//! 1. A linear pre-scan rejects nesting deeper than `max_depth` before any
//!    recursive code runs.
//! 2. serde_json parses the text (exact number text, input key order).
//! 3. A second, allocation-light pass rejects duplicate object keys, which
//!    serde_json would otherwise silently collapse to the last value.
//!
//! All serde_json errors are mapped to [`DomainError::Parse`] with 1-based
//! line and *character* column numbers.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashSet;
use std::fmt;

use serde::de::{self, DeserializeSeed, MapAccess, SeqAccess, Visitor};

use crate::domain::{DomainError, JsonDocument, JsonValue, Limits};
use crate::ports::JsonParser;

#[derive(Debug, Clone, Copy, Default)]
pub struct SerdeJsonParser;

impl JsonParser for SerdeJsonParser {
    fn parse(&self, input: &str, limits: &Limits) -> Result<JsonDocument, DomainError> {
        // RFC 8259 §8.1: parsers MAY ignore a leading byte order mark.
        let input = input.strip_prefix('\u{FEFF}').unwrap_or(input);
        limits.check_size(input.len() as u64)?;
        if is_blank(input) {
            return Err(DomainError::EmptyInput);
        }
        check_depth(input, limits.max_depth)?;
        let value: JsonValue =
            serde_json::from_str(input).map_err(|e| map_serde_error(input, &e))?;
        check_duplicate_keys(input)?;
        Ok(JsonDocument::new(value))
    }
}

/// True when `input` contains only the four JSON whitespace characters.
/// Other Unicode whitespace (e.g. U+00A0) is a syntax error, not "empty".
pub fn is_blank(input: &str) -> bool {
    input
        .bytes()
        .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
}

fn check_depth(input: &str, max_depth: usize) -> Result<(), DomainError> {
    let bytes = input.as_bytes();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_string = false;
            }
            continue;
        }
        match b {
            b'"' => in_string = true,
            b'[' | b'{' => {
                depth += 1;
                if depth > max_depth {
                    let (line, column) = position_of_byte(input, i);
                    return Err(DomainError::NestingTooDeep {
                        max: max_depth,
                        line,
                        column,
                    });
                }
            }
            b']' | b'}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    Ok(())
}

/// Describes the innermost construct left open when input ends early, e.g.
/// "the object opened at line 1, column 1 is not closed".
///
/// Only called for end-of-input errors. There, serde_json accepted everything
/// before the end, so this string-aware bracket scan (the same rules as
/// `check_depth`) matches the parser's own nesting exactly.
fn unclosed_context(input: &str) -> Option<String> {
    let mut open: Vec<(u8, usize)> = Vec::new();
    let mut string_start: Option<usize> = None;
    let mut escaped = false;
    for (i, &b) in input.as_bytes().iter().enumerate() {
        if string_start.is_some() {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                string_start = None;
            }
            continue;
        }
        match b {
            b'"' => string_start = Some(i),
            b'[' | b'{' => open.push((b, i)),
            b']' | b'}' => {
                open.pop();
            }
            _ => {}
        }
    }
    if let Some(start) = string_start {
        let (line, column) = position_of_byte(input, start);
        return Some(format!(
            "the string starting at line {line}, column {column} is not terminated"
        ));
    }
    let &(bracket, start) = open.last()?;
    let (line, column) = position_of_byte(input, start);
    let what = if bracket == b'{' { "object" } else { "array" };
    let mut text = format!("the {what} opened at line {line}, column {column} is not closed");
    if open.len() > 1 {
        text.push_str(&format!(" ({} unclosed brackets in total)", open.len()));
    }
    Some(text)
}

/// 1-based (line, character column) of the character starting at `byte_index`.
fn position_of_byte(input: &str, byte_index: usize) -> (usize, usize) {
    let idx = byte_index.min(input.len());
    let before = &input.as_bytes()[..idx];
    let line = 1 + before.iter().filter(|&&b| b == b'\n').count();
    let line_start = before
        .iter()
        .rposition(|&b| b == b'\n')
        .map_or(0, |p| p + 1);
    let mut end = idx;
    while !input.is_char_boundary(end) {
        end -= 1;
    }
    let column = input[line_start..end].chars().count() + 1;
    (line, column)
}

/// Converts serde_json's (line, byte column) into (line, character column).
/// serde_json reports the 1-based byte offset of the last byte it consumed.
fn char_column(input: &str, line: usize, byte_column: usize) -> usize {
    let line_start = if line <= 1 {
        0
    } else {
        match input.match_indices('\n').nth(line - 2) {
            Some((pos, _)) => pos + 1,
            None => return byte_column.max(1),
        }
    };
    let mut end = (line_start + byte_column).min(input.len());
    while !input.is_char_boundary(end) {
        end += 1;
    }
    input[line_start..end].chars().count().max(1)
}

fn map_serde_error(input: &str, err: &serde_json::Error) -> DomainError {
    let full = err.to_string();
    let message = match full.rfind(" at line ") {
        Some(i) => &full[..i],
        None => full.as_str(),
    };
    let mut message = message.replace("EOF while parsing", "unexpected end of input while parsing");
    if err.classify() == serde_json::error::Category::Eof
        && let Some(context) = unclosed_context(input)
    {
        message.push_str("; ");
        message.push_str(&context);
    }
    let line = err.line().max(1);
    DomainError::Parse {
        line,
        column: char_column(input, line, err.column()),
        message,
    }
}

fn check_duplicate_keys(input: &str) -> Result<(), DomainError> {
    let found: RefCell<Option<String>> = RefCell::new(None);
    let mut de = serde_json::Deserializer::from_str(input);
    match (DuplicateKeyCheck { found: &found }).deserialize(&mut de) {
        Ok(()) => Ok(()),
        Err(err) => {
            let line = err.line().max(1);
            let column = char_column(input, line, err.column());
            match found.into_inner() {
                Some(key) => Err(DomainError::DuplicateKey { key, line, column }),
                // Unreachable for text serde_json already accepted, but never panic.
                None => Err(map_serde_error(input, &err)),
            }
        }
    }
}

/// Walks a document without building it, recording the first repeated key.
struct DuplicateKeyCheck<'a> {
    found: &'a RefCell<Option<String>>,
}

impl<'de> DeserializeSeed<'de> for DuplicateKeyCheck<'_> {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for DuplicateKeyCheck<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("any JSON value")
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        while seq
            .next_element_seed(DuplicateKeyCheck { found: self.found })?
            .is_some()
        {}
        Ok(())
    }

    // With `arbitrary_precision`, serde_json also delivers numbers through
    // `visit_map` as a one-entry map; that is harmless here.
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        // Keys borrow from the input unless they contain escapes. Small
        // objects (the common case) use a linear scan; large ones a hash set.
        const LINEAR_SCAN_MAX: usize = 16;
        let mut small: Vec<Key<'de>> = Vec::new();
        let mut large: Option<HashSet<Key<'de>>> = None;
        while let Some(key) = map.next_key::<Key<'de>>()? {
            let duplicate = match &mut large {
                Some(set) => !set.insert(key.clone()),
                None if small.contains(&key) => true,
                None => {
                    small.push(key.clone());
                    if small.len() > LINEAR_SCAN_MAX {
                        large = Some(small.drain(..).collect());
                    }
                    false
                }
            };
            if duplicate {
                *self.found.borrow_mut() = Some(key.0.into_owned());
                return Err(de::Error::custom("duplicate key"));
            }
            map.next_value_seed(DuplicateKeyCheck { found: self.found })?;
        }
        Ok(())
    }
}

/// An object key, borrowed from the input whenever possible.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key<'de>(Cow<'de, str>);

impl<'de> de::Deserialize<'de> for Key<'de> {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeyVisitor;
        impl<'de> Visitor<'de> for KeyVisitor {
            type Value = Key<'de>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object key")
            }
            fn visit_borrowed_str<E>(self, v: &'de str) -> Result<Key<'de>, E> {
                Ok(Key(Cow::Borrowed(v)))
            }
            fn visit_str<E>(self, v: &str) -> Result<Key<'de>, E> {
                Ok(Key(Cow::Owned(v.to_owned())))
            }
            fn visit_string<E>(self, v: String) -> Result<Key<'de>, E> {
                Ok(Key(Cow::Owned(v)))
            }
        }
        deserializer.deserialize_str(KeyVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Result<JsonDocument, DomainError> {
        SerdeJsonParser.parse(s, &Limits::default())
    }

    #[test]
    fn parses_all_top_level_kinds() {
        for s in [
            "{}", "[]", "\"s\"", "0", "-1.5e3", "true", "false", "null", " \n 7 \t",
        ] {
            assert!(parse(s).is_ok(), "{s}");
        }
    }

    #[test]
    fn empty_and_whitespace_only_are_empty_input() {
        for s in ["", " ", "\n\r\t ", "\u{FEFF}", "\u{FEFF}  "] {
            assert_eq!(parse(s), Err(DomainError::EmptyInput), "{s:?}");
        }
        // Non-JSON whitespace is a syntax error, not empty input.
        assert!(matches!(parse("\u{00A0}"), Err(DomainError::Parse { .. })));
    }

    #[test]
    fn syntax_errors_have_locations() {
        let err = parse("{\n  \"a\": 1,\n}").unwrap_err();
        match err {
            DomainError::Parse { line, column, .. } => {
                assert_eq!(line, 3);
                assert_eq!(column, 1);
            }
            other => panic!("unexpected {other:?}"),
        }
        let err = parse("[1, 2").unwrap_err();
        match err {
            DomainError::Parse { message, line, .. } => {
                assert_eq!(line, 1);
                assert!(message.contains("end of input"), "{message}");
            }
            other => panic!("unexpected {other:?}"),
        }
        assert!(matches!(parse("{} {}"), Err(DomainError::Parse { .. })));
        assert!(matches!(
            parse("[1,]"),
            Err(DomainError::Parse {
                line: 1,
                column: 4,
                ..
            })
        ));
    }

    fn parse_message(s: &str) -> (usize, usize, String) {
        match parse(s).unwrap_err() {
            DomainError::Parse {
                line,
                column,
                message,
            } => (line, column, message),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn incomplete_input_names_the_unclosed_construct() {
        // Location stays where serde_json reports the end of input.
        let (line, column, msg) = parse_message("{\n  \"a\": [1, 2,\n  3");
        assert_eq!((line, column), (3, 3));
        assert_eq!(
            msg,
            "unexpected end of input while parsing a list; the array opened at line 2, \
             column 8 is not closed (2 unclosed brackets in total)"
        );

        let (_, _, msg) = parse_message("{\"a\": 1");
        assert!(
            msg.ends_with("the object opened at line 1, column 1 is not closed"),
            "{msg}"
        );

        let (_, _, msg) = parse_message("[\"x\", \"Ultrabook 14\\\"");
        assert!(
            msg.ends_with("the string starting at line 1, column 7 is not terminated"),
            "{msg}"
        );

        // Brackets inside strings do not count as open.
        let (_, _, msg) = parse_message("{\"t\": \"[[{\", \"u\": 1");
        assert!(
            msg.ends_with("the object opened at line 1, column 1 is not closed"),
            "{msg}"
        );
    }

    #[test]
    fn non_eof_errors_get_no_unclosed_context() {
        let (_, _, msg) = parse_message("{\"a\": 1,}");
        assert_eq!(msg, "trailing comma");
        let (_, _, msg) = parse_message("[1] [2]");
        assert!(!msg.contains("not closed"), "{msg}");
    }

    #[test]
    fn columns_count_characters_not_bytes() {
        // 'é' is 2 bytes; the stray 'x' is the 7th character.
        let err = parse("[\"é\", x]").unwrap_err();
        assert!(
            matches!(
                err,
                DomainError::Parse {
                    line: 1,
                    column: 7,
                    ..
                }
            ),
            "{err:?}"
        );
    }

    #[test]
    fn duplicate_keys_are_rejected_with_location() {
        let err = parse("{\"a\": 1,\n \"a\": 2}").unwrap_err();
        match err {
            DomainError::DuplicateKey { key, line, .. } => {
                assert_eq!(key, "a");
                assert_eq!(line, 2);
            }
            other => panic!("unexpected {other:?}"),
        }
        // Escaped spelling of the same key is still a duplicate.
        assert!(matches!(
            parse(r#"{"a": 1, "a": 2}"#),
            Err(DomainError::DuplicateKey { .. })
        ));
        // Same key in different objects is fine.
        assert!(parse(r#"{"a": {"a": 1}, "b": [{"a": 1}, {"a": 2}]}"#).is_ok());
    }

    #[test]
    fn depth_prescan_handles_escaped_quotes_at_string_end() {
        // Regression: fixtures/regression/order_escaped_quote.json has
        // "Ultrabook 14\"". The pre-scan must treat `\"` as part of the
        // string, so brackets inside it never count and real nesting does.
        let limits = Limits::new(1024, 4).unwrap();
        let ok = r#"{"items":[{"title":"Ultrabook 14\"","tags":["laptop"]}]}"#;
        assert!(SerdeJsonParser.parse(ok, &limits).is_ok());
        let tighter = Limits::new(1024, 3).unwrap();
        assert!(matches!(
            SerdeJsonParser.parse(ok, &tighter),
            Err(DomainError::NestingTooDeep { .. })
        ));
        // Escaped quote followed by bracket characters inside the same string.
        let in_string = r#"{"t":"14\" [[[[{{","u":"\\","v":1}"#;
        assert!(
            SerdeJsonParser
                .parse(in_string, &Limits::new(1024, 1).unwrap())
                .is_ok()
        );
    }

    #[test]
    fn depth_limit_is_enforced_before_parsing() {
        let limits = Limits::new(1024, 3).unwrap();
        assert!(SerdeJsonParser.parse("[[[1]]]", &limits).is_ok());
        let err = SerdeJsonParser.parse("[[[[1]]]]", &limits).unwrap_err();
        assert_eq!(
            err,
            DomainError::NestingTooDeep {
                max: 3,
                line: 1,
                column: 4
            }
        );
        // Brackets inside strings do not count.
        assert!(SerdeJsonParser.parse(r#"["[[[[\"[["]"#, &limits).is_ok());
    }

    #[test]
    fn max_supported_depth_is_accepted() {
        let d = Limits::MAX_SUPPORTED_DEPTH;
        let limits = Limits::new(1 << 20, d).unwrap();
        let ok = format!("{}{}", "[".repeat(d), "]".repeat(d));
        assert!(SerdeJsonParser.parse(&ok, &limits).is_ok());
        let deep = format!("{}{}", "[".repeat(d + 1), "]".repeat(d + 1));
        assert!(matches!(
            SerdeJsonParser.parse(&deep, &limits),
            Err(DomainError::NestingTooDeep { .. })
        ));
    }

    #[test]
    fn size_limit_is_enforced() {
        let limits = Limits::new(4, 10).unwrap();
        assert!(SerdeJsonParser.parse("[1]", &limits).is_ok());
        assert_eq!(
            SerdeJsonParser.parse("[1, 2]", &limits),
            Err(DomainError::InputTooLarge {
                size: Some(6),
                max: 4
            })
        );
    }

    #[test]
    fn numbers_keep_their_exact_text() {
        let doc =
            parse("[18446744073709551615, 18446744073709551616, 1.0, 1E400, -0, 0.1]").unwrap();
        let text: Vec<String> = doc
            .value()
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n.to_string())
            .collect();
        assert_eq!(
            text,
            // Digits are exact; the exponent marker is normalized (docs/SPEC.md §2.1).
            [
                "18446744073709551615",
                "18446744073709551616",
                "1.0",
                "1e+400",
                "-0",
                "0.1"
            ]
        );
    }

    #[test]
    fn invalid_escapes_and_control_chars_are_errors() {
        assert!(matches!(
            parse(r#""\ud800""#),
            Err(DomainError::Parse { .. })
        ));
        assert!(matches!(
            parse("\"a\u{0001}b\""),
            Err(DomainError::Parse { .. })
        ));
        assert!(matches!(parse(r#""\x""#), Err(DomainError::Parse { .. })));
        assert!(parse(r#""😀""#).is_ok());
    }
}

#[cfg(test)]
mod duplicate_tests {
    use super::*;

    #[test]
    fn duplicates_in_large_objects_are_found() {
        let mut members: Vec<String> = (0..40).map(|i| format!("\"k{i}\":{i}")).collect();
        let ok = format!("{{{}}}", members.join(","));
        assert!(check_duplicate_keys(&ok).is_ok());
        members.push("\"k3\":0".into());
        let dup = format!("{{{}}}", members.join(","));
        assert!(matches!(
            check_duplicate_keys(&dup),
            Err(DomainError::DuplicateKey { ref key, .. }) if key == "k3"
        ));
        // Escaped and unescaped spellings collide in the hash-set path too.
        let mut m: Vec<String> = (0..20).map(|i| format!("\"x{i}\":0")).collect();
        m.push(r#""x1":1"#.into());
        assert!(check_duplicate_keys(&format!("{{{}}}", m.join(","))).is_err());
    }
}
