//! Helpers shared by the core integration test binaries.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code
#![allow(dead_code)]

use std::path::PathBuf;

use jsonfmt_core::JsonValue;

pub fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

pub fn read_fixture(rel: &str) -> String {
    let bytes = std::fs::read(fixtures_dir().join(rel)).unwrap();
    jsonfmt_core::infrastructure::fs::decode_input(bytes).unwrap()
}

pub fn valid_fixture_names() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(fixtures_dir().join("valid"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".json"))
        .collect();
    names.sort();
    names
}

/// Structural equality where numbers compare by value (as f64) instead of
/// text, for checking parsers that do not preserve number text (YAML/CSV).
pub fn semantically_equal(a: &JsonValue, b: &JsonValue) -> bool {
    match (a, b) {
        (JsonValue::Number(x), JsonValue::Number(y)) => {
            let (fx, fy) = (x.to_string().parse::<f64>(), y.to_string().parse::<f64>());
            match (fx, fy) {
                (Ok(fx), Ok(fy)) => fx == fy || (fx - fy).abs() <= f64::EPSILON * fx.abs().max(1.0),
                _ => false,
            }
        }
        (JsonValue::Array(x), JsonValue::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| semantically_equal(a, b))
        }
        (JsonValue::Object(x), JsonValue::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|((ka, va), (kb, vb))| ka == kb && semantically_equal(va, vb))
        }
        _ => a == b,
    }
}

/// [`semantically_equal`], except that object member order is not significant: objects
/// are equal when they have the same member names with equal values. This is JSON
/// equality as the diff defines it (SPEC.md §4.8); a JSON Patch `add` appends a new
/// member, so a patched object can hold the same members in another order.
pub fn equal_ignoring_member_order(a: &JsonValue, b: &JsonValue) -> bool {
    match (a, b) {
        (JsonValue::Array(x), JsonValue::Array(y)) => {
            x.len() == y.len()
                && x.iter()
                    .zip(y)
                    .all(|(a, b)| equal_ignoring_member_order(a, b))
        }
        (JsonValue::Object(x), JsonValue::Object(y)) => {
            x.len() == y.len()
                && x.iter().all(|(k, va)| {
                    y.get(k)
                        .is_some_and(|vb| equal_ignoring_member_order(va, vb))
                })
        }
        _ => semantically_equal(a, b),
    }
}

/// Checks that `xml` is well-formed by reading every event with quick-xml.
pub fn assert_well_formed_xml(xml: &str) {
    let mut reader = quick_xml::Reader::from_str(xml);
    let mut depth: i64 = 0;
    let mut roots = 0;
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(_)) => {
                if depth == 0 {
                    roots += 1;
                }
                depth += 1;
            }
            Ok(quick_xml::events::Event::End(_)) => depth -= 1,
            Ok(quick_xml::events::Event::Empty(_)) if depth == 0 => roots += 1,
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(_) => {}
            Err(e) => panic!("malformed XML: {e}\n{xml}"),
        }
    }
    assert_eq!(depth, 0, "unbalanced XML\n{xml}");
    assert_eq!(roots, 1, "exactly one document element\n{xml}");
}
