//! Pretty and compact JSON serializers (Tasks 1023, 1024).
//!
//! Output policy (docs/SPEC.md §2):
//! * numbers keep every digit of their input text (no float rounding); the
//!   exponent marker is normalized to `e+`/`e-` (`1E5` → `1e+5`);
//! * object keys keep input order unless `sort_keys`, which sorts recursively
//!   by Unicode code point;
//! * strings are re-escaped minimally (`"`, `\`, control characters); other
//!   characters, including non-ASCII, are written literally. `é` in the
//!   input therefore becomes `é`: the same JSON string, different bytes.
//!
//! These are pure functions; `infrastructure::adapters::JsonWriter` exposes
//! them through the `JsonSerializer` port.
//!
//! Memory: the text is rendered twice by the same code, first only counting
//! bytes, then into a string of exactly that capacity. A growing buffer would
//! briefly hold its old and new allocation (up to about 2.6× the output)
//! while the whole document is still in memory (docs/BENCHMARKS.md).

use super::entities::{FormatOptions, JsonValue};

/// Pretty-prints `value` with the given indentation and key order.
pub(crate) fn to_pretty(value: &JsonValue, options: &FormatOptions) -> String {
    let unit = options.indent.unit();
    render(value, Some(&unit), options.sort_keys)
}

/// Serializes `value` without insignificant whitespace.
pub(crate) fn to_compact(value: &JsonValue, sort_keys: bool) -> String {
    render(value, None, sort_keys)
}

/// Measures, then writes into a string of the exact length (see the module docs).
fn render(value: &JsonValue, indent: Option<&str>, sort: bool) -> String {
    let mut length = Measure(0);
    write_value(&mut length, value, indent, 0, sort);
    let mut out = String::with_capacity(length.0);
    write_value(&mut out, value, indent, 0, sort);
    debug_assert_eq!(out.len(), length.0, "the two passes must agree");
    out
}

/// Where serialized text goes: a string, or a byte counter for sizing.
pub(crate) trait Output {
    fn push(&mut self, c: char);
    fn push_str(&mut self, s: &str);
}

impl Output for String {
    fn push(&mut self, c: char) {
        String::push(self, c);
    }
    fn push_str(&mut self, s: &str) {
        String::push_str(self, s);
    }
}

/// Counts the bytes that would be written.
struct Measure(usize);

impl Output for Measure {
    fn push(&mut self, c: char) {
        self.0 += c.len_utf8();
    }
    fn push_str(&mut self, s: &str) {
        self.0 += s.len();
    }
}

/// Object entries in output order.
pub(crate) fn entries(
    map: &serde_json::Map<String, JsonValue>,
    sort_keys: bool,
) -> Vec<(&String, &JsonValue)> {
    let mut v: Vec<_> = map.iter().collect();
    if sort_keys {
        // `str` ordering is byte-wise, which for UTF-8 equals code point order.
        v.sort_by(|a, b| a.0.cmp(b.0));
    }
    v
}

fn newline_indent<O: Output>(out: &mut O, unit: &str, level: usize) {
    out.push('\n');
    for _ in 0..level {
        out.push_str(unit);
    }
}

fn write_value<O: Output>(
    out: &mut O,
    value: &JsonValue,
    indent: Option<&str>,
    level: usize,
    sort: bool,
) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Number(n) => out.push_str(&n.to_string()),
        JsonValue::String(s) => write_json_string(out, s),
        JsonValue::Array(items) => {
            if items.is_empty() {
                out.push_str("[]");
                return;
            }
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if let Some(unit) = indent {
                    newline_indent(out, unit, level + 1);
                }
                write_value(out, item, indent, level + 1, sort);
            }
            if let Some(unit) = indent {
                newline_indent(out, unit, level);
            }
            out.push(']');
        }
        JsonValue::Object(map) => {
            if map.is_empty() {
                out.push_str("{}");
                return;
            }
            out.push('{');
            for (i, (key, item)) in entries(map, sort).into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if let Some(unit) = indent {
                    newline_indent(out, unit, level + 1);
                }
                write_json_string(out, key);
                out.push(':');
                if indent.is_some() {
                    out.push(' ');
                }
                write_value(out, item, indent, level + 1, sort);
            }
            if let Some(unit) = indent {
                newline_indent(out, unit, level);
            }
            out.push('}');
        }
    }
}

/// Writes `s` as a JSON string literal with minimal escaping.
pub(crate) fn write_json_string<O: Output>(out: &mut O, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::IndentStyle;

    fn v(s: &str) -> JsonValue {
        serde_json::from_str(s).unwrap()
    }

    fn pretty(s: &str, indent: IndentStyle, sort_keys: bool) -> String {
        to_pretty(&v(s), &FormatOptions { indent, sort_keys })
    }

    /// The text is allocated once at its exact size (CSV import memory, BENCHMARKS.md).
    #[test]
    fn output_is_allocated_at_its_exact_size() {
        let doc = v(r#"{"z":[1,2.50,-3e5,null,true,{}],"é\u0001\"\\":"tab\tline\nü😀","a":[]}"#);
        for indent in [
            IndentStyle::Spaces(2),
            IndentStyle::Spaces(4),
            IndentStyle::Tab,
        ] {
            for sort_keys in [false, true] {
                let text = to_pretty(&doc, &FormatOptions { indent, sort_keys });
                assert_eq!(text.capacity(), text.len(), "{indent:?} {sort_keys}");
            }
        }
        let text = to_compact(&doc, false);
        assert_eq!(text.capacity(), text.len());
        assert_eq!(
            text,
            r#"{"z":[1,2.50,-3e+5,null,true,{}],"é\u0001\"\\":"tab\tline\nü😀","a":[]}"#
        );
    }

    #[test]
    fn pretty_two_four_and_tab() {
        let input = r#"{"b":[1,{"x":null}],"a":{}}"#;
        assert_eq!(
            pretty(input, IndentStyle::Spaces(2), false),
            "{\n  \"b\": [\n    1,\n    {\n      \"x\": null\n    }\n  ],\n  \"a\": {}\n}"
        );
        assert_eq!(pretty("[1]", IndentStyle::Spaces(4), false), "[\n    1\n]");
        assert_eq!(
            pretty(r#"{"a":[true]}"#, IndentStyle::Tab, false),
            "{\n\t\"a\": [\n\t\ttrue\n\t]\n}"
        );
    }

    #[test]
    fn recursive_sort_and_order_preservation() {
        let input = r#"{"z":1,"a":{"y":1,"b":2},"m":[{"d":1,"c":2}]}"#;
        assert_eq!(to_compact(&v(input), false), input);
        assert_eq!(
            to_compact(&v(input), true),
            r#"{"a":{"b":2,"y":1},"m":[{"c":2,"d":1}],"z":1}"#
        );
        // Code point order: uppercase before lowercase, ASCII before non-ASCII.
        assert_eq!(
            to_compact(&v(r#"{"é":1,"b":2,"B":3,"10":4,"9":5}"#), true),
            r#"{"10":4,"9":5,"B":3,"b":2,"é":1}"#
        );
    }

    #[test]
    fn top_level_primitives() {
        for s in ["1", "\"x\"", "true", "null", "[]", "{}"] {
            assert_eq!(pretty(s, IndentStyle::default(), false), s);
            assert_eq!(to_compact(&v(s), false), s);
        }
    }

    #[test]
    fn string_escaping() {
        let input = r#""q\"b\\s\/n\nt\tc\u0001eé 😀""#;
        assert_eq!(
            to_compact(&v(input), false),
            "\"q\\\"b\\\\s/n\\nt\\tc\\u0001eé 😀\""
        );
    }

    #[test]
    fn numbers_are_verbatim() {
        let input = "[1.0,1e5,1E-05,-0,123456789012345678901234567890,0.30000000000000004]";
        // Digits are kept exactly; only the exponent marker is normalized.
        assert_eq!(
            to_compact(&v(input), false),
            "[1.0,1e+5,1e-05,-0,123456789012345678901234567890,0.30000000000000004]"
        );
    }
}
