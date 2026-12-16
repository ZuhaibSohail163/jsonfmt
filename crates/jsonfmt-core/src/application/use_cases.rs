//! Use cases, one per command. Every use case follows the same checklist:
//! validate the input, parse through the parser port, execute through the
//! serializer/converter ports, return a typed result. Handlers never panic
//! on user input.

use super::commands::{
    CommandOutput, ConvertJson, FormatJson, ImportJson, LinesAction, LinesJson, MinifyJson,
    QueryJson, RedactJson, RepairJson, ValidateJson,
};
use super::ports::{FormatConverter, FormatImporter, JsonParser, JsonSerializer};
use crate::domain::diff::{diff_values, render as render_diff};
use crate::domain::query::run_query;
use crate::domain::{
    DiffOptions, DiffReport, DomainError, ErrorCategory, FormatOptions, ImportOptions, InputFormat,
    JsonDocument, JsonValue, Limits, LinesReport, PatchKind, QueryReport, RedactReport,
    RepairReport, ValidationReport, is_json_blank, jsonl, patch, redact, repair,
};

pub(crate) fn parse_checked(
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
pub(crate) fn handle_format_json(
    cmd: &FormatJson,
    parser: &dyn JsonParser,
    serializer: &dyn JsonSerializer,
    limits: &Limits,
) -> Result<String, DomainError> {
    let doc = parse_checked(&cmd.input, parser, limits)?;
    Ok(serializer.pretty(doc.value(), &cmd.options))
}

/// Task 1016: validate, parse, serialize compact.
pub(crate) fn handle_minify_json(
    cmd: &MinifyJson,
    parser: &dyn JsonParser,
    serializer: &dyn JsonSerializer,
    limits: &Limits,
) -> Result<String, DomainError> {
    let doc = parse_checked(&cmd.input, parser, limits)?;
    Ok(serializer.compact(doc.value(), cmd.sort_keys))
}

/// Task 1017: succeeds for every valid top-level JSON value.
pub(crate) fn handle_validate_json(
    cmd: &ValidateJson,
    parser: &dyn JsonParser,
    limits: &Limits,
) -> Result<ValidationReport, DomainError> {
    let doc = parse_checked(&cmd.input, parser, limits)?;
    Ok(ValidationReport { kind: doc.kind() })
}

/// Task 1018: picks the converter registered for `cmd.target`.
pub(crate) fn handle_convert_json(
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

/// Task 1060: structural comparison of two parsed documents, rendered.
pub(crate) fn handle_compare(
    left: &JsonDocument,
    right: &JsonDocument,
    options: &DiffOptions,
) -> DiffReport {
    render_diff(&diff_values(left.value(), right.value()), options)
}

/// A query can select the same data repeatedly (`$..*`), so its rendered
/// result is bounded separately from the input: four times the input limit.
pub(crate) const QUERY_OUTPUT_FACTOR: u64 = 4;

/// Task 1059: parse, evaluate the (already validated) JSONPath query, render.
pub(crate) fn handle_query_json(
    cmd: &QueryJson,
    parser: &dyn JsonParser,
    limits: &Limits,
) -> Result<QueryReport, DomainError> {
    let doc = parse_checked(&cmd.input, parser, limits)?;
    run_query(
        &cmd.query,
        doc.value(),
        &cmd.options,
        limits.max_input_bytes.saturating_mul(QUERY_OUTPUT_FACTOR),
    )
}

/// Size check, BOM removal and blank check shared by every reader.
fn prepare<'a>(input: &'a str, limits: &Limits) -> Result<&'a str, DomainError> {
    limits.check_size(input.len() as u64)?;
    let text = input.strip_prefix('\u{FEFF}').unwrap_or(input);
    if is_json_blank(text) {
        return Err(DomainError::EmptyInput);
    }
    Ok(text)
}

/// Task 1128: parses every JSON Lines record (docs/SPEC.md §4.14). The first
/// failing record fails the whole input, so there is never partial output. Empty input
/// (after an optional BOM) is a dataset of zero records, so the blank-input check of
/// [`prepare`] does not apply; whitespace-only input is a blank record (`jsonl::records`).
pub(crate) fn parse_lines(
    input: &str,
    parser: &dyn JsonParser,
    limits: &Limits,
) -> Result<Vec<JsonValue>, DomainError> {
    limits.check_size(input.len() as u64)?;
    let text = input.strip_prefix('\u{FEFF}').unwrap_or(input);
    jsonl::records(text)?
        .iter()
        .map(|record| {
            parser
                .parse(record.text, limits)
                .map(JsonDocument::into_value)
                .map_err(|e| jsonl::locate(e, record))
        })
        .collect()
}

/// Task 1128: validates or minifies JSON Lines record by record.
pub(crate) fn handle_lines(
    cmd: &LinesJson,
    parser: &dyn JsonParser,
    serializer: &dyn JsonSerializer,
    limits: &Limits,
) -> Result<CommandOutput, DomainError> {
    let values = parse_lines(&cmd.input, parser, limits)?;
    Ok(match cmd.action {
        LinesAction::Validate => CommandOutput::Lines(LinesReport {
            records: values.len(),
        }),
        LinesAction::Minify { sort_keys } => CommandOutput::Text(
            values
                .iter()
                .map(|v| serializer.compact(v, sort_keys))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
    })
}

/// Tasks 1128, 1132, 1133: reads `input` in format `from` into a value.
pub(crate) fn import_value(
    input: &str,
    from: InputFormat,
    options: &ImportOptions,
    parser: &dyn JsonParser,
    importers: &[Box<dyn FormatImporter>],
    limits: &Limits,
) -> Result<JsonValue, DomainError> {
    match from {
        InputFormat::Json => parse_checked(input, parser, limits).map(JsonDocument::into_value),
        InputFormat::JsonLines => parse_lines(input, parser, limits).map(JsonValue::Array),
        other => {
            let importer = importers
                .iter()
                .find(|i| i.source() == other)
                .ok_or_else(|| DomainError::InvalidOption {
                    option: "from".into(),
                    value: other.as_str().into(),
                    reason: "this input format is not available in this build".into(),
                })?;
            let text = prepare(input, limits)?;
            importer.import(text, options, limits)
        }
    }
}

/// ADR 0017: imports and writes pretty JSON.
pub(crate) fn handle_import(
    cmd: &ImportJson,
    parser: &dyn JsonParser,
    serializer: &dyn JsonSerializer,
    importers: &[Box<dyn FormatImporter>],
    limits: &Limits,
) -> Result<String, DomainError> {
    let value = import_value(
        &cmd.input,
        cmd.from,
        &cmd.options,
        parser,
        importers,
        limits,
    )?;
    Ok(serializer.pretty(&value, &cmd.format))
}

/// Task 1129: valid input is returned byte-identical; otherwise the
/// conservative rewrite must satisfy the strict parser, or its error is
/// reported at the matching position of the original input.
pub(crate) fn handle_repair(
    cmd: &RepairJson,
    parser: &dyn JsonParser,
    limits: &Limits,
) -> Result<RepairReport, DomainError> {
    let original = match parse_checked(&cmd.input, parser, limits) {
        Ok(_) => {
            return Ok(RepairReport {
                text: cmd.input.clone(),
                repairs: Vec::new(),
            });
        }
        Err(e)
            if e.category() != ErrorCategory::InvalidInput
                || matches!(
                    e,
                    DomainError::EmptyInput | DomainError::InvalidEncoding { .. }
                ) =>
        {
            return Err(e);
        }
        Err(e) => e,
    };
    let rewrite = repair::rewrite(&cmd.input)?;
    if rewrite.repairs.is_empty() {
        return Err(original);
    }
    match parser.parse(&rewrite.text, limits) {
        Ok(_) => Ok(RepairReport {
            text: rewrite.text,
            repairs: rewrite.repairs,
        }),
        Err(e) => Err(rewrite.locate(&cmd.input, e)),
    }
}

/// Task 1131: parses, replaces the matched locations, writes pretty JSON.
pub(crate) fn handle_redact(
    cmd: &RedactJson,
    parser: &dyn JsonParser,
    serializer: &dyn JsonSerializer,
    limits: &Limits,
) -> Result<RedactReport, DomainError> {
    let mut value = parse_checked(&cmd.input, parser, limits)?.into_value();
    let redacted = redact::redact(&mut value, &cmd.options)?;
    Ok(RedactReport {
        text: serializer.pretty(&value, &cmd.options.format),
        redacted,
    })
}

/// Task 1130: applies a JSON Patch or Merge Patch to parsed documents.
pub(crate) fn handle_patch(
    doc: &JsonDocument,
    patch_doc: &JsonDocument,
    kind: PatchKind,
    format: &FormatOptions,
    serializer: &dyn JsonSerializer,
    limits: &Limits,
) -> Result<String, DomainError> {
    let result = patch::apply(doc.value(), patch_doc.value(), kind, limits.max_depth)?;
    Ok(serializer.pretty(&result, format))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::fakes::{FakeConverter, FakeJsonParser, FakeSerializer};
    use crate::domain::{ConvertOptions, FormatOptions, JsonValue, OutputFormat, ValueKind};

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

    // --- query ----------------------------------------------------------

    fn query_cmd(input: &str, query: &str) -> QueryJson {
        QueryJson {
            input: input.into(),
            query: crate::domain::JsonPathQuery::parse(query).unwrap(),
            options: crate::domain::QueryOptions::default(),
        }
    }

    #[test]
    fn query_evaluates_the_parsed_document() {
        let parser = FakeJsonParser::returning(Ok(doc(r#"{"a":[1,2]}"#)));
        let report =
            handle_query_json(&query_cmd("ignored", "$.a[*]"), &parser, &limits()).unwrap();
        assert_eq!(report.matches, 2);
        assert_eq!(report.text, "[\n  1,\n  2\n]");
        assert_eq!(parser.calls(), vec!["ignored".to_string()]);
    }

    #[test]
    fn query_propagates_input_errors_and_bounds_output() {
        let bad = FakeJsonParser::returning(Err(parse_error()));
        assert_eq!(
            handle_query_json(&query_cmd("x", "$"), &bad, &limits()),
            Err(parse_error())
        );
        let ok = FakeJsonParser::returning(Ok(doc("1")));
        assert_eq!(
            handle_query_json(&query_cmd(" ", "$"), &ok, &limits()),
            Err(DomainError::EmptyInput)
        );
        // Output is limited to QUERY_OUTPUT_FACTOR × the input limit.
        let big = FakeJsonParser::returning(Ok(doc(&format!("[\"{}\"]", "x".repeat(100)))));
        let tiny = Limits::new(10, 10).unwrap();
        let err = handle_query_json(&query_cmd("[1]", "$"), &big, &tiny).unwrap_err();
        assert!(matches!(err, DomainError::QueryLimit { .. }), "{err}");
    }
}
