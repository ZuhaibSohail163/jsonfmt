//! JSON → JSON Lines (Task 1128, docs/SPEC.md §4.9).
//!
//! * The document must be a top-level array; each element becomes one line
//!   of compact JSON, in order. Numbers keep their exact text.
//! * An empty array gives empty output: zero records, which reads back as
//!   an empty array (§4.14). Writing adds no newline to empty text, so the
//!   file is empty, as for CSV of an empty array.
//! * Lines are joined with LF. The engine adds no final newline; writing to a
//!   file or stream adds one (`with_trailing_newline`).

use crate::domain::serialize::to_compact;
use crate::domain::{ConvertOptions, DomainError, JsonValue, OutputFormat};

/// Converts a top-level array to JSON Lines (rules in the module docs).
pub(crate) fn to_json_lines(
    value: &JsonValue,
    options: &ConvertOptions,
) -> Result<String, DomainError> {
    let fail = |reason: &str| DomainError::UnsupportedConversion {
        format: OutputFormat::JsonLines,
        path: "$".into(),
        reason: reason.into(),
    };
    let JsonValue::Array(items) = value else {
        return Err(fail(
            "JSON Lines needs a top-level array; each element becomes one line",
        ));
    };
    let lines: Vec<String> = items
        .iter()
        .map(|v| to_compact(v, options.sort_keys))
        .collect();
    Ok(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn convert(s: &str, sort_keys: bool) -> Result<String, DomainError> {
        let options = ConvertOptions {
            sort_keys,
            ..ConvertOptions::default()
        };
        to_json_lines(&serde_json::from_str(s).unwrap(), &options)
    }

    #[test]
    fn each_element_is_one_compact_line() {
        assert_eq!(
            convert(r#"[{"b":1,"a":[1, 2]}, "x\ny", 1.50, null]"#, false).unwrap(),
            "{\"b\":1,\"a\":[1,2]}\n\"x\\ny\"\n1.50\nnull"
        );
        assert_eq!(
            convert(r#"[{"b":1,"a":2}]"#, true).unwrap(),
            r#"{"a":2,"b":1}"#
        );
    }

    #[test]
    fn non_arrays_are_rejected_and_an_empty_array_is_zero_records() {
        for input in ["{}", "1", "\"s\"", "null"] {
            let err = convert(input, false).unwrap_err();
            assert!(
                matches!(
                    err,
                    DomainError::UnsupportedConversion {
                        format: OutputFormat::JsonLines,
                        ..
                    }
                ),
                "{input}: {err}"
            );
        }
        assert_eq!(convert("[]", false).unwrap(), "");
        assert_eq!(convert("[ ]", true).unwrap(), "");
    }
}
