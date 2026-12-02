//! JSON → CSV (Tasks 1026, 1071). Rules are specified in docs/SPEC.md §4.3.
//!
//! * Input must be an array of objects, or a single object (one row).
//! * Header = union of keys in first-seen order (sorted with `sort_keys`).
//! * Missing keys and `null` become empty cells; numbers keep their exact
//!   text; booleans are `true`/`false`.
//! * Nested arrays/objects are rejected with their JSON path. There is no
//!   implicit flattening.
//! * RFC 4180: CRLF record separators; fields containing `,` `"` CR or LF are
//!   quoted, with `"` doubled.
//! * Formula protection applies to header names and string cells only (a JSON
//!   number such as `-5` is never altered).

use std::collections::HashSet;

use crate::domain::json_path::{PathSeg, render_path};
use crate::domain::{
    ConvertOptions, CsvFormulaPolicy, DomainError, JsonValue, OutputFormat, ValueKind,
};

/// Converts `value` to CSV (rules in the module docs).
pub(crate) fn to_csv(value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
    let rows: Vec<&serde_json::Map<String, JsonValue>> = match value {
        JsonValue::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, item)| match item {
                JsonValue::Object(map) => Ok(map),
                other => Err(error(
                    &[PathSeg::Index(i)],
                    format!(
                        "each CSV row must be an object, found {}",
                        ValueKind::of(other)
                    ),
                )),
            })
            .collect::<Result<_, _>>()?,
        JsonValue::Object(map) => vec![map],
        other => {
            return Err(error(
                &[],
                format!(
                    "CSV output needs an array of objects or a single object, found {}",
                    ValueKind::of(other)
                ),
            ));
        }
    };

    let mut headers: Vec<&String> = Vec::new();
    let mut seen: HashSet<&String> = HashSet::new();
    for row in &rows {
        for key in row.keys() {
            if seen.insert(key) {
                headers.push(key);
            }
        }
    }
    if options.sort_keys {
        headers.sort();
    }
    if headers.is_empty() {
        return Ok(String::new());
    }

    let policy = options.csv_formula_policy;
    // With a single column, an empty field would produce a blank line, which
    // common CSV readers skip (the record would silently vanish). Such a
    // field is written as `""`, which RFC 4180 reads as one empty field.
    let single_column = headers.len() == 1;
    let mut out = String::new();
    for (i, key) in headers.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let guarded = guard_formula(key, policy, &[PathSeg::Key(key)], "header")?;
        push_field(&mut out, &guarded);
    }
    if single_column && out.is_empty() {
        out.push_str("\"\"");
    }
    out.push_str("\r\n");

    let single_object = matches!(value, JsonValue::Object(_));
    for (row_index, row) in rows.iter().enumerate() {
        let line_start = out.len();
        for (col, key) in headers.iter().enumerate() {
            if col > 0 {
                out.push(',');
            }
            let mut path = Vec::with_capacity(2);
            if !single_object {
                path.push(PathSeg::Index(row_index));
            }
            path.push(PathSeg::Key(key));
            match row.get(*key) {
                None | Some(JsonValue::Null) => {}
                Some(JsonValue::Bool(b)) => out.push_str(if *b { "true" } else { "false" }),
                Some(JsonValue::Number(n)) => out.push_str(&n.to_string()),
                Some(JsonValue::String(s)) => {
                    let guarded = guard_formula(s, policy, &path, "cell")?;
                    push_field(&mut out, &guarded);
                }
                Some(nested @ (JsonValue::Array(_) | JsonValue::Object(_))) => {
                    return Err(error(
                        &path,
                        format!(
                            "nested {} values cannot be stored in a CSV cell",
                            ValueKind::of(nested)
                        ),
                    ));
                }
            }
        }
        if single_column && out.len() == line_start {
            out.push_str("\"\"");
        }
        out.push_str("\r\n");
    }
    Ok(out)
}

fn error(path: &[PathSeg<'_>], reason: String) -> DomainError {
    DomainError::UnsupportedConversion {
        format: OutputFormat::Csv,
        path: render_path(path),
        reason,
    }
}

/// Characters that make spreadsheet software treat a cell as a formula
/// (OWASP "CSV Injection").
const FORMULA_TRIGGERS: [char; 6] = ['=', '+', '-', '@', '\t', '\r'];

fn looks_like_formula(s: &str) -> bool {
    s.starts_with(FORMULA_TRIGGERS)
}

fn guard_formula<'s>(
    s: &'s str,
    policy: CsvFormulaPolicy,
    path: &[PathSeg<'_>],
    what: &str,
) -> Result<std::borrow::Cow<'s, str>, DomainError> {
    if policy == CsvFormulaPolicy::Off || !looks_like_formula(s) {
        return Ok(std::borrow::Cow::Borrowed(s));
    }
    match policy {
        CsvFormulaPolicy::Escape => Ok(std::borrow::Cow::Owned(format!("'{s}"))),
        CsvFormulaPolicy::Reject => Err(error(
            path,
            format!(
                "{what} starts with a formula character and could run as a spreadsheet formula \
                 (CSV formula policy is \"reject\")"
            ),
        )),
        CsvFormulaPolicy::Off => Ok(std::borrow::Cow::Borrowed(s)),
    }
}

fn push_field(out: &mut String, s: &str) {
    if s.contains([',', '"', '\r', '\n']) {
        out.push('"');
        out.push_str(&s.replace('"', "\"\""));
        out.push('"');
    } else {
        out.push_str(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn conv_with(s: &str, policy: CsvFormulaPolicy, sort: bool) -> Result<String, DomainError> {
        let v: JsonValue = serde_json::from_str(s).unwrap();
        let opts = ConvertOptions {
            csv_formula_policy: policy,
            sort_keys: sort,
            ..Default::default()
        };
        to_csv(&v, &opts)
    }

    fn conv(s: &str) -> Result<String, DomainError> {
        conv_with(s, CsvFormulaPolicy::Escape, false)
    }

    #[test]
    fn basic_rows_header_order_and_sparse_values() {
        let out = conv(r#"[{"b":1,"a":"x"},{"a":"y","c":true},{"b":null}]"#).unwrap();
        assert_eq!(out, "b,a,c\r\n1,x,\r\n,y,true\r\n,,\r\n");
        let sorted = conv_with(r#"[{"b":1,"a":"x"}]"#, CsvFormulaPolicy::Escape, true).unwrap();
        assert_eq!(sorted, "a,b\r\nx,1\r\n");
    }

    #[test]
    fn quoting_commas_quotes_and_newlines() {
        let out = conv(
            r#"[{"v":"a,b"},{"v":"say \"hi\""},{"v":"line1\nline2"},{"v":"cr\r"},{"v":" pad "}]"#,
        )
        .unwrap();
        assert_eq!(
            out,
            "v\r\n\"a,b\"\r\n\"say \"\"hi\"\"\"\r\n\"line1\nline2\"\r\n\"cr\r\"\r\n pad \r\n"
        );
    }

    #[test]
    fn single_column_empty_cells_are_not_blank_lines() {
        // Regression (found by `csv_round_trips_flat_string_records`): a blank
        // line is skipped by common CSV readers, losing the row.
        assert_eq!(
            conv(r#"[{"a":""},{"a":null},{},{"a":"x"}]"#).unwrap(),
            "a\r\n\"\"\r\n\"\"\r\n\"\"\r\nx\r\n"
        );
        assert_eq!(conv(r#"[{"":1}]"#).unwrap(), "\"\"\r\n1\r\n");
        // Multi-column rows are unchanged: empty cells stay empty.
        assert_eq!(conv(r#"[{"a":"","b":null}]"#).unwrap(), "a,b\r\n,\r\n");
        // Readers now see every record.
        let out = conv(r#"[{"a":""},{"a":"x"}]"#).unwrap();
        let rows: Vec<_> = ::csv::Reader::from_reader(out.as_bytes())
            .records()
            .map(|r| r.unwrap()[0].to_string())
            .collect();
        assert_eq!(rows, ["", "x"]);
    }

    #[test]
    fn single_object_and_empty_inputs() {
        assert_eq!(conv(r#"{"a":1,"b":"two"}"#).unwrap(), "a,b\r\n1,two\r\n");
        assert_eq!(conv("[]").unwrap(), "");
        assert_eq!(conv("[{}, {}]").unwrap(), "");
    }

    #[test]
    fn numbers_are_exact_and_never_guarded() {
        let out = conv(r#"[{"n":-5,"big":12345678901234567890123,"f":1.50}]"#).unwrap();
        assert_eq!(out, "n,big,f\r\n-5,12345678901234567890123,1.50\r\n");
    }

    #[test]
    fn rejects_non_tabular_shapes_with_paths() {
        let cases = [
            ("42", "$"),
            ("[1, 2]", "$[0]"),
            (r#"[{"a":1},"x"]"#, "$[1]"),
            (r#"[{"a":{"b":1}}]"#, "$[0].a"),
            (r#"[{"a":1},{"list":[]}]"#, "$[1].list"),
            (r#"{"a":[1]}"#, "$.a"),
        ];
        for (input, path) in cases {
            match conv(input).unwrap_err() {
                DomainError::UnsupportedConversion {
                    format: OutputFormat::Csv,
                    path: p,
                    ..
                } => {
                    assert_eq!(p, path, "{input}");
                }
                other => panic!("{input}: {other:?}"),
            }
        }
    }

    #[test]
    fn formula_policy_escape_default() {
        let out = conv(
            r#"[{"=cmd":"=1+1","p":"+x","m":"-x","at":"@SUM(A1)","t":"\tx","r":"\rx","ok":"a=b"}]"#,
        )
        .unwrap();
        assert_eq!(
            out,
            "'=cmd,p,m,at,t,r,ok\r\n'=1+1,'+x,'-x,'@SUM(A1),'\tx,\"'\rx\",a=b\r\n"
        );
    }

    #[test]
    fn formula_policy_reject_and_off() {
        let err = conv_with(
            r#"[{"a":"safe"},{"a":"=HYPERLINK(\"x\")"}]"#,
            CsvFormulaPolicy::Reject,
            false,
        )
        .unwrap_err();
        assert!(
            matches!(&err, DomainError::UnsupportedConversion { path, .. } if path == "$[1].a"),
            "{err:?}"
        );
        assert_eq!(err.category().exit_code(), 4);
        let off = conv_with(r#"[{"a":"=1+1"}]"#, CsvFormulaPolicy::Off, false).unwrap();
        assert_eq!(off, "a\r\n=1+1\r\n");
    }
}
