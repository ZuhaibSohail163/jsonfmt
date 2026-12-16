//! End-to-end tests through the real `AppContext` with real adapters
//! (Task 1029), plus golden outputs that lock the documented conversion
//! semantics (Task 1067). Regenerate goldens with `UPDATE_GOLDEN=1` and
//! review the diff.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

mod common;

use common::*;
use jsonfmt_core::{
    AppContext, Command, CommandOutput, ConvertJson, ConvertOptions, CsvFormulaPolicy, DomainError,
    ErrorCategory, FormatJson, FormatOptions, IndentStyle, JsonValue, MinifyJson, OutputFormat,
    ValidateJson, ValueKind,
};

fn ctx() -> AppContext {
    AppContext::new()
}

fn format(input: &str, indent: IndentStyle, sort_keys: bool) -> Result<String, DomainError> {
    ctx().format(&FormatJson {
        input: input.into(),
        options: FormatOptions { indent, sort_keys },
    })
}

fn minify(input: &str) -> Result<String, DomainError> {
    ctx().minify(&MinifyJson {
        input: input.into(),
        sort_keys: false,
    })
}

fn convert(input: &str, target: OutputFormat) -> Result<String, DomainError> {
    ctx().convert(&ConvertJson {
        input: input.into(),
        target,
        options: ConvertOptions::default(),
    })
}

fn parse(s: &str) -> JsonValue {
    serde_json::from_str(s).unwrap()
}

fn check_golden(name: &str, actual: &str) {
    let path = fixtures_dir().join("expected").join(name);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|_| panic!("missing golden {name}; run with UPDATE_GOLDEN=1"));
    assert_eq!(actual, expected, "golden mismatch for {name}");
}

#[test]
fn golden_outputs_for_every_valid_fixture() {
    for name in valid_fixture_names() {
        let stem = name.trim_end_matches(".json");
        let input = read_fixture(&format!("valid/{name}"));
        check_golden(
            &format!("{stem}.pretty.json"),
            &format(&input, IndentStyle::Spaces(2), false).unwrap(),
        );
        check_golden(
            &format!("{stem}.sorted4.json"),
            &format(&input, IndentStyle::Spaces(4), true).unwrap(),
        );
        check_golden(&format!("{stem}.min.json"), &minify(&input).unwrap());
        if let Ok(xml) = convert(&input, OutputFormat::Xml) {
            check_golden(&format!("{stem}.xml"), &xml);
        }
        check_golden(
            &format!("{stem}.yaml"),
            &convert(&input, OutputFormat::Yaml).unwrap(),
        );
        if let Ok(csv) = convert(&input, OutputFormat::Csv) {
            check_golden(&format!("{stem}.csv"), &csv);
        }
        // Type generation accepts every valid document (Task 1058).
        check_golden(
            &format!("{stem}.ts"),
            &convert(&input, OutputFormat::TypeScript).unwrap(),
        );
        check_golden(
            &format!("{stem}.schema.json"),
            &convert(&input, OutputFormat::JsonSchema).unwrap(),
        );
        // v0.3.0: C#, Python and Rust generation accepts every valid document
        // (Tasks 1134–1136); JSON Lines needs a non-empty top-level array
        // (Task 1128).
        for (target, extension) in [
            (OutputFormat::CSharp, "cs"),
            (OutputFormat::Python, "py"),
            (OutputFormat::Rust, "rs"),
        ] {
            check_golden(
                &format!("{stem}.{extension}"),
                &convert(&input, target).unwrap(),
            );
        }
        if let Ok(lines) = convert(&input, OutputFormat::JsonLines) {
            check_golden(&format!("{stem}.jsonl"), &lines);
        }
    }
}

#[test]
fn format_and_minify_preserve_values_exactly() {
    for name in valid_fixture_names() {
        let input = read_fixture(&format!("valid/{name}"));
        let original = parse(&input);
        for indent in [
            IndentStyle::Spaces(2),
            IndentStyle::Spaces(4),
            IndentStyle::Tab,
        ] {
            let pretty = format(&input, indent, false).unwrap();
            assert_eq!(parse(&pretty), original, "{name} pretty {indent}");
            // Idempotent.
            assert_eq!(format(&pretty, indent, false).unwrap(), pretty, "{name}");
        }
        let min = minify(&input).unwrap();
        assert_eq!(parse(&min), original, "{name} minify");
        assert!(
            !min.contains('\n'),
            "{name}: minified output has no newlines"
        );
        assert_eq!(minify(&min).unwrap(), min, "{name}: minify idempotent");
        assert_eq!(
            minify(&format(&input, IndentStyle::Tab, false).unwrap()).unwrap(),
            min
        );
    }
}

#[test]
fn validate_accepts_every_top_level_kind() {
    let cases = [
        ("{}", ValueKind::Object),
        ("[]", ValueKind::Array),
        ("\"s\"", ValueKind::String),
        ("-1.5e3", ValueKind::Number),
        ("true", ValueKind::Boolean),
        ("null", ValueKind::Null),
    ];
    for (input, kind) in cases {
        let out = ctx()
            .dispatch(Command::Validate(ValidateJson {
                input: input.into(),
            }))
            .unwrap();
        match out {
            CommandOutput::Valid(r) => assert_eq!(r.kind, kind),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn every_invalid_fixture_fails_with_a_typed_error() {
    let dir = fixtures_dir().join("invalid");
    let mut count = 0;
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let bytes = std::fs::read(&path).unwrap();
        let result = jsonfmt_core::infrastructure::fs::decode_input(bytes)
            .and_then(|text| ctx().validate(&ValidateJson { input: text }));
        let err = result.expect_err(&path.display().to_string());
        assert_eq!(
            err.category(),
            ErrorCategory::InvalidInput,
            "{}: {err}",
            path.display()
        );
        assert_eq!(err.category().exit_code(), 1);
        count += 1;
    }
    assert!(count >= 12);
}

#[test]
fn diagnostics_have_usable_locations() {
    let err = ctx()
        .validate(&ValidateJson {
            input: read_fixture("invalid/duplicate_key.json"),
        })
        .unwrap_err();
    assert!(
        matches!(err, DomainError::DuplicateKey { ref key, line: 3, .. } if key == "id"),
        "{err:?}"
    );

    let err = ctx()
        .validate(&ValidateJson {
            input: read_fixture("invalid/trailing_comma.json"),
        })
        .unwrap_err();
    assert_eq!(err.location(), Some((1, 17)), "{err}");
}

#[test]
fn xml_output_is_well_formed_for_all_fixtures() {
    for name in valid_fixture_names() {
        let input = read_fixture(&format!("valid/{name}"));
        let xml = match convert(&input, OutputFormat::Xml) {
            Ok(xml) => xml,
            Err(e) => {
                // unicode.json holds U+0007, which XML 1.0 cannot represent.
                assert_eq!(name, "unicode.json", "{e}");
                assert_eq!(e.category(), ErrorCategory::Conversion);
                continue;
            }
        };
        assert_well_formed_xml(&xml);
        assert_eq!(
            convert(&input, OutputFormat::Xml).unwrap(),
            xml,
            "repeatable"
        );
    }
}

#[test]
fn yaml_output_round_trips() {
    for name in valid_fixture_names() {
        let input = read_fixture(&format!("valid/{name}"));
        let yaml = convert(&input, OutputFormat::Yaml).unwrap();
        let back: JsonValue = serde_yaml_ng::from_str(&yaml)
            .unwrap_or_else(|e| panic!("{name}: YAML does not parse: {e}\n{yaml}"));
        let original = parse(&input);
        // `numbers.json` contains values (u64 overflow, 1e400) that YAML
        // parsers turn into floats or infinity; that loss is documented.
        if name != "numbers.json" {
            assert!(semantically_equal(&original, &back), "{name}\n{yaml}");
        }
    }
}

#[test]
fn yaml_keeps_ambiguous_strings_as_strings() {
    let input = r##"{"no":"no","on":"on","null":"null","num":"1e3","tilde":"~","date":"2001-12-14","colon":"a: b","hash":"# x"}"##;
    let yaml = convert(input, OutputFormat::Yaml).unwrap();
    let back: JsonValue = serde_yaml_ng::from_str(&yaml).unwrap();
    assert_eq!(back, parse(input), "{yaml}");
}

#[test]
fn csv_output_parses_back_with_a_real_csv_reader() {
    let input = read_fixture("valid/people.json");
    let out = convert(&input, OutputFormat::Csv).unwrap();
    let mut reader = csv::ReaderBuilder::new().from_reader(out.as_bytes());
    let headers: Vec<String> = reader.headers().unwrap().iter().map(String::from).collect();
    assert_eq!(headers, ["id", "name", "email", "active", "score", "notes"]);
    let rows: Vec<Vec<String>> = reader
        .records()
        .map(|r| r.unwrap().iter().map(String::from).collect())
        .collect();
    assert_eq!(
        rows[0],
        ["1", "Ada Lovelace", "ada@example.com", "true", "98.50", ""]
    );
    assert_eq!(
        rows[1],
        [
            "2",
            "Grace \"Amazing\" Hopper",
            "",
            "false",
            "",
            "line1\nline2"
        ]
    );
    assert_eq!(
        rows[2][1], "'=HYPERLINK(\"http://evil.example\")",
        "formula escaped by default"
    );
    assert_eq!(rows[2][4], "-5", "numbers are never escaped");
}

#[test]
fn csv_formula_policies_end_to_end() {
    let input = read_fixture("valid/people.json");
    let run = |policy| {
        ctx().convert(&ConvertJson {
            input: input.clone(),
            target: OutputFormat::Csv,
            options: ConvertOptions {
                csv_formula_policy: policy,
                ..Default::default()
            },
        })
    };
    assert!(
        run(CsvFormulaPolicy::Off)
            .unwrap()
            .contains("\"=HYPERLINK(")
    );
    let err = run(CsvFormulaPolicy::Reject).unwrap_err();
    assert_eq!(err.category(), ErrorCategory::Conversion);
    assert!(err.to_string().contains("$[2].name"), "{err}");
}

#[test]
fn unsupported_shapes_are_conversion_errors() {
    for (input, target) in [
        ("42", OutputFormat::Csv),
        (r#"[{"a":[1]}]"#, OutputFormat::Csv),
        (r#""\u0000""#, OutputFormat::Xml),
    ] {
        let err = convert(input, target).unwrap_err();
        assert_eq!(err.category(), ErrorCategory::Conversion, "{input}: {err}");
        assert_eq!(err.category().exit_code(), 4);
    }
}

#[test]
fn number_policy_fixtures() {
    // Task 1068: u64::MAX, beyond u64, high-precision decimals and exponents.
    let min = minify(&read_fixture("valid/numbers.json")).unwrap();
    assert_eq!(
        min,
        "[0,-0,1.0,1.50,1e+5,1e-7,-2.5e+10,18446744073709551615,18446744073709551616,\
         123456789012345678901234567890.123456789,0.1,1e+400]"
    );
}

#[test]
fn key_order_policy() {
    let input = r#"{"b":{"d":1,"c":2},"a":[{"z":1,"y":2}]}"#;
    assert_eq!(
        minify(input).unwrap(),
        input,
        "input order preserved by default"
    );
    let sorted = ctx()
        .minify(&MinifyJson {
            input: input.into(),
            sort_keys: true,
        })
        .unwrap();
    assert_eq!(
        sorted, r#"{"a":[{"y":2,"z":1}],"b":{"c":2,"d":1}}"#,
        "recursive sort"
    );
}

/// Regression: a user-reported document (escaped quote inside a nested
/// string, nested objects/arrays, null, decimal) must be accepted by every
/// JSON operation, with LF, CRLF and BOM variants.
#[test]
fn regression_order_document_with_escaped_quote_is_valid() {
    let original = read_fixture("regression/order_escaped_quote.json");
    let variants = [
        original.clone(),
        original.replace('\n', "\r\n"),
        format!("\u{FEFF}{original}"),
    ];
    let expected_min = "{\"orderId\":\"ORD-99412\",\"customer\":{\"id\":8821,\"name\":\"Sara Ahmed\",\
        \"email\":\"sara@example.com\",\"vip\":true},\"items\":[{\"sku\":\"LAP-01\",\
        \"title\":\"Ultrabook 14\\\"\",\"qty\":1,\"price\":145000,\"tags\":[\"electronics\",\"laptop\"]},\
        {\"sku\":\"MOU-05\",\"title\":\"Wireless Mouse\",\"qty\":2,\"price\":3500,\"tags\":[\"accessory\"]}],\
        \"shipping\":{\"city\":\"Lahore\",\"postalCode\":54000,\"express\":false,\"notes\":null},\
        \"discount\":0.15}";
    for input in variants {
        let report = ctx()
            .validate(&ValidateJson {
                input: input.clone(),
            })
            .unwrap();
        assert_eq!(report.kind, ValueKind::Object);
        assert_eq!(minify(&input).unwrap(), expected_min);
        // The fixture is already 2-space formatted: formatting is a no-op.
        assert_eq!(
            format(&input, IndentStyle::Spaces(2), false).unwrap(),
            original.trim_end()
        );
        let value = parse(&minify(&input).unwrap());
        assert_eq!(value["items"][0]["title"], "Ultrabook 14\"");
        assert_eq!(value["discount"].to_string(), "0.15");
        assert!(convert(&input, OutputFormat::Xml).is_ok());
        assert!(convert(&input, OutputFormat::Yaml).is_ok());
    }
}
