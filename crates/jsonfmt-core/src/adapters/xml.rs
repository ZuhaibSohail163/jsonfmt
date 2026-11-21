//! JSON → XML (Task 1025). Mapping rules are specified in docs/SPEC.md §4.2.
//!
//! * The document element is `<root>`.
//! * Object members become child elements named after the key when the key is
//!   a safe XML name; otherwise `<entry name="original key">` is used, so no
//!   key is ever altered or lost.
//! * Array items become repeated `<item>` children.
//! * Strings, numbers and booleans become text content; `null` becomes
//!   `<x nil="true"/>`; empty arrays and objects become `<x/>`.
//! * The conversion is one-way: XML text has no types, so `"1"` and `1` look
//!   the same, as do `[]` and `{}`.
//! * Characters XML 1.0 cannot represent at all (most C0 controls, U+FFFE,
//!   U+FFFF) cause a conversion error with the JSON path.

use super::serializer::entries;
use super::{PathSeg, render_path};
use crate::domain::{ConvertOptions, DomainError, JsonValue, OutputFormat};
use crate::ports::FormatConverter;

const ROOT: &str = "root";
const ITEM: &str = "item";
const ENTRY: &str = "entry";

#[derive(Debug, Clone, Copy, Default)]
pub struct XmlConverter;

impl FormatConverter for XmlConverter {
    fn target(&self) -> OutputFormat {
        OutputFormat::Xml
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        let mut w = Writer {
            out: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"),
            unit: options.indent.unit(),
            sort: options.sort_keys,
            path: Vec::new(),
        };
        w.element(ROOT, None, value, 0)?;
        Ok(w.out)
    }
}

struct Writer<'a> {
    out: String,
    unit: String,
    sort: bool,
    path: Vec<PathSeg<'a>>,
}

impl<'a> Writer<'a> {
    fn indent(&mut self, level: usize) {
        self.out.push('\n');
        for _ in 0..level {
            self.out.push_str(&self.unit);
        }
    }

    fn error(&self, reason: String) -> DomainError {
        DomainError::UnsupportedConversion {
            format: OutputFormat::Xml,
            path: render_path(&self.path),
            reason,
        }
    }

    fn element(
        &mut self,
        name: &str,
        name_attr: Option<&str>,
        value: &'a JsonValue,
        level: usize,
    ) -> Result<(), DomainError> {
        self.out.push('<');
        self.out.push_str(name);
        if let Some(original) = name_attr {
            self.out.push_str(" name=\"");
            self.escape(original, true)?;
            self.out.push('"');
        }
        match value {
            JsonValue::Null => self.out.push_str(" nil=\"true\"/>"),
            JsonValue::Bool(b) => {
                self.out.push('>');
                self.out.push_str(if *b { "true" } else { "false" });
                self.close(name);
            }
            JsonValue::Number(n) => {
                self.out.push('>');
                self.out.push_str(&n.to_string());
                self.close(name);
            }
            JsonValue::String(s) => {
                self.out.push('>');
                self.escape(s, false)?;
                self.close(name);
            }
            JsonValue::Array(items) if items.is_empty() => self.out.push_str("/>"),
            JsonValue::Object(map) if map.is_empty() => self.out.push_str("/>"),
            JsonValue::Array(items) => {
                self.out.push('>');
                for (i, item) in items.iter().enumerate() {
                    self.path.push(PathSeg::Index(i));
                    self.indent(level + 1);
                    self.element(ITEM, None, item, level + 1)?;
                    self.path.pop();
                }
                self.indent(level);
                self.close(name);
            }
            JsonValue::Object(map) => {
                self.out.push('>');
                for (key, item) in entries(map, self.sort) {
                    self.path.push(PathSeg::Key(key));
                    self.indent(level + 1);
                    if is_safe_element_name(key) {
                        self.element(key, None, item, level + 1)?;
                    } else {
                        self.element(ENTRY, Some(key), item, level + 1)?;
                    }
                    self.path.pop();
                }
                self.indent(level);
                self.close(name);
            }
        }
        Ok(())
    }

    fn close(&mut self, name: &str) {
        self.out.push_str("</");
        self.out.push_str(name);
        self.out.push('>');
    }

    /// Escapes text or attribute content, rejecting characters XML 1.0 forbids.
    fn escape(&mut self, s: &str, attribute: bool) -> Result<(), DomainError> {
        for c in s.chars() {
            match c {
                '&' => self.out.push_str("&amp;"),
                '<' => self.out.push_str("&lt;"),
                '>' => self.out.push_str("&gt;"),
                '"' if attribute => self.out.push_str("&quot;"),
                // XML parsers normalize raw CR (and whitespace in attributes);
                // character references survive that normalization.
                '\r' => self.out.push_str("&#xD;"),
                '\n' if attribute => self.out.push_str("&#xA;"),
                '\t' if attribute => self.out.push_str("&#x9;"),
                '\t' | '\n' => self.out.push(c),
                c if is_forbidden_xml_char(c) => {
                    return Err(self.error(format!(
                        "character U+{:04X} cannot be represented in XML 1.0",
                        c as u32
                    )));
                }
                c => self.out.push(c),
            }
        }
        Ok(())
    }
}

fn is_forbidden_xml_char(c: char) -> bool {
    let u = c as u32;
    (u < 0x20 && !matches!(c, '\t' | '\n' | '\r')) || u == 0xFFFE || u == 0xFFFF
}

/// XML 1.0 (5th ed.) `Name`, minus `:` (reserved for namespaces) and minus names
/// starting with "xml" in any case (reserved by the specification).
pub(crate) fn is_safe_element_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !is_name_start_char(first) {
        return false;
    }
    if name.len() >= 3 && name.as_bytes()[..3].eq_ignore_ascii_case(b"xml") {
        return false;
    }
    chars.all(is_name_char)
}

fn is_name_start_char(c: char) -> bool {
    matches!(c,
        'A'..='Z' | '_' | 'a'..='z'
        | '\u{C0}'..='\u{D6}' | '\u{D8}'..='\u{F6}' | '\u{F8}'..='\u{2FF}'
        | '\u{370}'..='\u{37D}' | '\u{37F}'..='\u{1FFF}' | '\u{200C}'..='\u{200D}'
        | '\u{2070}'..='\u{218F}' | '\u{2C00}'..='\u{2FEF}' | '\u{3001}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FDCF}' | '\u{FDF0}'..='\u{FFFD}' | '\u{10000}'..='\u{EFFFF}')
}

fn is_name_char(c: char) -> bool {
    is_name_start_char(c)
        || matches!(c, '-' | '.' | '0'..='9' | '\u{B7}' | '\u{300}'..='\u{36F}' | '\u{203F}'..='\u{2040}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::IndentStyle;

    fn conv(s: &str) -> Result<String, DomainError> {
        let v: JsonValue = serde_json::from_str(s).unwrap();
        XmlConverter.convert(&v, &ConvertOptions::default())
    }

    const DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n";

    #[test]
    fn maps_objects_arrays_and_scalars() {
        let out = conv(r#"{"name":"Ada","tags":["a",1,true],"none":null,"e":{},"l":[]}"#).unwrap();
        assert_eq!(
            out,
            format!(
                "{DECL}<root>\n  <name>Ada</name>\n  <tags>\n    <item>a</item>\n    <item>1</item>\n    \
                 <item>true</item>\n  </tags>\n  <none nil=\"true\"/>\n  <e/>\n  <l/>\n</root>"
            )
        );
    }

    #[test]
    fn top_level_primitives_and_arrays() {
        assert_eq!(conv("42").unwrap(), format!("{DECL}<root>42</root>"));
        assert_eq!(conv("null").unwrap(), format!("{DECL}<root nil=\"true\"/>"));
        assert_eq!(conv("\"\"").unwrap(), format!("{DECL}<root></root>"));
        assert_eq!(
            conv("[[1]]").unwrap(),
            format!("{DECL}<root>\n  <item>\n    <item>1</item>\n  </item>\n</root>")
        );
    }

    #[test]
    fn invalid_names_use_entry_with_original_key() {
        let out =
            conv(r#"{"1st":1,"a b":2,"xmlns":3,"ns:x":4,"":5,"ok-name.1":6,"<&\">":7}"#).unwrap();
        assert!(out.contains("<entry name=\"1st\">1</entry>"));
        assert!(out.contains("<entry name=\"a b\">2</entry>"));
        assert!(out.contains("<entry name=\"xmlns\">3</entry>"));
        assert!(out.contains("<entry name=\"ns:x\">4</entry>"));
        assert!(out.contains("<entry name=\"\">5</entry>"));
        assert!(out.contains("<ok-name.1>6</ok-name.1>"));
        assert!(out.contains("<entry name=\"&lt;&amp;&quot;&gt;\">7</entry>"));
    }

    #[test]
    fn escapes_text() {
        let out = conv(r#"{"t":"a<b & c>d \"q\" 'x'\r\n\tz"}"#).unwrap();
        assert!(
            out.contains("<t>a&lt;b &amp; c&gt;d \"q\" 'x'&#xD;\n\tz</t>"),
            "{out}"
        );
    }

    #[test]
    fn rejects_unrepresentable_characters_with_path() {
        let err = conv(r#"{"a":[{"b":"x\u0001"}]}"#).unwrap_err();
        assert_eq!(
            err,
            DomainError::UnsupportedConversion {
                format: OutputFormat::Xml,
                path: "$.a[0].b".into(),
                reason: "character U+0001 cannot be represented in XML 1.0".into()
            }
        );
    }

    #[test]
    fn honors_indent_and_sort() {
        let v: JsonValue = serde_json::from_str(r#"{"b":1,"a":2}"#).unwrap();
        let opts = ConvertOptions {
            indent: IndentStyle::Tab,
            sort_keys: true,
            ..Default::default()
        };
        assert_eq!(
            XmlConverter.convert(&v, &opts).unwrap(),
            format!("{DECL}<root>\n\t<a>2</a>\n\t<b>1</b>\n</root>")
        );
    }

    #[test]
    fn name_rules() {
        for ok in ["a", "_x", "é", "a-b.c1", "名前"] {
            assert!(is_safe_element_name(ok), "{ok}");
        }
        for bad in ["", "1", "-a", ".a", "a b", "a:b", "XmlThing", "a/b"] {
            assert!(!is_safe_element_name(bad), "{bad}");
        }
    }
}
