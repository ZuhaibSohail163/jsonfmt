//! Conservative JSON repair (Task 1129). Rules are specified in
//! docs/SPEC.md §4.11.
//!
//! Only four repairs exist, each a purely syntactic rewrite outside strings:
//!
//! * a comma directly before `]` or `}` (ignoring whitespace and comments)
//!   is removed;
//! * `//` line comments and `/* */` block comments are removed (a block
//!   comment becomes one space, or its own line breaks, so tokens are never
//!   joined and line numbers never change);
//! * a single-quoted string becomes a double-quoted one (`\'` becomes `'`,
//!   `"` becomes `\"`, other escapes are kept);
//! * an unquoted object key (an ASCII identifier: letters, digits, `_`, `$`,
//!   not starting with a digit, followed by `:`) is quoted.
//!
//! [`rewrite`] never guesses: everything else is copied unchanged, and the
//! application layer checks the result with the strict parser. Because no
//! rewrite crosses or removes a line break, an error in the rewritten text is
//! mapped back to the exact position in the original ([`Rewrite::locate`]).
//! Repairs are reported by kind and position only, never with content.

use std::fmt;

use super::DomainError;

/// The kind of one repair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RepairKind {
    /// A comma before a closing `]` or `}` was removed.
    TrailingComma,
    /// A `//` or `/* */` comment was removed.
    Comment,
    /// A single-quoted string was rewritten with double quotes.
    SingleQuotedString,
    /// An unquoted object key was quoted.
    UnquotedKey,
}

impl RepairKind {
    /// Short identifier, e.g. `trailing-comma`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TrailingComma => "trailing-comma",
            Self::Comment => "comment",
            Self::SingleQuotedString => "single-quoted-string",
            Self::UnquotedKey => "unquoted-key",
        }
    }

    /// What was done, e.g. "removed a trailing comma".
    pub fn description(self) -> &'static str {
        match self {
            Self::TrailingComma => "removed a trailing comma",
            Self::Comment => "removed a comment",
            Self::SingleQuotedString => "replaced single quotes with double quotes",
            Self::UnquotedKey => "quoted an unquoted object key",
        }
    }
}

impl fmt::Display for RepairKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

/// One repair, at a 1-based line and character column of the original input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repair {
    /// 1-based line in the original input.
    pub line: usize,
    /// 1-based character column in the original input.
    pub column: usize,
    /// What was repaired.
    pub kind: RepairKind,
}

impl fmt::Display for Repair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "line {}, column {}: {}",
            self.line, self.column, self.kind
        )
    }
}

/// Result of a repair: strict JSON text and what was changed. When `repairs`
/// is empty the input was already valid and `text` is byte-identical to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairReport {
    /// The repaired (or unchanged) JSON text.
    pub text: String,
    /// Every repair, in input order.
    pub repairs: Vec<Repair>,
}

impl RepairReport {
    /// One line summary, e.g. "3 repairs" or "no repairs needed".
    pub fn summary(&self) -> String {
        match self.repairs.len() {
            0 => "no repairs needed".into(),
            1 => "1 repair".into(),
            n => format!("{n} repairs"),
        }
    }
}

/// A rewritten candidate with the information to map positions back.
#[derive(Debug)]
pub(crate) struct Rewrite {
    pub(crate) text: String,
    pub(crate) repairs: Vec<Repair>,
    /// `(rewritten byte offset, original byte offset)` after each edit.
    anchors: Vec<(usize, usize)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Container {
    Object { expect_key: bool },
    Array,
}

struct Scanner<'a> {
    input: &'a str,
    bytes: &'a [u8],
    line_starts: Vec<usize>,
    /// The last position computed for a repair: (byte offset, line, column). Repairs are
    /// found nearly in order, so the next column is counted on from here instead of from the
    /// start of the line, which keeps one-line (minified) input linear.
    last_position: (usize, usize, usize),
    out: String,
    repairs: Vec<Repair>,
    anchors: Vec<(usize, usize)>,
    stack: Vec<Container>,
}

/// Applies the repairs in the module docs to `input`.
///
/// # Errors
///
/// [`DomainError::Parse`] for an unterminated block comment or single-quoted
/// string (where the end of the construct cannot be known).
pub(crate) fn rewrite(input: &str) -> Result<Rewrite, DomainError> {
    let mut s = Scanner {
        input,
        bytes: input.as_bytes(),
        line_starts: line_starts(input),
        last_position: (0, 1, 1),
        out: String::with_capacity(input.len() + 16),
        repairs: Vec::new(),
        anchors: vec![(0, 0)],
        stack: Vec::new(),
    };
    s.run()?;
    Ok(Rewrite {
        text: s.out,
        repairs: s.repairs,
        anchors: s.anchors,
    })
}

impl Scanner<'_> {
    fn run(&mut self) -> Result<(), DomainError> {
        let len = self.bytes.len();
        let mut i = 0;
        while i < len {
            let b = self.bytes[i];
            i = match b {
                b'"' => {
                    let end = double_quoted_end(self.bytes, i);
                    self.out.push_str(&self.input[i..end]);
                    self.token_seen();
                    end
                }
                b'\'' => self.single_quoted(i)?,
                b'/' if self.bytes.get(i + 1) == Some(&b'/') => self.line_comment(i),
                b'/' if self.bytes.get(i + 1) == Some(&b'*') => self.block_comment(i)?,
                b',' => {
                    let next = skip_insignificant(self.bytes, i + 1);
                    if matches!(self.bytes.get(next), Some(b']' | b'}')) {
                        self.record(i, RepairKind::TrailingComma);
                        self.anchor(i + 1);
                    } else {
                        self.out.push(',');
                        if let Some(Container::Object { expect_key }) = self.stack.last_mut() {
                            *expect_key = true;
                        }
                    }
                    i + 1
                }
                b'{' => {
                    self.token_seen();
                    self.stack.push(Container::Object { expect_key: true });
                    self.out.push('{');
                    i + 1
                }
                b'[' => {
                    self.token_seen();
                    self.stack.push(Container::Array);
                    self.out.push('[');
                    i + 1
                }
                b'}' | b']' => {
                    self.stack.pop();
                    self.out.push(b as char);
                    i + 1
                }
                b' ' | b'\t' | b'\n' | b'\r' => {
                    self.out.push(b as char);
                    i + 1
                }
                b if is_identifier_start(b) && self.expecting_key() => self.identifier(i),
                _ => {
                    // Anything else (numbers, literals, stray characters) is
                    // copied one character at a time for the strict parser.
                    let ch_len = self.input[i..].chars().next().map_or(1, char::len_utf8);
                    self.out.push_str(&self.input[i..i + ch_len]);
                    self.token_seen();
                    i + ch_len
                }
            };
        }
        Ok(())
    }

    fn expecting_key(&self) -> bool {
        matches!(
            self.stack.last(),
            Some(Container::Object { expect_key: true })
        )
    }

    /// A key or value token was emitted: a key is no longer expected.
    fn token_seen(&mut self) {
        if let Some(Container::Object { expect_key }) = self.stack.last_mut() {
            *expect_key = false;
        }
    }

    fn record(&mut self, at: usize, kind: RepairKind) {
        let (offset, last_line, last_column) = self.last_position;
        let same_line = at >= offset
            && self
                .line_starts
                .get(last_line)
                .is_none_or(|&next| at < next);
        let (line, column) = match self.input.get(offset..at) {
            // Same line, further on: count only the characters in between.
            Some(between) if same_line => (last_line, last_column + between.chars().count()),
            _ => position(self.input, &self.line_starts, at),
        };
        self.last_position = (at, line, column);
        self.repairs.push(Repair { line, column, kind });
    }

    /// Marks that rewritten text up to now corresponds to original text up to `original`.
    fn anchor(&mut self, original: usize) {
        self.anchors.push((self.out.len(), original));
    }

    fn line_comment(&mut self, start: usize) -> usize {
        self.record(start, RepairKind::Comment);
        let end = self.bytes[start..]
            .iter()
            .position(|&b| b == b'\n' || b == b'\r')
            .map_or(self.bytes.len(), |p| start + p);
        self.anchor(end);
        end
    }

    fn block_comment(&mut self, start: usize) -> Result<usize, DomainError> {
        let Some(close) = find(self.bytes, start + 2, b"*/") else {
            return Err(self.error_at(start, "unterminated block comment"));
        };
        self.record(start, RepairKind::Comment);
        let end = close + 2;
        let breaks: String = self.input[start..end]
            .chars()
            .filter(|c| matches!(c, '\n' | '\r'))
            .collect();
        if breaks.is_empty() {
            self.out.push(' ');
        } else {
            self.out.push_str(&breaks);
        }
        self.anchor(end);
        Ok(end)
    }

    fn single_quoted(&mut self, start: usize) -> Result<usize, DomainError> {
        let mut text = String::from("\"");
        let mut k = start + 1;
        loop {
            match self.bytes.get(k) {
                None | Some(b'\n' | b'\r') => {
                    return Err(self.error_at(start, "unterminated single-quoted string"));
                }
                Some(b'\'') => break,
                Some(b'\\') if self.bytes.get(k + 1) == Some(&b'\'') => {
                    text.push('\'');
                    k += 2;
                }
                Some(b'\\') if self.bytes.get(k + 1).is_some_and(u8::is_ascii) => {
                    text.push_str(&self.input[k..k + 2]);
                    k += 2;
                }
                Some(b'"') => {
                    text.push_str("\\\"");
                    k += 1;
                }
                Some(_) => {
                    let ch_len = self.input[k..].chars().next().map_or(1, char::len_utf8);
                    text.push_str(&self.input[k..k + ch_len]);
                    k += ch_len;
                }
            }
        }
        text.push('"');
        self.record(start, RepairKind::SingleQuotedString);
        self.out.push_str(&text);
        self.anchor(k + 1);
        self.token_seen();
        Ok(k + 1)
    }

    fn identifier(&mut self, start: usize) -> usize {
        let end = self.bytes[start..]
            .iter()
            .position(|&b| !is_identifier_char(b))
            .map_or(self.bytes.len(), |p| start + p);
        let next = skip_insignificant(self.bytes, end);
        if self.bytes.get(next) == Some(&b':') {
            self.record(start, RepairKind::UnquotedKey);
            self.out.push('"');
            self.out.push_str(&self.input[start..end]);
            self.out.push('"');
            self.anchor(end);
        } else {
            self.out.push_str(&self.input[start..end]);
        }
        self.token_seen();
        end
    }

    fn error_at(&self, at: usize, message: &str) -> DomainError {
        let (line, column) = position(self.input, &self.line_starts, at);
        DomainError::Parse {
            line,
            column,
            message: message.into(),
        }
    }
}

impl Rewrite {
    /// Maps an error the strict parser reported for the rewritten text back to
    /// the original input. Errors without a location are returned unchanged.
    pub(crate) fn locate(&self, original: &str, error: DomainError) -> DomainError {
        let Some((line, column)) = error.location() else {
            return error;
        };
        let rewritten = byte_offset(&self.text, line, column);
        let i = self.anchors.partition_point(|&(out, _)| out <= rewritten);
        let (out, orig) = self.anchors[i.saturating_sub(1)];
        let mut at = (orig + (rewritten - out)).min(original.len());
        while !original.is_char_boundary(at) {
            at -= 1;
        }
        let (line, column) = position(original, &line_starts(original), at);
        match error {
            DomainError::Parse { message, .. } => DomainError::Parse {
                line,
                column,
                message,
            },
            DomainError::DuplicateKey { key, .. } => {
                DomainError::DuplicateKey { key, line, column }
            }
            DomainError::NestingTooDeep { max, .. } => {
                DomainError::NestingTooDeep { max, line, column }
            }
            other => other,
        }
    }
}

/// End (exclusive) of the double-quoted string starting at `start`, or the
/// end of the line/input for an unterminated one (left to the strict parser).
fn double_quoted_end(bytes: &[u8], start: usize) -> usize {
    let mut k = start + 1;
    while k < bytes.len() {
        match bytes[k] {
            b'\\' => k += 2,
            b'"' => return k + 1,
            b'\n' => return k,
            _ => k += 1,
        }
    }
    bytes.len()
}

/// The next position that is not JSON whitespace or a comment.
fn skip_insignificant(bytes: &[u8], mut k: usize) -> usize {
    loop {
        match bytes.get(k) {
            Some(b' ' | b'\t' | b'\n' | b'\r') => k += 1,
            Some(b'/') if bytes.get(k + 1) == Some(&b'/') => {
                k = bytes[k..]
                    .iter()
                    .position(|&b| b == b'\n')
                    .map_or(bytes.len(), |p| k + p);
            }
            Some(b'/') if bytes.get(k + 1) == Some(&b'*') => match find(bytes, k + 2, b"*/") {
                Some(close) => k = close + 2,
                None => return bytes.len(),
            },
            _ => return k,
        }
    }
}

fn find(bytes: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| from + p)
}

fn is_identifier_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_' || b == b'$'
}

fn is_identifier_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn line_starts(text: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(
            text.bytes()
                .enumerate()
                .filter(|&(_, b)| b == b'\n')
                .map(|(i, _)| i + 1),
        )
        .collect()
}

/// 1-based line and character column of byte offset `at`.
fn position(text: &str, starts: &[usize], at: usize) -> (usize, usize) {
    let line = starts.partition_point(|&s| s <= at).max(1);
    let start = starts[line - 1];
    let column = text.get(start..at).map_or(1, |s| s.chars().count() + 1);
    (line, column)
}

/// Byte offset of a 1-based line and character column (clamped to the text).
fn byte_offset(text: &str, line: usize, column: usize) -> usize {
    let starts = line_starts(text);
    let Some(&start) = starts.get(line.saturating_sub(1)) else {
        return text.len();
    };
    text[start..]
        .char_indices()
        .nth(column.saturating_sub(1))
        .map_or(text.len(), |(i, _)| start + i)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(s: &str) -> (String, Vec<(usize, usize, RepairKind)>) {
        let r = rewrite(s).unwrap();
        let repairs = r
            .repairs
            .iter()
            .map(|r| (r.line, r.column, r.kind))
            .collect();
        (r.text, repairs)
    }

    #[test]
    fn trailing_commas() {
        assert_eq!(
            fix("[1, 2,]"),
            ("[1, 2]".into(), vec![(1, 6, RepairKind::TrailingComma)])
        );
        assert_eq!(
            fix("{\"a\": 1 ,\n}"),
            (
                "{\"a\": 1 \n}".into(),
                vec![(1, 9, RepairKind::TrailingComma)]
            )
        );
        // A comma before a comment and then the bracket is still trailing.
        let (text, repairs) = fix("[1, // last\n]");
        assert_eq!(text, "[1 \n]");
        assert_eq!(
            repairs,
            [
                (1, 3, RepairKind::TrailingComma),
                (1, 5, RepairKind::Comment)
            ]
        );
        // Not trailing: kept (the strict parser decides).
        assert_eq!(fix("[1,,2]").0, "[1,,2]");
    }

    #[test]
    fn comments_never_join_tokens_or_lines() {
        assert_eq!(fix("tru/* x */e").0, "tru e");
        assert_eq!(fix("[1 /* a\r\n b */, 2]").0, "[1 \r\n, 2]");
        assert_eq!(fix("1 // c").0, "1 ");
        assert_eq!(fix("// c\r\n1").0, "\r\n1");
    }

    #[test]
    fn strings_are_not_touched() {
        let s = r#"{"a": "x, ] // /* 'q'", "b": "\"}"}"#;
        assert_eq!(fix(s), (s.to_string(), vec![]));
    }

    #[test]
    fn single_quotes() {
        assert_eq!(
            fix(r#"['it\'s', 'say "hi"', 'a\nb', 'é']"#).0,
            r#"["it's", "say \"hi\"", "a\nb", "é"]"#
        );
        assert_eq!(fix("{'k': 1}").0, "{\"k\": 1}");
    }

    #[test]
    fn unquoted_keys_only_in_key_position() {
        assert_eq!(
            fix("{a: 1, $b_2 : {c:true}}"),
            (
                "{\"a\": 1, \"$b_2\" : {\"c\":true}}".into(),
                vec![
                    (1, 2, RepairKind::UnquotedKey),
                    (1, 8, RepairKind::UnquotedKey),
                    (1, 16, RepairKind::UnquotedKey)
                ]
            )
        );
        // Values and array elements stay unquoted; a key without a colon too.
        assert_eq!(
            fix("[abc, {\"k\": undefined}]").0,
            "[abc, {\"k\": undefined}]"
        );
        assert_eq!(fix("{a b: 1}").0, "{a b: 1}");
        // Digits cannot start an identifier.
        assert_eq!(fix("{1a: 1}").0, "{1a: 1}");
    }

    #[test]
    fn unterminated_constructs_are_errors_with_locations() {
        let err = rewrite("[1, /* open").unwrap_err();
        assert_eq!(err.location(), Some((1, 5)));
        let err = rewrite("{\n  'abc\n}").unwrap_err();
        assert_eq!(err.location(), Some((2, 3)));
        assert!(
            err.to_string()
                .contains("unterminated single-quoted string")
        );
    }

    #[test]
    fn errors_map_back_to_the_original() {
        // Original: the stray `x` is at line 2, column 13 after two removed comments.
        let original = "{a: 1, /* c */\n  'b': [1,], x}";
        let r = rewrite(original).unwrap();
        assert_eq!(r.text, "{\"a\": 1,  \n  \"b\": [1], x}");
        let col = r.text.lines().nth(1).unwrap().find('x').unwrap() + 1;
        let err = DomainError::Parse {
            line: 2,
            column: col,
            message: "key must be a string".into(),
        };
        let mapped = r.locate(original, err);
        let expected = original.lines().nth(1).unwrap().find('x').unwrap() + 1;
        assert_eq!(mapped.location(), Some((2, expected)));
        assert_eq!(
            r.locate(original, DomainError::EmptyInput),
            DomainError::EmptyInput
        );
    }

    #[test]
    fn positions_count_characters() {
        let text = "é\n  x";
        let starts = line_starts(text);
        assert_eq!(position(text, &starts, 0), (1, 1));
        assert_eq!(position(text, &starts, 2), (1, 2));
        assert_eq!(position(text, &starts, 5), (2, 3));
        assert_eq!(byte_offset(text, 2, 3), 5);
        assert_eq!(byte_offset(text, 9, 1), text.len());
    }

    /// Many repairs on one long line (minified input) stay linear and report the same
    /// positions as counting from the start of the line.
    #[test]
    fn many_repairs_on_one_line_have_exact_columns() {
        let input = "[{\"é\":1,},".repeat(2_000) + "{}]";
        let r = rewrite(&input).unwrap();
        assert_eq!(r.repairs.len(), 2_000);
        let starts = line_starts(&input);
        let mut at = 0;
        for repair in &r.repairs {
            at += input[at..].find(",}").unwrap();
            assert_eq!((repair.line, repair.column), position(&input, &starts, at));
            at += 1;
        }
        // Found out of order (a comment after the comma), reported in order; across lines.
        let r = rewrite("[1, /* x */]\n{a: [2,// y\n]}").unwrap();
        let found: Vec<_> = r
            .repairs
            .iter()
            .map(|r| (r.line, r.column, r.kind))
            .collect();
        assert_eq!(
            found,
            [
                (1, 3, RepairKind::TrailingComma),
                (1, 5, RepairKind::Comment),
                (2, 2, RepairKind::UnquotedKey),
                (2, 7, RepairKind::TrailingComma),
                (2, 8, RepairKind::Comment),
            ]
        );
    }

    #[test]
    fn report_summary() {
        let mut r = RepairReport {
            text: String::new(),
            repairs: vec![],
        };
        assert_eq!(r.summary(), "no repairs needed");
        r.repairs.push(Repair {
            line: 1,
            column: 2,
            kind: RepairKind::Comment,
        });
        assert_eq!(r.summary(), "1 repair");
        assert_eq!(
            r.repairs[0].to_string(),
            "line 1, column 2: removed a comment"
        );
    }
}
