//! v0.3.0 engine behavior through the public API (`AppContext::dispatch` and
//! friends): JSON Lines (Task 1128), repair (1129), patches (1130),
//! redaction (1131), CSV and YAML import (1132, 1133). Detailed rules are
//! unit-tested next to the code; these tests pin the contracts the front ends
//! rely on: outputs, error categories (CLI exit codes) and locations.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use jsonfmt_core::{
    AppContext, Command, CommandOutput, ConvertJson, ConvertOptions, CsvDelimiter,
    CsvImportOptions, DomainError, ErrorCategory, FormatOptions, ImportJson, ImportOptions,
    IndentStyle, InputFormat, JsonPathQuery, Limits, LinesAction, LinesJson, LinesReport,
    OutputFormat, PatchKind, RedactJson, RedactOptions, RepairJson, RepairKind,
};

fn ctx() -> AppContext {
    AppContext::new()
}

fn lines(input: &str, action: LinesAction) -> Result<CommandOutput, DomainError> {
    ctx().dispatch(Command::Lines(LinesJson {
        input: input.into(),
        action,
    }))
}

fn import(input: &str, from: InputFormat, options: ImportOptions) -> Result<String, DomainError> {
    ctx()
        .dispatch(Command::Import(ImportJson {
            input: input.into(),
            from,
            options,
            format: FormatOptions::default(),
        }))
        .map(|o| o.into_text().unwrap())
}

#[test]
fn json_lines_validate_minify_and_convert() {
    let input = "{\"a\": 1}\r\n[1, 2]\r\n\"x\"\r\n";
    assert_eq!(
        lines(input, LinesAction::Validate).unwrap(),
        CommandOutput::Lines(LinesReport { records: 3 })
    );
    assert_eq!(
        lines(input, LinesAction::Minify { sort_keys: false })
            .unwrap()
            .text(),
        Some("{\"a\":1}\n[1,2]\n\"x\"")
    );
    assert_eq!(
        import(input, InputFormat::JsonLines, ImportOptions::default()).unwrap(),
        "[\n  {\n    \"a\": 1\n  },\n  [\n    1,\n    2\n  ],\n  \"x\"\n]"
    );
    // A leading BOM is ignored like for JSON.
    assert!(lines("\u{FEFF}1\n", LinesAction::Validate).is_ok());
}

#[test]
fn json_lines_errors_point_at_the_record_and_produce_nothing() {
    let err = lines("1\n{\"a\": }\n3", LinesAction::Validate).unwrap_err();
    assert_eq!(err.category(), ErrorCategory::InvalidInput);
    assert_eq!(err.location().map(|(line, _)| line), Some(2));
    let err = lines("{\"k\":1,\"k\":2}", LinesAction::Validate).unwrap_err();
    assert!(matches!(err, DomainError::DuplicateKey { line: 1, .. }));
    let err = lines("1\n\n2", LinesAction::Minify { sort_keys: false }).unwrap_err();
    assert_eq!(err.location(), Some((2, 1)));
    // Whitespace or a lone line break is a blank record, not an empty dataset.
    for blank in [" \n", "\n", "\r\n", "\t"] {
        let err = lines(blank, LinesAction::Validate).unwrap_err();
        assert_eq!(err.location(), Some((1, 1)), "{blank:?}");
        assert_eq!(err.category(), ErrorCategory::InvalidInput);
    }
    // Limits apply to the whole input and to each record's depth.
    let limited = AppContext::with_limits(Limits::new(8, 2).unwrap());
    let err = limited
        .lines(&LinesJson {
            input: "1\n2\n3\n4\n5".into(),
            action: LinesAction::Validate,
        })
        .unwrap_err();
    assert_eq!(err.category(), ErrorCategory::Limit);
    let err = limited
        .lines(&LinesJson {
            input: "[[[1]]]".into(),
            action: LinesAction::Validate,
        })
        .unwrap_err();
    assert!(matches!(err, DomainError::NestingTooDeep { line: 1, .. }));
}

#[test]
fn json_lines_output_needs_an_array_and_an_empty_one_is_zero_records() {
    let convert = |input: &str| {
        ctx().convert(&ConvertJson {
            input: input.into(),
            target: OutputFormat::JsonLines,
            options: ConvertOptions::default(),
        })
    };
    assert_eq!(convert("[1, {\"a\": [2]}]").unwrap(), "1\n{\"a\":[2]}");
    for bad in ["{}", "1"] {
        assert_eq!(
            convert(bad).unwrap_err().category(),
            ErrorCategory::Conversion
        );
    }
    assert_eq!(convert("[]").unwrap(), "");
}

/// An empty dataset: empty input is zero records, which validates, minifies to empty
/// output and imports as an empty array (also with only a BOM); `[]` converts back to it.
#[test]
fn json_lines_empty_dataset_round_trips() {
    for empty in ["", "\u{FEFF}"] {
        assert_eq!(
            lines(empty, LinesAction::Validate).unwrap(),
            CommandOutput::Lines(LinesReport { records: 0 })
        );
        assert_eq!(
            lines(empty, LinesAction::Minify { sort_keys: true })
                .unwrap()
                .text(),
            Some("")
        );
        assert_eq!(
            import(empty, InputFormat::JsonLines, ImportOptions::default()).unwrap(),
            "[]"
        );
    }
    // Writing adds no newline to empty text, so the file stays empty and reads back.
    assert_eq!(jsonfmt_core::with_trailing_newline(""), "");
    // Plain JSON keeps rejecting empty input.
    assert_eq!(
        import("", InputFormat::Json, ImportOptions::default()),
        Err(DomainError::EmptyInput)
    );
}

#[test]
fn repair_reports_each_change_and_never_content() {
    let input = "{\n  // settings\n  name: 'secret-value',\n  list: [1, 2,],\n}";
    let report = ctx().repair(&RepairJson {
        input: input.into(),
    });
    let report = report.unwrap();
    assert_eq!(
        report.text,
        "{\n  \n  \"name\": \"secret-value\",\n  \"list\": [1, 2]\n}"
    );
    let found: Vec<(usize, usize, RepairKind)> = report
        .repairs
        .iter()
        .map(|r| (r.line, r.column, r.kind))
        .collect();
    assert_eq!(
        found,
        [
            (2, 3, RepairKind::Comment),
            (3, 3, RepairKind::UnquotedKey),
            (3, 9, RepairKind::SingleQuotedString),
            (4, 3, RepairKind::UnquotedKey),
            (4, 14, RepairKind::TrailingComma),
            (4, 16, RepairKind::TrailingComma),
        ]
    );
    for repair in &report.repairs {
        assert!(!repair.to_string().contains("secret"));
    }
    // Valid input: byte-identical, nothing reported.
    let valid = "{ \"a\" : 1 }\r\n";
    let same = ctx()
        .repair(&RepairJson {
            input: valid.into(),
        })
        .unwrap();
    assert_eq!(same.text, valid);
    assert!(same.repairs.is_empty());
}

#[test]
fn unrepairable_input_is_invalid_input_at_its_original_position() {
    for (input, line, column) in [
        // A comment is removed first, then `undefined` is still invalid.
        ("/* c */ {\"a\": undefined}", 1, 15),
        // Repairs do not fix missing commas.
        ("{a: 1 b: 2}", 1, 7),
    ] {
        let err = ctx()
            .repair(&RepairJson {
                input: input.into(),
            })
            .unwrap_err();
        assert_eq!(err.category(), ErrorCategory::InvalidInput, "{input}");
        assert_eq!(err.location(), Some((line, column)), "{input}: {err}");
    }
    // Duplicate keys stay errors after repairs.
    let err = ctx()
        .repair(&RepairJson {
            input: "{a: 1, 'a': 2}".into(),
        })
        .unwrap_err();
    assert!(matches!(err, DomainError::DuplicateKey { .. }), "{err}");
    assert_eq!(
        ctx().repair(&RepairJson { input: "  ".into() }),
        Err(DomainError::EmptyInput)
    );
}

#[test]
fn patches_apply_atomically_with_formatting() {
    let ctx = ctx();
    let doc = ctx.parse(r#"{"a":1,"b":[1,2]}"#).unwrap();
    let ops = ctx
        .parse(r#"[{"op":"replace","path":"/a","value":2},{"op":"add","path":"/b/-","value":3}]"#)
        .unwrap();
    let format = FormatOptions {
        indent: IndentStyle::Spaces(4),
        sort_keys: false,
    };
    assert_eq!(
        ctx.patch(&doc, &ops, PatchKind::Json, &format).unwrap(),
        "{\n    \"a\": 2,\n    \"b\": [\n        1,\n        2,\n        3\n    ]\n}"
    );
    let merge = ctx.parse(r#"{"a":null,"c":{"d":1}}"#).unwrap();
    assert_eq!(
        ctx.patch(&doc, &merge, PatchKind::Merge, &FormatOptions::default())
            .unwrap(),
        "{\n  \"b\": [\n    1,\n    2\n  ],\n  \"c\": {\n    \"d\": 1\n  }\n}"
    );
    let failing = ctx
        .parse(r#"[{"op":"remove","path":"/a"},{"op":"test","path":"/b/0","value":9}]"#)
        .unwrap();
    let err = ctx
        .patch(&doc, &failing, PatchKind::Json, &format)
        .unwrap_err();
    assert_eq!(err.category(), ErrorCategory::InvalidInput);
    assert_eq!(
        err.to_string(),
        "cannot apply patch: operation 1 (\"/b/0\"): test failed: the value differs"
    );
}

#[test]
fn redaction_counts_distinct_locations() {
    let report = ctx()
        .redact(&RedactJson {
            input:
                r#"{"user":{"Token":"t1","name":"n"},"tokens":[{"token":"t2"}],"api":{"key":"k"}}"#
                    .into(),
            options: RedactOptions {
                keys: vec!["token".into()],
                paths: vec![JsonPathQuery::parse("$.api.key").unwrap()],
                replacement: "***".into(),
                ..RedactOptions::default()
            },
        })
        .unwrap();
    assert_eq!(report.redacted, 3);
    for secret in ["t1", "t2", "\"k\""] {
        assert!(!report.text.contains(secret), "{secret}");
    }
    assert!(report.text.contains("\"name\": \"n\""));
    let err = ctx()
        .redact(&RedactJson {
            input: "{}".into(),
            options: RedactOptions::default(),
        })
        .unwrap_err();
    assert_eq!(err.category(), ErrorCategory::Usage);
}

#[test]
fn csv_import_rules_and_errors() {
    let options = ImportOptions {
        csv: CsvImportOptions {
            no_header: false,
            infer_types: true,
            delimiter: CsvDelimiter::Semicolon,
        },
    };
    assert_eq!(
        import("id;ok\n1;true\n", InputFormat::Csv, options).unwrap(),
        "[\n  {\n    \"id\": 1,\n    \"ok\": true\n  }\n]"
    );
    let err = import("a,b\n1\n", InputFormat::Csv, ImportOptions::default()).unwrap_err();
    assert_eq!(err.category(), ErrorCategory::InvalidInput);
    assert_eq!(err.location(), Some((2, 1)));
    assert_eq!(
        import("\u{FEFF}\r\n", InputFormat::Csv, ImportOptions::default()),
        Err(DomainError::EmptyInput)
    );
}

#[test]
fn yaml_import_rules_and_errors() {
    assert_eq!(
        import(
            "a: [1, two]\nb: {c: ~}\n",
            InputFormat::Yaml,
            ImportOptions::default()
        )
        .unwrap(),
        "{\n  \"a\": [\n    1,\n    \"two\"\n  ],\n  \"b\": {\n    \"c\": null\n  }\n}"
    );
    let err = import("a: .nan\n", InputFormat::Yaml, ImportOptions::default()).unwrap_err();
    assert_eq!(err.category(), ErrorCategory::InvalidInput);
    assert_eq!(err.location(), Some((1, 4)));
    let limited = AppContext::with_limits(Limits::new(64, 2).unwrap());
    let err = limited
        .import(&ImportJson {
            input: "a: [[1]]".into(),
            from: InputFormat::Yaml,
            options: ImportOptions::default(),
            format: FormatOptions::default(),
        })
        .unwrap_err();
    assert_eq!(err.category(), ErrorCategory::Limit);
}

#[test]
fn every_input_format_is_supported() {
    assert_eq!(ctx().supported_sources(), InputFormat::ALL.to_vec());
    // A context without importers reports CSV as unavailable, as a usage error.
    let bare = AppContext::from_parts(
        Box::new(jsonfmt_core::infrastructure::SerdeJsonParser),
        Box::new(jsonfmt_core::infrastructure::JsonWriter),
        Vec::new(),
        Limits::default(),
    );
    assert_eq!(
        bare.supported_sources(),
        [InputFormat::Json, InputFormat::JsonLines]
    );
    let err = bare
        .import(&ImportJson {
            input: "a\n1".into(),
            from: InputFormat::Csv,
            options: ImportOptions::default(),
            format: FormatOptions::default(),
        })
        .unwrap_err();
    assert_eq!(err.category(), ErrorCategory::Usage);
}
