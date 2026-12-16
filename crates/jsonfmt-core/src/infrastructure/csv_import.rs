//! CSV → JSON import (Task 1132, ADR 0017). Rules are specified in
//! docs/SPEC.md §4.15.
//!
//! * Records are read with the `csv` crate (RFC 4180: `"` quoting with `""`
//!   escapes, quoted fields may span lines, LF or CRLF). Before that, the
//!   quoting is checked strictly here: text after a closing quote and an
//!   unclosed quoted field are errors (the `csv` crate would accept both
//!   silently and change the data).
//! * The first row is the header by default; header names must be unique.
//!   Without a header, columns are named `column1`, `column2`, ...
//! * Every row must have exactly as many fields as the header (or the first
//!   row): a ragged row is an error naming its row and line.
//! * The result is an array of objects with members in column order. Cells
//!   are strings unless type inference is on: then a cell that is exactly a
//!   JSON number becomes that number (text kept exactly), `true`/`false`
//!   become booleans and an empty cell becomes `null`. `007` and `+1` stay
//!   strings because they are not JSON numbers.
//! * A header without rows gives `[]`. Messages never contain data cells (a
//!   duplicate header name is shown shortened and escaped, like a JSON key).

use csv::{ReaderBuilder, StringRecord};

use crate::application::ports::FormatImporter;
use crate::domain::{
    CsvImportOptions, DomainError, ImportOptions, InputFormat, JsonValue, Limits, safe_snippet,
};

/// [`FormatImporter`] for RFC 4180 CSV.
#[derive(Debug, Clone, Copy, Default)]
pub struct CsvImporter;

impl FormatImporter for CsvImporter {
    fn source(&self) -> InputFormat {
        InputFormat::Csv
    }

    fn import(
        &self,
        input: &str,
        options: &ImportOptions,
        limits: &Limits,
    ) -> Result<JsonValue, DomainError> {
        if limits.max_depth < 2 {
            return Err(DomainError::NestingTooDeep {
                max: limits.max_depth,
                line: 1,
                column: 1,
            });
        }
        import_csv(input, &options.csv)
    }
}

fn error(line: usize, column: usize, message: impl Into<String>) -> DomainError {
    DomainError::Import {
        format: InputFormat::Csv,
        line,
        column,
        message: message.into(),
    }
}

fn import_csv(input: &str, options: &CsvImportOptions) -> Result<JsonValue, DomainError> {
    let delimiter = options.delimiter.byte();
    check_quotes(input, delimiter)?;
    let mut reader = ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(input.as_bytes());
    let mut names: Option<Vec<String>> = None;
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record.map_err(|e| {
            let line = e.position().map_or(1, |p| p.line() as usize);
            error(line, 1, "the CSV is not valid UTF-8 text or is malformed")
        })?;
        let line = record.position().map_or(1, |p| p.line() as usize);
        let Some(header) = &names else {
            names = Some(if options.no_header {
                let generated: Vec<String> =
                    (1..=record.len()).map(|i| format!("column{i}")).collect();
                rows.push(row(&record, &generated, options.infer_types));
                generated
            } else {
                header_names(&record, line)?
            });
            continue;
        };
        if record.len() != header.len() {
            let row_number = if options.no_header { index + 1 } else { index };
            let first = if options.no_header {
                "the first row"
            } else {
                "the header"
            };
            return Err(error(
                line,
                1,
                format!(
                    "row {row_number} has {} field{} but {first} has {}",
                    record.len(),
                    if record.len() == 1 { "" } else { "s" },
                    header.len()
                ),
            ));
        }
        rows.push(row(&record, header, options.infer_types));
    }
    // The vector grew by doubling; the spare slots (up to 32 bytes per row)
    // would otherwise stay allocated while the result is serialized.
    rows.shrink_to_fit();
    Ok(JsonValue::Array(rows))
}

fn header_names(record: &StringRecord, line: usize) -> Result<Vec<String>, DomainError> {
    let mut names: Vec<String> = Vec::with_capacity(record.len());
    for (i, name) in record.iter().enumerate() {
        if let Some(first) = names.iter().position(|n| n == name) {
            return Err(error(
                line,
                1,
                format!(
                    "duplicate header \"{}\" in columns {} and {}",
                    safe_snippet(name),
                    first + 1,
                    i + 1
                ),
            ));
        }
        names.push(name.to_string());
    }
    Ok(names)
}

fn row(record: &StringRecord, names: &[String], infer_types: bool) -> JsonValue {
    let mut map = serde_json::Map::with_capacity(names.len());
    for (name, cell) in names.iter().zip(record.iter()) {
        let value = if infer_types {
            typed(cell)
        } else {
            JsonValue::String(cell.to_string())
        };
        map.insert(name.clone(), value);
    }
    JsonValue::Object(map)
}

/// Type inference for one cell (rules in the module docs).
fn typed(cell: &str) -> JsonValue {
    match cell {
        "" => JsonValue::Null,
        "true" => JsonValue::Bool(true),
        "false" => JsonValue::Bool(false),
        // The digits are kept exactly; the exponent marker is normalized
        // (`1e3` is written `1e+3`), as for all JSON numbers.
        s if is_json_number(s) => match serde_json::from_str::<JsonValue>(s) {
            Ok(number @ JsonValue::Number(_)) => number,
            _ => JsonValue::String(s.to_string()),
        },
        s => JsonValue::String(s.to_string()),
    }
}

/// RFC 8259 number grammar: `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`.
fn is_json_number(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = usize::from(b.first() == Some(&b'-'));
    let digits = |i: &mut usize| {
        let start = *i;
        while b.get(*i).is_some_and(u8::is_ascii_digit) {
            *i += 1;
        }
        *i - start
    };
    match b.get(i) {
        Some(b'0') => i += 1,
        Some(b'1'..=b'9') => {
            digits(&mut i);
        }
        _ => return false,
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        if digits(&mut i) == 0 {
            return false;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

/// Strict RFC 4180 quoting (see the module docs). Positions are 1-based
/// lines and character columns.
fn check_quotes(input: &str, delimiter: u8) -> Result<(), DomainError> {
    let delimiter = char::from(delimiter);
    let (mut line, mut column) = (1usize, 0usize);
    let mut field_start = true;
    let mut in_quotes = false;
    let mut closed = false;
    let mut opened_at = (1, 1);
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        column += 1;
        let newline = c == '\n' || (c == '\r' && chars.peek() != Some(&'\n'));
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    column += 1;
                } else {
                    in_quotes = false;
                    closed = true;
                }
            }
        } else if closed {
            if c == delimiter || c == '\n' || c == '\r' {
                closed = false;
                field_start = true;
            } else {
                return Err(error(
                    line,
                    column,
                    "unexpected text after a closing quote (quote the whole field and write \"\" for a quote inside it)",
                ));
            }
        } else if c == '"' && field_start {
            in_quotes = true;
            opened_at = (line, column);
        } else {
            field_start = c == delimiter || c == '\n' || c == '\r';
        }
        if newline {
            line += 1;
            column = 0;
        }
    }
    if in_quotes {
        return Err(error(
            opened_at.0,
            opened_at.1,
            "a quoted field is not closed",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::CsvDelimiter;

    fn import(input: &str, options: CsvImportOptions) -> Result<JsonValue, DomainError> {
        CsvImporter.import(input, &ImportOptions { csv: options }, &Limits::default())
    }

    fn v(s: &str) -> JsonValue {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn header_rows_and_strings_by_default() {
        let out = import(
            "name,age,note\r\nAnn,42,\"a, \"\"quoted\"\"\nline\"\r\nBob,007,\r\n",
            CsvImportOptions::default(),
        )
        .unwrap();
        assert_eq!(
            out,
            v(
                r#"[{"name":"Ann","age":"42","note":"a, \"quoted\"\nline"},{"name":"Bob","age":"007","note":""}]"#
            )
        );
        // Column order is kept.
        let keys: Vec<&String> = out[0].as_object().unwrap().keys().collect();
        assert_eq!(keys, ["name", "age", "note"]);
        assert_eq!(
            import("a,b\n", CsvImportOptions::default()).unwrap(),
            v("[]")
        );
    }

    #[test]
    fn type_inference_and_headerless_names() {
        let options = CsvImportOptions {
            no_header: true,
            infer_types: true,
            delimiter: CsvDelimiter::Semicolon,
        };
        let out = import("1.50;true;;007;-0;1e3;+1;x\n", options).unwrap();
        assert_eq!(
            out,
            v(
                r#"[{"column1":1.50,"column2":true,"column3":null,"column4":"007","column5":-0,"column6":1e3,"column7":"+1","column8":"x"}]"#
            )
        );
        assert_eq!(out[0]["column1"].to_string(), "1.50", "exact number text");
        // As everywhere, digits are exact and only the exponent marker is normalized.
        assert_eq!(out[0]["column6"].to_string(), "1e+3");
        let tab = CsvImportOptions {
            delimiter: CsvDelimiter::Tab,
            ..CsvImportOptions::default()
        };
        assert_eq!(
            import("a\tb\n1\t2", tab).unwrap(),
            v(r#"[{"a":"1","b":"2"}]"#)
        );
    }

    #[test]
    fn ragged_rows_and_duplicate_headers_are_errors() {
        let err = import("a,b\n1,2\n3,4,5\n", CsvImportOptions::default()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid CSV at line 3, column 1: row 2 has 3 fields but the header has 2"
        );
        let headerless = CsvImportOptions {
            no_header: true,
            ..CsvImportOptions::default()
        };
        let err = import("1,2\n3\n", headerless).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid CSV at line 2, column 1: row 2 has 1 field but the first row has 2"
        );
        let err = import("id,name,id\n1,2,3\n", CsvImportOptions::default()).unwrap_err();
        assert_eq!(
            err.to_string(),
            "invalid CSV at line 1, column 1: duplicate header \"id\" in columns 1 and 3"
        );
    }

    #[test]
    fn strict_quoting() {
        let err = import("a,b\n\"x\"y,1\n", CsvImportOptions::default()).unwrap_err();
        assert_eq!(err.location(), Some((2, 4)));
        let err = import("a,b\n1,\"open\n", CsvImportOptions::default()).unwrap_err();
        assert_eq!(err.location(), Some((2, 3)));
        assert!(err.to_string().contains("not closed"));
        // A quote inside an unquoted field is data, as in most CSV readers.
        assert_eq!(
            import("a\n5\" pipe\n", CsvImportOptions::default()).unwrap(),
            v(r#"[{"a":"5\" pipe"}]"#)
        );
        // Errors never echo cell values.
        let err = import("a,b\nsecret,\"x\"y\n", CsvImportOptions::default()).unwrap_err();
        assert!(!err.to_string().contains("secret"));
    }

    #[test]
    fn json_number_grammar() {
        for ok in ["0", "-0", "12", "1.5", "1e5", "1E+5", "-1.25e-3"] {
            assert!(is_json_number(ok), "{ok}");
        }
        for bad in [
            "", "-", "01", "+1", "1.", ".5", "1e", "1e+", "0x1", "1 ", "NaN",
        ] {
            assert!(!is_json_number(bad), "{bad}");
        }
    }

    #[test]
    fn depth_limit_below_two_is_reported() {
        let limits = Limits::new(1024, 1).unwrap();
        let err = CsvImporter
            .import("a\n1\n", &ImportOptions::default(), &limits)
            .unwrap_err();
        assert!(matches!(err, DomainError::NestingTooDeep { max: 1, .. }));
    }
}
