//! JSON → YAML 1.2 (Task 1027). Rules are specified in docs/SPEC.md §4.4.
//!
//! This is a small dedicated emitter rather than a serde YAML crate: the
//! widely used `serde_yaml` is archived, and emitting YAML from a JSON value
//! only needs a few dozen lines that we can test exhaustively. Policy:
//!
//! * block style; empty containers are written as `{}` / `[]`;
//! * every key and every string is double-quoted, so values like `no`, `on`,
//!   `1e3`, `~` or `null` stay strings in YAML 1.1 and 1.2 parsers;
//! * numbers keep their exact JSON text (valid YAML 1.2 core schema numbers);
//! * indentation uses spaces only (`tab` maps to two spaces).

use super::serializer::entries;
use crate::domain::{ConvertOptions, DomainError, JsonValue, OutputFormat};
use crate::ports::FormatConverter;

#[derive(Debug, Clone, Copy, Default)]
pub struct YamlConverter;

impl FormatConverter for YamlConverter {
    fn target(&self) -> OutputFormat {
        OutputFormat::Yaml
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        let mut out = String::new();
        let width = options.indent.space_width();
        write_node(&mut out, value, 0, width, options.sort_keys);
        Ok(out)
    }
}

fn spaces(out: &mut String, n: usize) {
    out.extend(std::iter::repeat_n(' ', n));
}

fn is_nonempty_container(v: &JsonValue) -> bool {
    match v {
        JsonValue::Array(a) => !a.is_empty(),
        JsonValue::Object(o) => !o.is_empty(),
        _ => false,
    }
}

/// Writes `value` starting at the current cursor, with continuation lines at
/// column `col`.
fn write_node(out: &mut String, value: &JsonValue, col: usize, width: usize, sort: bool) {
    match value {
        JsonValue::Object(map) if !map.is_empty() => {
            for (i, (key, item)) in entries(map, sort).into_iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                    spaces(out, col);
                }
                write_yaml_string(out, key);
                out.push(':');
                if is_nonempty_container(item) {
                    out.push('\n');
                    spaces(out, col + width);
                    write_node(out, item, col + width, width, sort);
                } else {
                    out.push(' ');
                    write_scalar(out, item);
                }
            }
        }
        JsonValue::Array(items) if !items.is_empty() => {
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                    spaces(out, col);
                }
                out.push_str("- ");
                write_node(out, item, col + 2, width, sort);
            }
        }
        other => write_scalar(out, other),
    }
}

fn write_scalar(out: &mut String, value: &JsonValue) {
    match value {
        JsonValue::Null => out.push_str("null"),
        JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Number(n) => out.push_str(&n.to_string()),
        JsonValue::String(s) => write_yaml_string(out, s),
        JsonValue::Array(_) => out.push_str("[]"),
        JsonValue::Object(_) => out.push_str("{}"),
    }
}

/// YAML double-quoted scalar. Escapes everything outside YAML's printable set
/// plus characters some parsers treat as line breaks (NEL, LS, PS) or BOMs.
fn write_yaml_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if needs_yaml_escape(c) => {
                let u = c as u32;
                if u <= 0xFFFF {
                    out.push_str(&format!("\\u{u:04X}"));
                } else {
                    out.push_str(&format!("\\U{u:08X}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn needs_yaml_escape(c: char) -> bool {
    let u = c as u32;
    u < 0x20
        || (0x7F..=0x9F).contains(&u)
        || matches!(u, 0x2028 | 0x2029 | 0xFEFF | 0xFFFE | 0xFFFF)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::IndentStyle;

    fn conv(s: &str) -> String {
        let v: JsonValue = serde_json::from_str(s).unwrap();
        YamlConverter
            .convert(&v, &ConvertOptions::default())
            .unwrap()
    }

    #[test]
    fn block_style_mapping_and_sequences() {
        let out =
            conv(r#"{"a":1,"b":[1,"x",{"k":true,"j":null}],"c":{},"d":[],"e":{"f":[[1,2],[]]}}"#);
        assert_eq!(
            out,
            "\"a\": 1\n\"b\":\n  - 1\n  - \"x\"\n  - \"k\": true\n    \"j\": null\n\"c\": {}\n\"d\": []\n\
             \"e\":\n  \"f\":\n    - - 1\n      - 2\n    - []"
        );
    }

    #[test]
    fn top_level_scalars() {
        assert_eq!(conv("1.50"), "1.50");
        assert_eq!(conv("\"no\""), "\"no\"");
        assert_eq!(conv("null"), "null");
        assert_eq!(conv("[]"), "[]");
    }

    #[test]
    fn escapes_unsafe_characters() {
        assert_eq!(
            conv(r#""a\"b\\c\nd\u0007e\u0085f g😀""#),
            "\"a\\\"b\\\\c\\nd\\u0007e\\u0085f\\u2028g😀\""
        );
    }

    #[test]
    fn indent_width_and_tab_fallback() {
        let v: JsonValue = serde_json::from_str(r#"{"a":{"b":1}}"#).unwrap();
        let four = ConvertOptions {
            indent: IndentStyle::Spaces(4),
            ..Default::default()
        };
        assert_eq!(
            YamlConverter.convert(&v, &four).unwrap(),
            "\"a\":\n    \"b\": 1"
        );
        let tab = ConvertOptions {
            indent: IndentStyle::Tab,
            ..Default::default()
        };
        assert_eq!(
            YamlConverter.convert(&v, &tab).unwrap(),
            "\"a\":\n  \"b\": 1"
        );
    }
}
