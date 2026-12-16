//! JSON Lines / NDJSON record splitting (Task 1128). Rules are specified in
//! docs/SPEC.md §4.14.
//!
//! * A record is one line; lines end with LF or CRLF, and the newline after
//!   the last record is optional.
//! * Empty input (no characters at all) is a dataset of **zero records**.
//! * Every line must hold a value: a blank line (empty or only JSON
//!   whitespace) is an error, except for the single empty string after a
//!   final newline. Input that is only whitespace, or only a line break, is
//!   therefore a blank record at line 1, not an empty dataset.
//! * Each record is parsed on its own by the JSON parser port (in the
//!   application layer). This module only finds the records, so it stays
//!   pure and independent of the parser.

use super::{DomainError, is_json_blank};

/// One record: its 1-based line number and its text without the line ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Record<'a> {
    pub(crate) line: usize,
    pub(crate) text: &'a str,
}

/// Splits JSON Lines input (BOM already removed) into records.
///
/// # Errors
///
/// [`DomainError::Parse`] pointing at the first blank line. Empty input gives
/// no records (an empty dataset), not an error.
pub(crate) fn records(input: &str) -> Result<Vec<Record<'_>>, DomainError> {
    if input.is_empty() {
        return Ok(Vec::new());
    }
    let body = input.strip_suffix('\n').unwrap_or(input);
    let mut out = Vec::new();
    for (i, raw) in body.split('\n').enumerate() {
        let text = raw.strip_suffix('\r').unwrap_or(raw);
        let line = i + 1;
        if is_json_blank(text) {
            return Err(DomainError::Parse {
                line,
                column: 1,
                message: "blank line; every JSON Lines record must be a JSON value".into(),
            });
        }
        out.push(Record { line, text });
    }
    Ok(out)
}

/// Moves a parser error of one record (whose line is always 1) to the
/// record's line in the whole input. Other errors are returned unchanged.
pub(crate) fn locate(error: DomainError, record: &Record<'_>) -> DomainError {
    match error {
        DomainError::Parse {
            column, message, ..
        } => DomainError::Parse {
            line: record.line,
            column,
            message,
        },
        DomainError::DuplicateKey { key, column, .. } => DomainError::DuplicateKey {
            key,
            line: record.line,
            column,
        },
        DomainError::NestingTooDeep { max, column, .. } => DomainError::NestingTooDeep {
            max,
            line: record.line,
            column,
        },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(input: &str) -> Vec<(usize, &str)> {
        records(input)
            .unwrap()
            .into_iter()
            .map(|r| (r.line, r.text))
            .collect()
    }

    #[test]
    fn lf_crlf_and_optional_final_newline() {
        assert_eq!(lines("1\n{}\n"), [(1, "1"), (2, "{}")]);
        assert_eq!(lines("1\n{}"), [(1, "1"), (2, "{}")]);
        assert_eq!(lines("1\r\n[2]\r\n"), [(1, "1"), (2, "[2]")]);
        assert_eq!(lines(" \"a\" "), [(1, " \"a\" ")]);
    }

    /// Zero records (empty input) is a dataset; whitespace or a lone line break is a
    /// blank record, which stays an error.
    #[test]
    fn empty_input_is_zero_records_but_blank_input_is_a_blank_record() {
        assert_eq!(records(""), Ok(Vec::new()));
        for input in ["\n", "\r\n", " ", " \r\n\t", "\n\n"] {
            let err = records(input).unwrap_err();
            assert_eq!(err.location(), Some((1, 1)), "{input:?}");
            assert!(err.to_string().contains("blank line"), "{err}");
        }
    }

    #[test]
    fn blank_lines_are_rejected_with_their_line() {
        for (input, line) in [("1\n\n2", 2), ("1\n \n2\n", 2), ("1\n2\n\n", 3), ("\n1", 1)] {
            let err = records(input).unwrap_err();
            assert_eq!(err.location(), Some((line, 1)), "{input:?}");
            assert!(err.to_string().contains("blank line"), "{err}");
        }
    }

    #[test]
    fn errors_move_to_the_record_line() {
        let r = Record { line: 7, text: "x" };
        let e = locate(
            DomainError::Parse {
                line: 1,
                column: 3,
                message: "m".into(),
            },
            &r,
        );
        assert_eq!(e.location(), Some((7, 3)));
        let e = locate(
            DomainError::DuplicateKey {
                key: "k".into(),
                line: 1,
                column: 9,
            },
            &r,
        );
        assert_eq!(e.location(), Some((7, 9)));
        let e = locate(
            DomainError::NestingTooDeep {
                max: 2,
                line: 1,
                column: 4,
            },
            &r,
        );
        assert_eq!(e.location(), Some((7, 4)));
        assert_eq!(locate(DomainError::EmptyInput, &r), DomainError::EmptyInput);
    }
}
