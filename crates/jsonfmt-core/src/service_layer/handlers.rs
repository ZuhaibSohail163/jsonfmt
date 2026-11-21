//! Command handlers. Every handler follows the same checklist:
//! validate the input, parse through the parser port, execute through the
//! serializer/converter ports, return a typed result. Handlers never panic
//! on user input.

use crate::domain::{
    ConvertJson, DomainError, FormatJson, JsonDocument, Limits, MinifyJson, ValidateJson,
    ValidationReport,
};
use crate::ports::{FormatConverter, JsonParser, JsonSerializer};

fn is_json_blank(input: &str) -> bool {
    input
        .bytes()
        .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r'))
}

fn parse_checked(
    input: &str,
    parser: &dyn JsonParser,
    limits: &Limits,
) -> Result<JsonDocument, DomainError> {
    limits.check_size(input.len() as u64)?;
    let without_bom = input.strip_prefix('\u{FEFF}').unwrap_or(input);
    if is_json_blank(without_bom) {
        return Err(DomainError::EmptyInput);
    }
    parser.parse(input, limits)
}

/// Task 1015: validate, parse, serialize pretty.
pub fn handle_format_json(
    cmd: &FormatJson,
    parser: &dyn JsonParser,
    serializer: &dyn JsonSerializer,
    limits: &Limits,
) -> Result<String, DomainError> {
    let doc = parse_checked(&cmd.input, parser, limits)?;
    Ok(serializer.pretty(doc.value(), &cmd.options))
}

/// Task 1016: validate, parse, serialize compact.
pub fn handle_minify_json(
    cmd: &MinifyJson,
    parser: &dyn JsonParser,
    serializer: &dyn JsonSerializer,
    limits: &Limits,
) -> Result<String, DomainError> {
    let doc = parse_checked(&cmd.input, parser, limits)?;
    Ok(serializer.compact(doc.value(), cmd.sort_keys))
}

/// Task 1017: succeeds for every valid top-level JSON value.
pub fn handle_validate_json(
    cmd: &ValidateJson,
    parser: &dyn JsonParser,
    limits: &Limits,
) -> Result<ValidationReport, DomainError> {
    let doc = parse_checked(&cmd.input, parser, limits)?;
    Ok(ValidationReport { kind: doc.kind() })
}

/// Task 1018: picks the converter registered for `cmd.target`.
pub fn handle_convert_json(
    cmd: &ConvertJson,
    parser: &dyn JsonParser,
    converters: &[Box<dyn FormatConverter>],
    limits: &Limits,
) -> Result<String, DomainError> {
    let converter = converters
        .iter()
        .find(|c| c.target() == cmd.target)
        .ok_or_else(|| DomainError::UnsupportedFormat {
            name: cmd.target.as_str().to_string(),
        })?;
    let doc = parse_checked(&cmd.input, parser, limits)?;
    converter.convert(doc.value(), &cmd.options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ConvertOptions, FormatOptions, JsonValue, OutputFormat, ValueKind};
    use crate::service_layer::fakes::{FakeConverter, FakeJsonParser, FakeSerializer};

    fn doc(s: &str) -> JsonDocument {
        JsonDocument::new(serde_json::from_str::<JsonValue>(s).unwrap())
    }

    fn parse_error() -> DomainError {
        DomainError::Parse {
            line: 1,
            column: 2,
            message: "boom".into(),
        }
    }

    fn fmt_cmd(input: &str) -> FormatJson {
        FormatJson {
            input: input.into(),
            options: FormatOptions::default(),
        }
    }

    fn limits() -> Limits {
        Limits::default()
    }

    // --- format ---------------------------------------------------------

    #[test]
    fn format_happy_path_passes_value_and_options_through() {
        let parser = FakeJsonParser::returning(Ok(doc("[1]")));
        let ser = FakeSerializer::new("PRETTY", "COMPACT");
        let out = handle_format_json(&fmt_cmd("[1]"), &parser, &ser, &limits()).unwrap();
        assert_eq!(out, "PRETTY");
        assert_eq!(parser.calls(), vec!["[1]".to_string()]);
        assert_eq!(
            ser.pretty_calls(),
            vec![("[1]".to_string(), FormatOptions::default())]
        );
    }

    #[test]
    fn format_empty_input_never_reaches_parser() {
        let parser = FakeJsonParser::returning(Ok(doc("1")));
        let ser = FakeSerializer::new("P", "C");
        for input in ["", "  \n\t", "\u{FEFF}"] {
            let err = handle_format_json(&fmt_cmd(input), &parser, &ser, &limits());
            assert_eq!(err, Err(DomainError::EmptyInput));
        }
        assert!(parser.calls().is_empty());
        assert!(ser.pretty_calls().is_empty());
    }

    #[test]
    fn format_propagates_parse_errors() {
        let parser = FakeJsonParser::returning(Err(parse_error()));
        let ser = FakeSerializer::new("P", "C");
        let err = handle_format_json(&fmt_cmd("{"), &parser, &ser, &limits());
        assert_eq!(err, Err(parse_error()));
        assert!(ser.pretty_calls().is_empty());
    }

    #[test]
    fn format_rejects_oversized_input_before_parsing() {
        let parser = FakeJsonParser::returning(Ok(doc("1")));
        let ser = FakeSerializer::new("P", "C");
        let small = Limits::new(3, 10).unwrap();
        let err = handle_format_json(&fmt_cmd("[1,2]"), &parser, &ser, &small);
        assert_eq!(
            err,
            Err(DomainError::InputTooLarge {
                size: Some(5),
                max: 3
            })
        );
        assert!(parser.calls().is_empty());
    }

    // --- minify ---------------------------------------------------------

    #[test]
    fn minify_happy_path_and_sort_flag() {
        let parser = FakeJsonParser::returning(Ok(doc("{}")));
        let ser = FakeSerializer::new("P", "C");
        let cmd = MinifyJson {
            input: "{ }".into(),
            sort_keys: true,
        };
        assert_eq!(
            handle_minify_json(&cmd, &parser, &ser, &limits()).unwrap(),
            "C"
        );
        assert_eq!(ser.compact_calls(), vec![("{}".to_string(), true)]);
    }

    #[test]
    fn minify_empty_and_errors() {
        let ser = FakeSerializer::new("P", "C");
        let ok_parser = FakeJsonParser::returning(Ok(doc("1")));
        let cmd = MinifyJson {
            input: " ".into(),
            sort_keys: false,
        };
        assert_eq!(
            handle_minify_json(&cmd, &ok_parser, &ser, &limits()),
            Err(DomainError::EmptyInput)
        );
        let bad = FakeJsonParser::returning(Err(parse_error()));
        let cmd = MinifyJson {
            input: "x".into(),
            sort_keys: false,
        };
        assert_eq!(
            handle_minify_json(&cmd, &bad, &ser, &limits()),
            Err(parse_error())
        );
        assert!(ser.compact_calls().is_empty());
    }

    // --- validate -------------------------------------------------------

    #[test]
    fn validate_reports_kind() {
        for (s, kind) in [
            ("{}", ValueKind::Object),
            ("[]", ValueKind::Array),
            ("null", ValueKind::Null),
        ] {
            let parser = FakeJsonParser::returning(Ok(doc(s)));
            let report =
                handle_validate_json(&ValidateJson { input: s.into() }, &parser, &limits());
            assert_eq!(report, Ok(ValidationReport { kind }));
        }
    }

    #[test]
    fn validate_empty_and_errors() {
        let parser = FakeJsonParser::returning(Err(parse_error()));
        assert_eq!(
            handle_validate_json(
                &ValidateJson {
                    input: String::new()
                },
                &parser,
                &limits()
            ),
            Err(DomainError::EmptyInput)
        );
        assert_eq!(
            handle_validate_json(&ValidateJson { input: "x".into() }, &parser, &limits()),
            Err(parse_error())
        );
    }

    // --- convert --------------------------------------------------------

    fn convert_cmd(input: &str, target: OutputFormat) -> ConvertJson {
        ConvertJson {
            input: input.into(),
            target,
            options: ConvertOptions::default(),
        }
    }

    #[test]
    fn convert_dispatches_to_matching_converter() {
        let parser = FakeJsonParser::returning(Ok(doc("[]")));
        let xml = FakeConverter::new(OutputFormat::Xml, Ok("XML".into()));
        let csv = FakeConverter::new(OutputFormat::Csv, Ok("CSV".into()));
        let csv_calls = csv.calls_handle();
        let xml_calls = xml.calls_handle();
        let converters: Vec<Box<dyn FormatConverter>> = vec![Box::new(xml), Box::new(csv)];
        let out = handle_convert_json(
            &convert_cmd("[]", OutputFormat::Csv),
            &parser,
            &converters,
            &limits(),
        );
        assert_eq!(out.unwrap(), "CSV");
        assert_eq!(csv_calls.lock().unwrap().len(), 1);
        assert!(xml_calls.lock().unwrap().is_empty());
    }

    #[test]
    fn convert_unregistered_target_is_unsupported_format() {
        let parser = FakeJsonParser::returning(Ok(doc("[]")));
        let converters: Vec<Box<dyn FormatConverter>> = vec![Box::new(FakeConverter::new(
            OutputFormat::Xml,
            Ok("X".into()),
        ))];
        let err = handle_convert_json(
            &convert_cmd("[]", OutputFormat::Yaml),
            &parser,
            &converters,
            &limits(),
        );
        assert_eq!(
            err,
            Err(DomainError::UnsupportedFormat {
                name: "yaml".into()
            })
        );
        assert!(parser.calls().is_empty());
    }

    #[test]
    fn convert_propagates_parse_and_conversion_errors() {
        let conv_err = DomainError::UnsupportedConversion {
            format: OutputFormat::Csv,
            path: "$".into(),
            reason: "nope".into(),
        };
        let converters: Vec<Box<dyn FormatConverter>> = vec![Box::new(FakeConverter::new(
            OutputFormat::Csv,
            Err(conv_err.clone()),
        ))];
        let ok_parser = FakeJsonParser::returning(Ok(doc("1")));
        let run = |input: &str, parser: &FakeJsonParser| {
            handle_convert_json(
                &convert_cmd(input, OutputFormat::Csv),
                parser,
                &converters,
                &limits(),
            )
        };
        assert_eq!(run("1", &ok_parser), Err(conv_err));
        let bad_parser = FakeJsonParser::returning(Err(parse_error()));
        assert_eq!(run("x", &bad_parser), Err(parse_error()));
        assert_eq!(run("", &ok_parser), Err(DomainError::EmptyInput));
    }
}
