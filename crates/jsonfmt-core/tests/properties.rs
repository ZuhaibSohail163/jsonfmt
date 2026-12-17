//! Property-based and fuzz-style tests (Task 1072).
//!
//! * Invariants over generated JSON: format/minify preserve the value and are
//!   idempotent; XML is always well-formed; YAML round-trips.
//! * Fuzzing: arbitrary bytes/strings and mutated valid documents must never
//!   panic. A panic fails the test, and proptest appends the failing seed to
//!   `properties.proptest-regressions` next to this file, which is committed as
//!   the crash regression corpus and replayed first on every run.
//!
//! Budget: 256 cases per property by default; CI raises it with
//! `PROPTEST_CASES` (see .github/workflows/ci.yml).
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

mod common;

use common::*;
use jsonfmt_core::{
    AppContext, ConvertJson, ConvertOptions, CsvFormulaPolicy, DiffFormat, DiffOptions, FormatJson,
    FormatOptions, ImportJson, ImportOptions, IndentStyle, InputFormat, JsonValue, LinesAction,
    LinesJson, MinifyJson, OutputFormat, PatchKind, RedactJson, RedactOptions, RepairJson,
    ValidateJson, infrastructure::fs::decode_input,
};
use proptest::prelude::*;

fn arb_json() -> impl Strategy<Value = JsonValue> {
    let leaf = prop_oneof![
        Just(JsonValue::Null),
        any::<bool>().prop_map(JsonValue::Bool),
        any::<i64>().prop_map(|n| serde_json::json!(n)),
        any::<u64>().prop_map(|n| serde_json::json!(n)),
        (-1.0e12f64..1.0e12).prop_map(|f| serde_json::json!(f)),
        any::<String>().prop_map(JsonValue::String),
        "[a-z=+@\\-\"',\\r\\n ]{0,12}".prop_map(JsonValue::String),
    ];
    leaf.prop_recursive(6, 64, 8, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..8).prop_map(JsonValue::Array),
            prop::collection::btree_map(any::<String>(), inner, 0..8)
                .prop_map(|m| JsonValue::Object(m.into_iter().collect())),
        ]
    })
}

fn arb_indent() -> impl Strategy<Value = IndentStyle> {
    prop_oneof![
        (1u8..=8).prop_map(IndentStyle::Spaces),
        Just(IndentStyle::Tab)
    ]
}

fn ctx() -> AppContext {
    AppContext::new()
}

fn sorted(v: &JsonValue) -> JsonValue {
    match v {
        JsonValue::Array(a) => JsonValue::Array(a.iter().map(sorted).collect()),
        JsonValue::Object(m) => {
            let mut entries: Vec<_> = m.iter().map(|(k, v)| (k.clone(), sorted(v))).collect();
            entries.sort_by(|a, b| a.0.cmp(&b.0));
            JsonValue::Object(entries.into_iter().collect())
        }
        other => other.clone(),
    }
}

proptest! {
    #[test]
    fn format_preserves_value_and_is_idempotent(v in arb_json(), indent in arb_indent(), sort in any::<bool>()) {
        let input = serde_json::to_string(&v).unwrap();
        let options = FormatOptions { indent, sort_keys: sort };
        let pretty = ctx().format(&FormatJson { input, options }).unwrap();
        let back: JsonValue = serde_json::from_str(&pretty).unwrap();
        prop_assert!(semantically_equal(&sorted(&back), &sorted(&v)));
        if !sort {
            prop_assert!(semantically_equal(&back, &v), "input key order is preserved");
        }
        let again = ctx().format(&FormatJson { input: pretty.clone(), options }).unwrap();
        prop_assert_eq!(again, pretty);
    }

    #[test]
    fn minify_round_trips(v in arb_json()) {
        let input = serde_json::to_string_pretty(&v).unwrap();
        let min = ctx().minify(&MinifyJson { input, sort_keys: false }).unwrap();
        let back: JsonValue = serde_json::from_str(&min).unwrap();
        prop_assert!(semantically_equal(&back, &v));
        prop_assert_eq!(ctx().minify(&MinifyJson { input: min.clone(), sort_keys: false }).unwrap(), min);
    }

    #[test]
    fn xml_is_always_well_formed_or_a_conversion_error(v in arb_json(), sort in any::<bool>()) {
        let input = serde_json::to_string(&v).unwrap();
        let options = ConvertOptions { sort_keys: sort, ..Default::default() };
        match ctx().convert(&ConvertJson { input, target: OutputFormat::Xml, options }) {
            Ok(xml) => assert_well_formed_xml(&xml),
            Err(e) => prop_assert_eq!(e.category(), jsonfmt_core::ErrorCategory::Conversion),
        }
    }

    #[test]
    fn yaml_round_trips(v in arb_json()) {
        let input = serde_json::to_string(&v).unwrap();
        let yaml = ctx().convert(&ConvertJson { input, target: OutputFormat::Yaml, options: ConvertOptions::default() }).unwrap();
        let back: JsonValue = serde_yaml_ng::from_str(&yaml).map_err(|e| TestCaseError::fail(format!("{e}\n{yaml}")))?;
        prop_assert!(semantically_equal(&back, &v), "{}", yaml);
    }

    #[test]
    fn csv_never_panics_and_escapes_formulas(v in arb_json()) {
        let input = serde_json::to_string(&v).unwrap();
        let options = ConvertOptions { csv_formula_policy: CsvFormulaPolicy::Escape, ..Default::default() };
        if let Ok(out) = ctx().convert(&ConvertJson { input, target: OutputFormat::Csv, options }) {
            let mut reader = csv::ReaderBuilder::new().has_headers(false).from_reader(out.as_bytes());
            for record in reader.records() {
                let record = record.unwrap();
                for cell in record.iter() {
                    prop_assert!(!cell.starts_with(['=', '+', '@']) , "unescaped formula cell {:?}", cell);
                }
            }
        }
    }

    #[test]
    fn arbitrary_text_never_panics(s in any::<String>()) {
        let _ = ctx().validate(&ValidateJson { input: s.clone() });
        let _ = ctx().format(&FormatJson { input: s, options: FormatOptions::default() });
    }

    #[test]
    fn arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..256)) {
        if let Ok(text) = decode_input(bytes) {
            let _ = ctx().validate(&ValidateJson { input: text });
        }
    }

    #[test]
    fn mutated_documents_never_panic(v in arb_json(), pos in any::<prop::sample::Index>(), byte in any::<u8>(), delete in any::<bool>()) {
        let mut bytes = serde_json::to_vec(&v).unwrap();
        let i = pos.index(bytes.len().max(1));
        if delete && !bytes.is_empty() {
            bytes.remove(i.min(bytes.len() - 1));
        } else {
            bytes.insert(i.min(bytes.len()), byte);
        }
        if let Ok(text) = decode_input(bytes) {
            for target in OutputFormat::ALL {
                let _ = ctx().convert(&ConvertJson { input: text.clone(), target, options: ConvertOptions::default() });
            }
            let _ = ctx().minify(&MinifyJson { input: text, sort_keys: true });
        }
    }
}

// Invariants added in Phase 3 (Task 1103). Each one is guaranteed by
// docs/SPEC.md; lossy conversions are only asserted where loss is excluded.
proptest! {
    /// Formatting only changes whitespace: minifying the pretty output gives
    /// exactly the minified input, byte for byte.
    #[test]
    fn minify_of_format_equals_minify(v in arb_json(), indent in arb_indent(), sort in any::<bool>()) {
        let input = serde_json::to_string(&v).unwrap();
        let options = FormatOptions { indent, sort_keys: sort };
        let pretty = ctx().format(&FormatJson { input: input.clone(), options }).unwrap();
        let via_pretty = ctx().minify(&MinifyJson { input: pretty, sort_keys: sort }).unwrap();
        let direct = ctx().minify(&MinifyJson { input, sort_keys: sort }).unwrap();
        prop_assert_eq!(via_pretty, direct);
    }

    /// `sort_keys` output does not depend on the input member order.
    #[test]
    fn sorted_output_is_independent_of_member_order(
        members in prop::collection::btree_map("[a-zA-Z0-9_é]{1,6}", any::<i32>(), 1..12)
    ) {
        let forward: Vec<String> = members.iter().map(|(k, v)| format!("{}:{v}", serde_json::to_string(k).unwrap())).collect();
        let mut backward = forward.clone();
        backward.reverse();
        let a = ctx().minify(&MinifyJson { input: format!("{{{}}}", forward.join(",")), sort_keys: true }).unwrap();
        let b = ctx().minify(&MinifyJson { input: format!("{{{}}}", backward.join(",")), sort_keys: true }).unwrap();
        prop_assert_eq!(a, b);
    }

    /// CSV is lossless for flat records of strings when formula protection is
    /// off: every cell reads back exactly (missing keys read back as "").
    #[test]
    fn csv_round_trips_flat_string_records(
        rows in prop::collection::vec(
            prop::collection::btree_map("[a-z]{1,5}", any::<String>(), 1..5),
            1..6,
        )
    ) {
        let input = serde_json::to_string(&rows).unwrap();
        let options = ConvertOptions { csv_formula_policy: CsvFormulaPolicy::Off, ..Default::default() };
        let out = ctx().convert(&ConvertJson { input, target: OutputFormat::Csv, options }).unwrap();
        let mut reader = csv::ReaderBuilder::new().from_reader(out.as_bytes());
        let headers: Vec<String> = reader.headers().unwrap().iter().map(String::from).collect();
        let records: Vec<csv::StringRecord> = reader.records().map(Result::unwrap).collect();
        prop_assert_eq!(records.len(), rows.len());
        for (row, record) in rows.iter().zip(&records) {
            for (i, header) in headers.iter().enumerate() {
                let expected = row.get(header).map(String::as_str).unwrap_or("");
                prop_assert_eq!(&record[i], expected);
            }
        }
    }
}

// Invariants added in Phase 4 (Task 1058): type generation.
proptest! {
    /// A generated JSON Schema is valid draft 2020-12 (checked by an
    /// independent validator) and accepts the sample it was generated from.
    /// TypeScript generation succeeds for every JSON value.
    #[test]
    fn generated_schema_accepts_its_sample(v in arb_json(), sort in any::<bool>()) {
        let input = serde_json::to_string(&v).unwrap();
        let options = ConvertOptions { sort_keys: sort, ..Default::default() };
        let text = ctx().convert(&ConvertJson { input: input.clone(), target: OutputFormat::JsonSchema, options }).unwrap();
        let schema: JsonValue = serde_json::from_str(&text).unwrap();
        prop_assert!(jsonschema::meta::is_valid(&schema), "{}", text);
        let validator = jsonschema::validator_for(&schema).unwrap();
        prop_assert!(validator.is_valid(&v), "{}", text);
        let ts = ctx().convert(&ConvertJson { input, target: OutputFormat::TypeScript, options }).unwrap();
        prop_assert_eq!(ts.matches("export interface Root {").count() + ts.matches("export type Root =").count(), 1);
    }
}

// Invariants added in Phase 4 (Task 1060): structural diff.

fn arb_document_pair() -> impl Strategy<Value = (JsonValue, JsonValue)> {
    // Independent documents, plus a mutated copy so that pairs are often similar.
    prop_oneof![
        (arb_json(), arb_json()),
        (arb_json(), arb_json()).prop_map(|(a, b)| {
            let mut c = a.clone();
            if let (JsonValue::Object(m), JsonValue::Object(n)) = (&mut c, &b) {
                for (k, v) in n.iter().take(3) {
                    m.insert(k.clone(), v.clone());
                }
            }
            (a, c)
        }),
    ]
}

proptest! {
    /// The JSON Patch rendering of a comparison, applied by the production
    /// patch implementation (Task 1130), turns the left document into the
    /// right one; comparing a document with itself finds nothing; and
    /// swapping the sides swaps added and removed counts.
    #[test]
    fn diff_patch_transforms_left_into_right((left, right) in arb_document_pair()) {
        let ctx = ctx();
        let l = ctx.parse(&serde_json::to_string(&left).unwrap()).unwrap();
        let r = ctx.parse(&serde_json::to_string(&right).unwrap()).unwrap();
        let patch_options = DiffOptions { format: DiffFormat::JsonPatch, ..Default::default() };
        let report = ctx.compare(&l, &r, &patch_options);
        // Task 1130: the production RFC 6902 implementation applies the patch.
        let patch = ctx.parse(&report.text).unwrap();
        let patched = ctx.patch(&l, &patch, PatchKind::Json, &FormatOptions::default()).unwrap();
        let patched: JsonValue = serde_json::from_str(&patched).unwrap();
        // Member order is not significant: `add` appends, so the patched object may list
        // the same members in another order (CI run #50: {"]":null} + /0 vs {"0":null,"]":null}).
        prop_assert!(equal_ignoring_member_order(&patched, r.value()), "{}", report.text);
        prop_assert!(ctx.compare(&l, &l, &patch_options).is_identical());
        let back = ctx.compare(&r, &l, &patch_options);
        prop_assert_eq!((back.added, back.removed, back.changed), (report.removed, report.added, report.changed));
        prop_assert_eq!(report.is_identical(), equal_ignoring_member_order(l.value(), r.value()));
    }
}

/// Regression (CI run #50, windows-latest): the minimal input proptest found. The patch
/// appends member "0", so the result lists the members in another order than `right`;
/// that is still the same JSON object (SPEC.md §4.8).
#[test]
fn diff_patch_result_ignores_member_order() {
    let ctx = ctx();
    let l = ctx.parse(r#"{"]":null}"#).unwrap();
    let r = ctx.parse(r#"{"0":null,"]":null}"#).unwrap();
    let options = DiffOptions {
        format: DiffFormat::JsonPatch,
        ..Default::default()
    };
    let report = ctx.compare(&l, &r, &options);
    let patch = ctx.parse(&report.text).unwrap();
    let patched = ctx
        .patch(&l, &patch, PatchKind::Json, &FormatOptions::default())
        .unwrap();
    let patched: JsonValue = serde_json::from_str(&patched).unwrap();
    assert!(
        !semantically_equal(&patched, r.value()),
        "the orders differ: {patched}"
    );
    assert!(
        equal_ignoring_member_order(&patched, r.value()),
        "{}",
        report.text
    );
    assert!(
        ctx.compare(&ctx.parse(&patched.to_string()).unwrap(), &r, &options)
            .is_identical()
    );
}

// Invariants added for v0.3.0 (Tasks 1128, 1129, 1131, 1132, 1133).

fn import(ctx: &AppContext, input: String, from: InputFormat) -> JsonValue {
    let text = ctx
        .import(&ImportJson {
            input,
            from,
            options: ImportOptions::default(),
            format: FormatOptions::default(),
        })
        .unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Turns pretty JSON into almost-JSON: a trailing comma before every closing
/// bracket and a line comment after every opening one. In pretty output a
/// line ends with `[` or `{` only when it opens a container.
fn break_pretty(pretty: &str) -> String {
    let lines: Vec<&str> = pretty.lines().collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let mut l = line.to_string();
        let opens = l.ends_with('[') || l.ends_with('{');
        let next_closes = lines.get(i + 1).is_some_and(|n| {
            let t = n.trim_start();
            t.starts_with(']') || t.starts_with('}')
        });
        if next_closes && !opens {
            l.push(',');
        }
        if opens {
            l.push_str(" // note");
        }
        out.push(l);
    }
    out.join("\n")
}

proptest! {
    /// Task 1128: array → JSON Lines → array is exact (LF or CRLF, with or
    /// without a final newline), and minifying JSON Lines reproduces the lines.
    #[test]
    fn json_lines_round_trip(items in prop::collection::vec(arb_json(), 0..8), crlf in any::<bool>(), final_newline in any::<bool>()) {
        let ctx = ctx();
        let array = JsonValue::Array(items.clone());
        let lines = ctx.convert(&ConvertJson {
            input: serde_json::to_string(&array).unwrap(),
            target: OutputFormat::JsonLines,
            options: ConvertOptions::default(),
        }).unwrap();
        // Zero records are empty text; a lone line break would be a blank record.
        prop_assert_eq!(if items.is_empty() { 0 } else { lines.split('\n').count() }, items.len());
        let mut text = if crlf { lines.replace('\n', "\r\n") } else { lines.clone() };
        if final_newline && !items.is_empty() {
            text.push_str(if crlf { "\r\n" } else { "\n" });
        }
        let back = import(&ctx, text.clone(), InputFormat::JsonLines);
        prop_assert!(semantically_equal(&back, &array));
        let min = ctx.lines(&LinesJson { input: text, action: LinesAction::Minify { sort_keys: false } }).unwrap();
        prop_assert_eq!(min.text(), Some(lines.as_str()));
    }

    /// Task 1129: valid JSON is returned byte-identical with no repairs;
    /// repaired output passes the strict parser with the same value; repairing
    /// the output again changes nothing.
    #[test]
    fn repair_is_conservative_and_idempotent(v in arb_json()) {
        let ctx = ctx();
        let valid = serde_json::to_string_pretty(&v).unwrap();
        let same = ctx.repair(&RepairJson { input: valid.clone() }).unwrap();
        prop_assert_eq!(&same.text, &valid);
        prop_assert!(same.repairs.is_empty());
        let broken = break_pretty(&valid);
        let fixed = ctx.repair(&RepairJson { input: broken.clone() }).unwrap();
        prop_assert!(ctx.validate(&ValidateJson { input: fixed.text.clone() }).is_ok(), "{}", fixed.text);
        let back: JsonValue = serde_json::from_str(&fixed.text).unwrap();
        prop_assert!(semantically_equal(&back, &v));
        prop_assert_eq!(fixed.repairs.is_empty(), broken == valid);
        let again = ctx.repair(&RepairJson { input: fixed.text.clone() }).unwrap();
        prop_assert_eq!(&again.text, &fixed.text);
        prop_assert!(again.repairs.is_empty());
    }

    /// Task 1131: no value under a redacted key survives anywhere in the
    /// output, whatever the key's case and depth.
    #[test]
    fn redaction_never_shows_original_values(v in arb_json(), secrets in prop::collection::vec("[a-z]{12}", 1..4)) {
        let mut doc = serde_json::json!({ "outer": v, "list": [] });
        for (i, s) in secrets.iter().enumerate() {
            doc["list"].as_array_mut().unwrap().push(serde_json::json!({
                "PassWord": { "nested": format!("SECRET{s}") },
                "i": i,
            }));
        }
        doc["password"] = serde_json::json!(format!("SECRET{}", secrets[0]));
        let report = ctx().redact(&RedactJson {
            input: doc.to_string(),
            options: RedactOptions { keys: vec!["password".into()], ..RedactOptions::default() },
        }).unwrap();
        prop_assert!(!report.text.contains("SECRET"), "{}", report.text);
        prop_assert!(report.redacted > secrets.len());
    }

    /// Task 1133: the YAML converter's output reads back as the same value.
    #[test]
    fn yaml_import_round_trips_the_yaml_converter(v in arb_json()) {
        let ctx = ctx();
        let converted = ctx.convert(&ConvertJson {
            input: serde_json::to_string(&v).unwrap(),
            target: OutputFormat::Yaml,
            options: ConvertOptions::default(),
        });
        if let Ok(yaml) = converted {
            let back = import(&ctx, yaml.clone(), InputFormat::Yaml);
            prop_assert!(semantically_equal(&back, &v), "{}", yaml);
        }
    }

    /// Task 1132: flat string records survive JSON → CSV → JSON.
    #[test]
    fn csv_import_round_trips_flat_string_records(rows in prop::collection::vec(prop::collection::vec("[a-zA-Z0-9 ,;\"\n]{0,8}", 3), 1..6)) {
        let ctx = ctx();
        let records: Vec<JsonValue> = rows
            .iter()
            .map(|r| serde_json::json!({ "a": r[0], "b": r[1], "c": r[2] }))
            .collect();
        let array = JsonValue::Array(records);
        let csv = ctx.convert(&ConvertJson {
            input: array.to_string(),
            target: OutputFormat::Csv,
            options: ConvertOptions { csv_formula_policy: CsvFormulaPolicy::Off, ..ConvertOptions::default() },
        }).unwrap();
        let back = import(&ctx, csv.clone(), InputFormat::Csv);
        prop_assert_eq!(back, array, "{}", csv);
    }
}
