//! Domain layer: the JSON value model, value objects (options, formats,
//! limits), errors, and the pure processing rules: serialization, the
//! XML/CSV/YAML/JSON Lines conversions, TypeScript/JSON Schema/C#/Python/Rust
//! generation, JSONPath queries, structural comparison, JSON repair, JSON Patch,
//! redaction, and the outline and token classification
//! behind the GUI tree view and syntax highlighting. Nothing here performs
//! I/O, and nothing imports `application`, `infrastructure`, iced or clap
//! (enforced by `tests/architecture.rs`).

pub(crate) mod convert;
pub(crate) mod diff;
mod entities;
mod errors;
pub(crate) mod generate;
pub(crate) mod json_path;
pub(crate) mod jsonl;
mod limits;
pub(crate) mod number;
pub mod outline;
pub(crate) mod patch;
pub(crate) mod query;
pub(crate) mod redact;
pub(crate) mod repair;
pub(crate) mod serialize;
mod syntax;
pub mod update;

pub use diff::{DiffFormat, DiffKind, DiffOptions, DiffReport, DiffStep, Difference};
pub use entities::{
    ConvertOptions, CsvDelimiter, CsvFormulaPolicy, CsvImportOptions, FormatOptions, ImportOptions,
    IndentStyle, InputFormat, JsonDocument, JsonValue, LinesReport, OutputFormat, ValidationReport,
    ValueKind,
};
pub use errors::{DomainError, ErrorCategory, IoOperation, human_bytes, safe_snippet};
pub use limits::Limits;
pub use patch::PatchKind;
pub use query::{JsonPathQuery, QueryOptions, QueryReport};
pub use redact::{DEFAULT_REPLACEMENT, RedactOptions, RedactReport};
pub use repair::{Repair, RepairKind, RepairReport};
pub use syntax::{
    Token, TokenKind, tokenize_line, tokenize_typescript_line, tokenize_xml_line,
    tokenize_yaml_line,
};

/// True when `input` contains only the four JSON whitespace characters
/// (space, tab, LF, CR). Such input is "empty" ([`DomainError::EmptyInput`]);
/// other Unicode whitespace such as U+00A0 is a syntax error instead.
///
/// ```
/// use jsonfmt_core::domain::is_json_blank;
/// assert!(is_json_blank(" \r\n\t"));
/// assert!(is_json_blank(""));
/// assert!(!is_json_blank("\u{00A0}"));
/// ```
pub fn is_json_blank(input: &str) -> bool {
    input
        .bytes()
        .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
}

/// Ensures text written to a file or stream ends with exactly one trailing
/// newline. Both the CLI and the GUI "Save output" action use this, so files
/// written by either interface are byte-identical (docs/SPEC.md §6).
///
/// ```
/// use jsonfmt_core::with_trailing_newline;
/// assert_eq!(with_trailing_newline("{}"), "{}\n");
/// assert_eq!(with_trailing_newline("a,b\r\n"), "a,b\r\n"); // CSV already ends with CRLF
/// ```
pub fn with_trailing_newline(text: &str) -> std::borrow::Cow<'_, str> {
    if text.is_empty() || text.ends_with('\n') {
        std::borrow::Cow::Borrowed(text)
    } else {
        std::borrow::Cow::Owned(format!("{text}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trailing_newline_is_added_once() {
        assert_eq!(with_trailing_newline("{}"), "{}\n");
        assert_eq!(with_trailing_newline("a\r\n"), "a\r\n");
        assert_eq!(with_trailing_newline(""), "");
    }

    #[test]
    fn default_options() {
        let f = FormatOptions::default();
        assert_eq!(f.indent, IndentStyle::Spaces(2));
        assert!(!f.sort_keys);
        let c = ConvertOptions::default();
        assert_eq!(c.indent, IndentStyle::Spaces(2));
        assert_eq!(c.csv_formula_policy, CsvFormulaPolicy::Escape);
        assert!(!c.sort_keys);
        let l = Limits::default();
        assert_eq!(l.max_input_bytes, 64 * 1024 * 1024);
        assert_eq!(l.max_depth, 100);
    }

    #[test]
    fn indent_parsing() {
        assert_eq!("4".parse::<IndentStyle>().unwrap(), IndentStyle::Spaces(4));
        assert_eq!("tab".parse::<IndentStyle>().unwrap(), IndentStyle::Tab);
        assert_eq!("TAB".parse::<IndentStyle>().unwrap(), IndentStyle::Tab);
        for bad in ["0", "17", "-1", "two", ""] {
            let err = bad.parse::<IndentStyle>().unwrap_err();
            assert_eq!(err.category(), ErrorCategory::Usage, "{bad}");
        }
        assert_eq!(IndentStyle::Spaces(3).unit(), "   ");
        assert_eq!(IndentStyle::Tab.unit(), "\t");
        assert_eq!(IndentStyle::Tab.space_width(), 2);
        assert_eq!(IndentStyle::Tab.to_string(), "tab");
    }

    #[test]
    fn output_format_parsing() {
        assert_eq!("XML".parse::<OutputFormat>().unwrap(), OutputFormat::Xml);
        assert_eq!("yml".parse::<OutputFormat>().unwrap(), OutputFormat::Yaml);
        assert_eq!("csv".parse::<OutputFormat>().unwrap(), OutputFormat::Csv);
        let err = "toml".parse::<OutputFormat>().unwrap_err();
        assert!(matches!(err, DomainError::UnsupportedFormat { .. }));
        assert_eq!(err.category().exit_code(), 2);
        for f in OutputFormat::ALL {
            assert_eq!(f.as_str().parse::<OutputFormat>().unwrap(), f);
        }
    }

    #[test]
    fn csv_policy_parsing() {
        for p in CsvFormulaPolicy::ALL {
            assert_eq!(p.as_str().parse::<CsvFormulaPolicy>().unwrap(), p);
        }
        assert!("strip".parse::<CsvFormulaPolicy>().is_err());
    }

    #[test]
    fn value_kinds() {
        let v: JsonValue = serde_json::json!({"a": [1, "x", true, null]});
        assert_eq!(ValueKind::of(&v), ValueKind::Object);
        let arr = &v["a"];
        assert_eq!(ValueKind::of(arr), ValueKind::Array);
        assert_eq!(ValueKind::of(&arr[0]), ValueKind::Number);
        assert_eq!(ValueKind::of(&arr[1]), ValueKind::String);
        assert_eq!(ValueKind::of(&arr[2]), ValueKind::Boolean);
        assert_eq!(ValueKind::of(&arr[3]), ValueKind::Null);
        assert_eq!(JsonDocument::new(v).kind(), ValueKind::Object);
    }

    #[test]
    fn error_categories_and_exit_codes_are_stable() {
        let cases: Vec<(DomainError, u8)> = vec![
            (DomainError::EmptyInput, 1),
            (
                DomainError::Parse {
                    line: 1,
                    column: 2,
                    message: "x".into(),
                },
                1,
            ),
            (
                DomainError::DuplicateKey {
                    key: "a".into(),
                    line: 1,
                    column: 1,
                },
                1,
            ),
            (
                DomainError::InvalidEncoding {
                    message: "x".into(),
                },
                1,
            ),
            (
                DomainError::UnsupportedFormat {
                    name: "toml".into(),
                },
                2,
            ),
            (
                DomainError::InvalidOption {
                    option: "o".into(),
                    value: "v".into(),
                    reason: "r".into(),
                },
                2,
            ),
            (
                DomainError::Io {
                    operation: IoOperation::Read,
                    path: None,
                    kind: std::io::ErrorKind::NotFound,
                    message: "m".into(),
                },
                3,
            ),
            (
                DomainError::OutputExists {
                    path: "out.json".into(),
                },
                3,
            ),
            (
                DomainError::UnsupportedConversion {
                    format: OutputFormat::Csv,
                    path: "$".into(),
                    reason: "r".into(),
                },
                4,
            ),
            (
                DomainError::InputTooLarge {
                    size: Some(10),
                    max: 5,
                },
                5,
            ),
            (
                DomainError::NestingTooDeep {
                    max: 3,
                    line: 1,
                    column: 4,
                },
                5,
            ),
        ];
        for (err, code) in cases {
            assert_eq!(err.category().exit_code(), code, "{err:?}");
            assert!(!err.to_string().is_empty());
        }
    }

    #[test]
    fn errors_carry_locations() {
        let e = DomainError::Parse {
            line: 3,
            column: 7,
            message: "expected value".into(),
        };
        assert_eq!(e.location(), Some((3, 7)));
        assert_eq!(
            e.to_string(),
            "invalid JSON at line 3, column 7: expected value"
        );
        assert_eq!(DomainError::EmptyInput.location(), None);
    }

    #[test]
    fn snippets_are_escaped_and_truncated() {
        assert_eq!(safe_snippet("a\nb"), "a\\nb");
        let long = "k".repeat(100);
        let s = safe_snippet(&long);
        assert_eq!(s.chars().count(), 65);
        assert!(s.ends_with('…'));
    }

    #[test]
    fn limits_validation() {
        assert!(Limits::new(1, 1).is_ok());
        assert!(Limits::new(0, 10).is_err());
        assert!(Limits::new(10, 0).is_err());
        assert!(Limits::new(10, Limits::MAX_SUPPORTED_DEPTH + 1).is_err());
        let l = Limits::new(10, 5).unwrap();
        assert!(l.check_size(10).is_ok());
        assert_eq!(
            l.check_size(11),
            Err(DomainError::InputTooLarge {
                size: Some(11),
                max: 10
            })
        );
        assert_eq!(human_bytes(64 * 1024 * 1024), "64 MiB");
        assert_eq!(human_bytes(512), "512 bytes");
    }

    /// Task 1013: the domain layer must not reach outward. This is a cheap,
    /// automated version of the manual dependency-rule review.
    #[test]
    fn domain_has_no_outward_imports() {
        let sources = [
            include_str!("mod.rs"),
            include_str!("entities.rs"),
            include_str!("serialize.rs"),
            include_str!("json_path.rs"),
            include_str!("convert/mod.rs"),
            include_str!("convert/xml.rs"),
            include_str!("convert/csv.rs"),
            include_str!("convert/yaml.rs"),
            include_str!("convert/jsonl.rs"),
            include_str!("jsonl.rs"),
            include_str!("repair.rs"),
            include_str!("patch.rs"),
            include_str!("redact.rs"),
            include_str!("generate/names.rs"),
            include_str!("generate/csharp.rs"),
            include_str!("generate/python.rs"),
            include_str!("generate/rust.rs"),
            include_str!("errors.rs"),
            include_str!("limits.rs"),
        ];
        let forbidden = [
            ["crate::", "application"].concat(),
            ["crate::", "infrastructure"].concat(),
            ["crate::", "composition"].concat(),
            ["use ", "iced"].concat(),
            ["use ", "clap"].concat(),
        ];
        for src in sources {
            for f in &forbidden {
                assert!(
                    !src.contains(f.as_str()),
                    "domain imports forbidden path {f}"
                );
            }
        }
    }
}
