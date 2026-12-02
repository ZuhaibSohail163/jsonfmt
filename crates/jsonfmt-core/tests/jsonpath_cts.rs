//! Conformance with the JSONPath Compliance Test Suite (Task 1059), the
//! official RFC 9535 test suite at
//! <https://github.com/jsonpath-standard/jsonpath-compliance-test-suite>.
//!
//! The suite is not vendored. Download `cts.json` and run:
//!
//! ```text
//! JSONFMT_CTS=path/to/cts.json cargo test -p jsonfmt-core --test jsonpath_cts -- --ignored --nocapture
//! ```
//!
//! Cases that use `match()` or `search()` are skipped (jsonfmt reports these
//! functions as unsupported, docs/SPEC.md §4.7). Every other case must pass:
//! valid queries must produce the expected values and normalized paths, and
//! invalid queries must be rejected.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)] // test code

use jsonfmt_core::{AppContext, JsonPathQuery, JsonValue, QueryJson, QueryOptions};

fn uses_regex_functions(selector: &str) -> bool {
    selector.contains("match(") || selector.contains("search(")
}

#[test]
#[ignore = "needs the downloaded compliance suite in JSONFMT_CTS"]
fn jsonpath_compliance_test_suite() {
    let path = std::env::var("JSONFMT_CTS").expect("set JSONFMT_CTS to the path of cts.json");
    let suite: JsonValue = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let ctx = AppContext::new();
    let (mut passed, mut skipped, mut failures) = (0, 0, Vec::new());
    for case in suite["tests"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let selector = case["selector"].as_str().unwrap();
        if uses_regex_functions(selector) {
            skipped += 1;
            continue;
        }
        let parsed = JsonPathQuery::parse(selector);
        if case["invalid_selector"] == JsonValue::Bool(true) {
            match parsed {
                Err(_) => passed += 1,
                Ok(_) => failures.push(format!("{name}: accepted invalid selector {selector:?}")),
            }
            continue;
        }
        let query = match parsed {
            Ok(q) => q,
            Err(e) => {
                failures.push(format!("{name}: rejected valid selector {selector:?}: {e}"));
                continue;
            }
        };
        let report = ctx
            .query(&QueryJson {
                input: serde_json::to_string(&case["document"]).unwrap(),
                query,
                options: QueryOptions {
                    with_paths: true,
                    ..QueryOptions::default()
                },
            })
            .unwrap();
        let rendered: JsonValue = serde_json::from_str(&report.text).unwrap();
        let items = rendered.as_array().unwrap();
        let values: Vec<JsonValue> = items.iter().map(|i| i["value"].clone()).collect();
        let paths: Vec<JsonValue> = items.iter().map(|i| i["path"].clone()).collect();
        // `results`/`results_paths` list every allowed order (object members
        // have no defined order); `result`/`result_paths` exactly one.
        let expected_values: Vec<&JsonValue> = match case.get("results") {
            Some(all) => all.as_array().unwrap().iter().collect(),
            None => vec![&case["result"]],
        };
        let expected_paths: Vec<&JsonValue> = match case.get("results_paths") {
            Some(all) => all.as_array().unwrap().iter().collect(),
            None => case.get("result_paths").into_iter().collect(),
        };
        let values_ok = expected_values
            .iter()
            .any(|e| e.as_array().is_some_and(|e| *e == values));
        let paths_ok = expected_paths.is_empty()
            || expected_paths
                .iter()
                .any(|e| e.as_array().is_some_and(|e| *e == paths));
        if values_ok && paths_ok {
            passed += 1;
        } else {
            failures.push(format!(
                "{name}: {selector:?}\n  got values {values:?}\n  got paths {paths:?}\n  expected {expected_values:?} / {expected_paths:?}"
            ));
        }
    }
    println!(
        "JSONPath CTS: {passed} passed, {} failed, {skipped} skipped (match/search)",
        failures.len()
    );
    assert!(
        failures.is_empty(),
        "{} failures:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
