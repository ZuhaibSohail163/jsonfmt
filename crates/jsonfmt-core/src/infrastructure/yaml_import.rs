//! YAML → JSON import (Task 1133, ADR 0017). Rules are specified in
//! docs/SPEC.md §4.16.
//!
//! The event parser (`saphyr-parser`, YAML 1.2) only tokenizes; every rule
//! below is applied here:
//!
//! * exactly one document; a second document is an error;
//! * plain scalars are resolved with the YAML 1.2 core schema: `null`, `~`
//!   and empty are null; `true`/`false` (also `True`, `TRUE`, ...) are
//!   booleans; decimal, `0o` octal and `0x` hex integers and decimal floats
//!   are numbers, written as exact JSON number text (`+1` → `1`, `007` → `7`,
//!   `1.` → `1.0`, `.5` → `0.5`, `0x1F` → `31`); `.inf` and `.nan` are errors
//!   (JSON has no such numbers); everything else is a string;
//! * quoted and block scalars are strings;
//! * tags: the core tags `!!str`, `!!int`, `!!float`, `!!bool`, `!!null`,
//!   `!!seq` and `!!map` are honored (and checked); any other tag is an error;
//! * keys must be scalars; a sequence, mapping or alias as a key is an error;
//!   the key text is used as written (`1: a` gives `"1"`); two keys with the
//!   same text (including `1` and `"1"`) are an error;
//! * anchors and aliases are expanded, but at most [`MAX_ALIAS_VALUES`] values
//!   may be produced by aliases (stops "billion laughs" input);
//! * nesting deeper than the depth limit is an error.
//!
//! Messages never contain scalar values (only keys, shortened and escaped,
//! as for JSON duplicate keys).

use std::collections::HashMap;

use saphyr_parser::{Event, Marker, Parser, ScalarStyle, ScanError, Tag};

use crate::application::ports::FormatImporter;
use crate::domain::{DomainError, ImportOptions, InputFormat, JsonValue, Limits, safe_snippet};

/// Upper bound on values produced by alias expansion in one document.
pub(crate) const MAX_ALIAS_VALUES: u64 = 1_000_000;

/// [`FormatImporter`] for YAML 1.2.
#[derive(Debug, Clone, Copy, Default)]
pub struct YamlImporter;

impl FormatImporter for YamlImporter {
    fn source(&self) -> InputFormat {
        InputFormat::Yaml
    }

    fn import(
        &self,
        input: &str,
        _options: &ImportOptions,
        limits: &Limits,
    ) -> Result<JsonValue, DomainError> {
        check_printable(input)?;
        Builder::new(limits.max_depth).run(input)
    }
}

/// YAML 1.2 `c-printable` (§5.1): a stream may contain tab, line feed, carriage
/// return, printable ASCII, NEL (U+0085) and the rest of Unicode except C0/C1
/// controls, DEL, surrogates and U+FFFE/U+FFFF. Anything else is an error even
/// inside quotes; escaped forms such as `"\e"` stay valid. The parser does not
/// enforce this, so it is checked first. The message names the code point, never
/// the text around it.
fn check_printable(input: &str) -> Result<(), DomainError> {
    let (mut line, mut column, mut after_cr) = (1, 0, false);
    for c in input.chars() {
        match c {
            '\n' if after_cr => {}
            '\n' | '\r' => {
                line += 1;
                column = 0;
            }
            _ => column += 1,
        }
        after_cr = c == '\r';
        let printable = matches!(c,
            '\t' | '\n' | '\r' | ' '..='~' | '\u{85}'
            | '\u{A0}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..);
        if !printable {
            return Err(DomainError::Import {
                format: InputFormat::Yaml,
                line,
                column,
                message: format!(
                    "the character U+{:04X} is not allowed in YAML; write it as an escape in a double-quoted string",
                    u32::from(c)
                ),
            });
        }
    }
    Ok(())
}

fn error(at: &Marker, message: impl Into<String>) -> DomainError {
    DomainError::Import {
        format: InputFormat::Yaml,
        line: at.line().max(1),
        column: at.col() + 1,
        message: message.into(),
    }
}

fn scan_error(e: &ScanError) -> DomainError {
    error(e.marker(), e.info().to_string())
}

enum Frame {
    Sequence {
        items: Vec<JsonValue>,
        anchor: usize,
    },
    Mapping {
        map: serde_json::Map<String, JsonValue>,
        key: Option<String>,
        anchor: usize,
    },
}

struct Builder {
    max_depth: usize,
    stack: Vec<Frame>,
    anchors: HashMap<usize, (JsonValue, u64)>,
    alias_values: u64,
    root: Option<JsonValue>,
    documents: usize,
}

impl Builder {
    fn new(max_depth: usize) -> Self {
        Self {
            max_depth,
            stack: Vec::new(),
            anchors: HashMap::new(),
            alias_values: 0,
            root: None,
            documents: 0,
        }
    }

    fn run(mut self, input: &str) -> Result<JsonValue, DomainError> {
        for item in Parser::new_from_str(input) {
            let (event, span) = item.map_err(|e| scan_error(&e))?;
            let at = span.start;
            match event {
                Event::StreamStart | Event::StreamEnd | Event::Nothing | Event::DocumentEnd => {}
                Event::DocumentStart(_) => {
                    self.documents += 1;
                    if self.documents > 1 {
                        return Err(error(
                            &at,
                            "more than one document (---); convert one document at a time",
                        ));
                    }
                }
                Event::Alias(id) => {
                    if self.expecting_key() {
                        return Err(error(&at, "an alias cannot be used as a key"));
                    }
                    // Check the budget before cloning anything.
                    let count = self
                        .anchors
                        .get(&id)
                        .map(|(_, count)| *count)
                        .ok_or_else(|| error(&at, "unknown alias"))?;
                    self.alias_values += count;
                    if self.alias_values > MAX_ALIAS_VALUES {
                        return Err(DomainError::ImportLimit {
                            format: InputFormat::Yaml,
                            message: format!(
                                "aliases expand to more than {} values",
                                group(MAX_ALIAS_VALUES)
                            ),
                        });
                    }
                    let value = self.anchors.get(&id).map(|(v, _)| v.clone());
                    self.push(value.unwrap_or_default(), 0, &at)?;
                }
                Event::Scalar(text, style, anchor, tag) => {
                    if self.expecting_key() {
                        self.key(&text, tag.as_deref(), anchor, &at)?;
                    } else {
                        let value = resolve(&text, style, tag.as_deref(), &at)?;
                        self.push(value, anchor, &at)?;
                    }
                }
                Event::SequenceStart(anchor, tag) => {
                    self.open(&at, tag.as_deref(), "seq")?;
                    self.stack.push(Frame::Sequence {
                        items: Vec::new(),
                        anchor,
                    });
                }
                Event::MappingStart(anchor, tag) => {
                    self.open(&at, tag.as_deref(), "map")?;
                    self.stack.push(Frame::Mapping {
                        map: serde_json::Map::new(),
                        key: None,
                        anchor,
                    });
                }
                Event::SequenceEnd | Event::MappingEnd => {
                    let (value, anchor) = match self.stack.pop() {
                        Some(Frame::Sequence { items, anchor }) => {
                            (JsonValue::Array(items), anchor)
                        }
                        Some(Frame::Mapping { map, anchor, .. }) => {
                            (JsonValue::Object(map), anchor)
                        }
                        None => return Err(error(&at, "unbalanced collection end")),
                    };
                    self.push(value, anchor, &at)?;
                }
            }
        }
        self.root.ok_or(DomainError::EmptyInput)
    }

    fn expecting_key(&self) -> bool {
        matches!(self.stack.last(), Some(Frame::Mapping { key: None, .. }))
    }

    /// Checks a collection start: not in key position, a matching tag, depth.
    fn open(&self, at: &Marker, tag: Option<&Tag>, kind: &str) -> Result<(), DomainError> {
        if self.expecting_key() {
            return Err(error(
                at,
                "a sequence or mapping cannot be used as a key (complex keys have no JSON form)",
            ));
        }
        if let Some(tag) = tag
            && !(tag.is_yaml_core_schema() && tag.suffix == kind)
        {
            return Err(unsupported_tag(at, tag));
        }
        if self.stack.len() + 1 > self.max_depth {
            return Err(DomainError::NestingTooDeep {
                max: self.max_depth,
                line: at.line().max(1),
                column: at.col() + 1,
            });
        }
        Ok(())
    }

    fn key(
        &mut self,
        text: &str,
        tag: Option<&Tag>,
        anchor: usize,
        at: &Marker,
    ) -> Result<(), DomainError> {
        if let Some(tag) = tag
            && !(tag.is_yaml_core_schema() && tag.suffix == "str")
        {
            return Err(error(
                at,
                "only string keys can be converted (remove the tag from the key)",
            ));
        }
        let Some(Frame::Mapping { map, key, .. }) = self.stack.last_mut() else {
            return Ok(());
        };
        if map.contains_key(text) {
            return Err(error(
                at,
                format!(
                    "duplicate or colliding key \"{}\" (keys become JSON strings, so 1 and \"1\" collide)",
                    safe_snippet(text)
                ),
            ));
        }
        *key = Some(text.to_string());
        if anchor != 0 {
            self.anchors
                .insert(anchor, (JsonValue::String(text.to_string()), 1));
        }
        Ok(())
    }

    fn push(&mut self, value: JsonValue, anchor: usize, at: &Marker) -> Result<(), DomainError> {
        if anchor != 0 {
            let count = count(&value);
            self.anchors.insert(anchor, (value.clone(), count));
        }
        match self.stack.last_mut() {
            None => {
                if self.root.is_some() {
                    return Err(error(at, "more than one document"));
                }
                self.root = Some(value);
            }
            Some(Frame::Sequence { items, .. }) => items.push(value),
            Some(Frame::Mapping { map, key, .. }) => {
                if let Some(k) = key.take() {
                    map.insert(k, value);
                }
            }
        }
        Ok(())
    }
}

fn unsupported_tag(at: &Marker, tag: &Tag) -> DomainError {
    error(
        at,
        format!(
            "the tag \"!{}\" is not supported (only the core tags !!str, !!int, !!float, !!bool, !!null, !!seq and !!map)",
            safe_snippet(&tag.suffix)
        ),
    )
}

/// Resolves a scalar (rules in the module docs).
fn resolve(
    text: &str,
    style: ScalarStyle,
    tag: Option<&Tag>,
    at: &Marker,
) -> Result<JsonValue, DomainError> {
    let core = tag.map(|t| {
        if t.is_yaml_core_schema() {
            Ok(t.suffix.as_str())
        } else {
            Err(unsupported_tag(at, t))
        }
    });
    let core = core.transpose()?;
    let wrong = |want: &str| error(at, format!("the value does not match its !!{want} tag"));
    match core {
        Some("str") => return Ok(JsonValue::String(text.to_string())),
        Some("seq" | "map") => return Err(wrong(core.unwrap_or_default())),
        Some(other) if !matches!(other, "int" | "float" | "bool" | "null") => {
            return Err(error(
                at,
                format!(
                    "the tag \"!!{}\" is not supported (only the core tags !!str, !!int, !!float, !!bool, !!null, !!seq and !!map)",
                    safe_snippet(other)
                ),
            ));
        }
        _ => {}
    }
    let plain = style == ScalarStyle::Plain;
    if !plain && core.is_none() {
        return Ok(JsonValue::String(text.to_string()));
    }
    let value = plain_value(text, at)?;
    match (core, &value) {
        (None, _)
        | (Some("null"), JsonValue::Null)
        | (Some("bool"), JsonValue::Bool(_))
        | (Some("float"), JsonValue::Number(_)) => Ok(value),
        (Some("int"), JsonValue::Number(n)) if !n.to_string().contains(['.', 'e', 'E']) => {
            Ok(value)
        }
        (Some(want), _) => Err(wrong(want)),
    }
}

/// Core-schema resolution of a plain scalar.
fn plain_value(text: &str, at: &Marker) -> Result<JsonValue, DomainError> {
    match text {
        "" | "~" | "null" | "Null" | "NULL" => return Ok(JsonValue::Null),
        "true" | "True" | "TRUE" => return Ok(JsonValue::Bool(true)),
        "false" | "False" | "FALSE" => return Ok(JsonValue::Bool(false)),
        _ => {}
    }
    let unsigned = text.trim_start_matches(['-', '+']);
    if text.len() - unsigned.len() <= 1
        && matches!(
            unsigned,
            ".inf" | ".Inf" | ".INF" | ".nan" | ".NaN" | ".NAN"
        )
    {
        return Err(error(
            at,
            "infinity and NaN (.inf, .nan) have no JSON representation",
        ));
    }
    let number = if let Some(digits) = text.strip_prefix("0o") {
        radix(digits, 8, at)?
    } else if let Some(digits) = text.strip_prefix("0x") {
        radix(digits, 16, at)?
    } else {
        decimal(text)
    };
    Ok(match number {
        // The digits are kept exactly; the exponent marker is normalized
        // (`1e3` is written `1e+3`), as for all JSON numbers.
        Some(n) => match serde_json::from_str::<JsonValue>(&n) {
            Ok(number @ JsonValue::Number(_)) => number,
            _ => JsonValue::String(text.to_string()),
        },
        None => JsonValue::String(text.to_string()),
    })
}

/// `0o`/`0x` digits as decimal text; `None` when they are not all digits.
fn radix(digits: &str, base: u32, at: &Marker) -> Result<Option<String>, DomainError> {
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(base)) {
        return Ok(None);
    }
    match u128::from_str_radix(digits, base) {
        Ok(n) => Ok(Some(n.to_string())),
        Err(_) => Err(error(at, "the integer is too large to convert")),
    }
}

/// A core-schema decimal int or float as JSON number text, or `None`.
/// Grammar: `[-+]?(\.[0-9]+|[0-9]+(\.[0-9]*)?)([eE][-+]?[0-9]+)?`.
fn decimal(text: &str) -> Option<String> {
    let (sign, rest) = match text.as_bytes().first() {
        Some(b'-') => ("-", &text[1..]),
        Some(b'+') => ("", &text[1..]),
        _ => ("", text),
    };
    let (mantissa, exponent) = match rest.find(['e', 'E']) {
        Some(i) => (&rest[..i], Some(&rest[i + 1..])),
        None => (rest, None),
    };
    let (int, frac) = match mantissa.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (mantissa, None),
    };
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !all_digits(int) || !frac.is_none_or(all_digits) {
        return None;
    }
    if int.is_empty() && frac.is_none_or(str::is_empty) {
        return None;
    }
    let mut out = String::from(sign);
    let trimmed = int.trim_start_matches('0');
    out.push_str(if trimmed.is_empty() { "0" } else { trimmed });
    if let Some(f) = frac {
        out.push('.');
        out.push_str(if f.is_empty() { "0" } else { f });
    }
    if let Some(e) = exponent {
        let digits = e.strip_prefix(['-', '+']).unwrap_or(e);
        if digits.is_empty() || !all_digits(digits) {
            return None;
        }
        out.push('e');
        out.push_str(e);
    }
    Some(out)
}

fn count(value: &JsonValue) -> u64 {
    1 + match value {
        JsonValue::Array(items) => items.iter().map(count).sum(),
        JsonValue::Object(map) => map.values().map(count).sum(),
        _ => 0,
    }
}

fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn import(input: &str) -> Result<JsonValue, DomainError> {
        YamlImporter.import(input, &ImportOptions::default(), &Limits::default())
    }

    fn v(s: &str) -> JsonValue {
        serde_json::from_str(s).unwrap()
    }

    /// YAML 1.2 §5.1: raw C0/C1 controls, DEL and U+FFFE/U+FFFF are rejected wherever
    /// they appear, with their position; escapes, tabs, line breaks, NEL and a BOM are fine.
    #[test]
    fn raw_control_characters_are_rejected_but_escapes_are_not() {
        for (input, line, column, code) in [
            ("a: \u{1b}[0m\n", 1, 4, "U+001B"),
            ("a: \"x\u{0}y\"", 1, 6, "U+0000"),
            ("a: 1\r\nb: '\u{7f}'\n", 2, 5, "U+007F"),
            ("a: 1\rb: \u{9b}", 2, 4, "U+009B"),
            ("- \u{ffff}", 1, 3, "U+FFFF"),
            ("# \u{8} in a comment", 1, 3, "U+0008"),
        ] {
            match import(input) {
                Err(DomainError::Import {
                    format: InputFormat::Yaml,
                    line: l,
                    column: c,
                    message,
                }) => {
                    assert_eq!((l, c), (line, column), "{input:?}");
                    assert!(
                        message.contains(code) && message.contains("not allowed"),
                        "{message}"
                    );
                }
                other => panic!("{input:?}: {other:?}"),
            }
        }
        assert_eq!(
            import("\u{feff}a: \"\\e\\x00\\u001b\"\nb:\t\"tab\\tend\"\r\nc: x\u{85}y\u{a0}\u{e9}\u{1f600}\n").unwrap(),
            v(r#"{"a":"\u001b\u0000\u001b","b":"tab\tend","c":"x\u0085y\u00a0é😀"}"#)
        );
    }

    #[test]
    fn mappings_sequences_and_scalars() {
        let yaml = "\
name: Ann
age: 42
ratio: 1.50
big: 123456789012345678901234567890
tags: [a, 'b', \"c\"]
empty:
tilde: ~
ok: True
quoted: \"42\"
block: |
  line1
  line2
nested:
  - x: 1
  - {y: null}
";
        assert_eq!(
            import(yaml).unwrap(),
            v(
                r#"{"name":"Ann","age":42,"ratio":1.50,"big":123456789012345678901234567890,
                 "tags":["a","b","c"],"empty":null,"tilde":null,"ok":true,"quoted":"42",
                 "block":"line1\nline2\n","nested":[{"x":1},{"y":null}]}"#
            )
        );
        let out = import("ratio: 1.50\nbig: 123456789012345678901234567890").unwrap();
        assert_eq!(out["ratio"].to_string(), "1.50", "exact number text");
        assert_eq!(out["big"].to_string(), "123456789012345678901234567890");
    }

    #[test]
    fn core_schema_numbers_become_json_numbers() {
        for (yaml, json) in [
            ("+1", "1"),
            ("007", "7"),
            ("-0", "-0"),
            ("1.", "1.0"),
            (".5", "0.5"),
            ("-.5e3", "-0.5e+3"),
            ("1e+5", "1e+5"),
            ("2E-7", "2e-7"),
            ("0o17", "15"),
            ("0x1F", "31"),
        ] {
            assert_eq!(import(yaml).unwrap().to_string(), json, "{yaml}");
        }
        for text in [
            "1.2.3", "0x", "0xZ", "1_000", "12abc", "e5", ".", "-x", "1e",
        ] {
            assert_eq!(
                import(text).unwrap(),
                JsonValue::String(text.into()),
                "{text}"
            );
        }
        for bad in [".inf", "-.Inf", "+.INF", ".nan", ".NaN"] {
            let err = import(bad).unwrap_err();
            assert!(err.to_string().contains("no JSON representation"), "{bad}");
        }
        assert!(import("0x123456789012345678901234567890123456789").is_err());
    }

    #[test]
    fn tags() {
        assert_eq!(import("!!str 42").unwrap(), v("\"42\""));
        assert_eq!(import("!!int 42").unwrap(), v("42"));
        assert_eq!(import("!!float 42").unwrap(), v("42"));
        assert_eq!(import("!!bool true").unwrap(), v("true"));
        assert_eq!(import("!!null ~").unwrap(), v("null"));
        assert_eq!(import("!!seq [1]").unwrap(), v("[1]"));
        assert_eq!(import("!!map {a: 1}").unwrap(), v(r#"{"a":1}"#));
        for bad in [
            "!!int 4.5",
            "!!bool yes",
            "!!seq {a: 1}",
            "!custom x",
            "!!binary aGk=",
            "!!set {a}",
        ] {
            assert!(import(bad).is_err(), "{bad}");
        }
        let err = import("x: !secret value").unwrap_err();
        assert!(err.to_string().contains("\"!secret\""), "{err}");
    }

    #[test]
    fn keys() {
        assert_eq!(
            import("1: a\ntrue: b\nnull: c").unwrap(),
            v(r#"{"1":"a","true":"b","null":"c"}"#)
        );
        for (yaml, message) in [
            ("a: 1\na: 2", "duplicate or colliding key \"a\""),
            ("1: a\n\"1\": b", "duplicate or colliding key \"1\""),
            ("? [a, b]\n: c", "cannot be used as a key"),
            ("? {a: 1}\n: c", "cannot be used as a key"),
            ("x: &k a\n*k : b", "alias cannot be used as a key"),
            ("!!int 1: a", "only string keys"),
        ] {
            let err = import(yaml).unwrap_err();
            assert!(err.to_string().contains(message), "{yaml}: {err}");
            assert!(err.location().is_some());
        }
    }

    #[test]
    fn documents_anchors_and_limits() {
        assert_eq!(import("---\na: 1\n...\n").unwrap(), v(r#"{"a":1}"#));
        let err = import("a: 1\n---\nb: 2\n").unwrap_err();
        assert_eq!(err.location(), Some((2, 1)));
        assert!(err.to_string().contains("more than one document"));
        assert_eq!(
            import("base: &b {x: 1}\ncopy: *b\nlist: [*b, *b]").unwrap(),
            v(r#"{"base":{"x":1},"copy":{"x":1},"list":[{"x":1},{"x":1}]}"#)
        );
        // Billion laughs: each level multiplies by 10.
        let mut yaml = String::from("a0: &a0 [x, x, x, x, x, x, x, x, x, x]\n");
        for i in 1..9 {
            let refs = vec![format!("*a{}", i - 1); 10].join(", ");
            yaml.push_str(&format!("a{i}: &a{i} [{refs}]\n"));
        }
        let err = import(&yaml).unwrap_err();
        assert!(matches!(err, DomainError::ImportLimit { .. }), "{err}");
        assert_eq!(err.category().exit_code(), 5);
        let deep = format!("{}1{}", "[".repeat(5), "]".repeat(5));
        let limits = Limits::new(1024, 4).unwrap();
        let err = YamlImporter
            .import(&deep, &ImportOptions::default(), &limits)
            .unwrap_err();
        assert!(
            matches!(
                err,
                DomainError::NestingTooDeep {
                    max: 4,
                    line: 1,
                    column: 5
                }
            ),
            "{err:?}"
        );
        assert_eq!(import("# only a comment"), Err(DomainError::EmptyInput));
    }

    #[test]
    fn syntax_errors_have_locations_without_values() {
        let err = import("a: [1, 2\nb: secret").unwrap_err();
        assert!(
            matches!(
                err,
                DomainError::Import {
                    format: InputFormat::Yaml,
                    ..
                }
            ),
            "{err}"
        );
        assert!(err.location().is_some());
        assert!(!err.to_string().contains("secret"), "{err}");
        assert_eq!(group(1_000_000), "1,000,000");
    }
}
