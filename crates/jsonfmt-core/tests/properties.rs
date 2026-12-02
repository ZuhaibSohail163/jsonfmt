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
    AppContext, ConvertJson, ConvertOptions, CsvFormulaPolicy, FormatJson, FormatOptions,
    IndentStyle, JsonValue, MinifyJson, OutputFormat, ValidateJson,
    infrastructure::fs::decode_input,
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
