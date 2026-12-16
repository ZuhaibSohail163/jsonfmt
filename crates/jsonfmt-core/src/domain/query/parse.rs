//! Parser for RFC 9535 JSONPath queries (grammar in RFC 9535 §2 and
//! Appendix A). Produces the syntax tree in [`super::ast`]. The parser is
//! strict: leading or trailing whitespace, non-singular queries in
//! comparisons (including whitespace inside the brackets of a compared query,
//! such as `@[ 0 ]`), and ill-typed function calls are errors, as the RFC
//! requires.
//!
//! Deviations, all reported as errors rather than guessed: the `match()` and
//! `search()` functions (they need an RFC 9485 I-Regexp engine) and unknown
//! function extensions.

use super::ast::{CmpOp, Comparable, FilterQuery, Function, LogicalExpr, Query, Segment, Selector};
use crate::domain::{DomainError, JsonValue};

/// Longest accepted query, in characters.
pub(crate) const MAX_QUERY_CHARS: usize = 16 * 1024;
/// Deepest accepted nesting of brackets, parentheses and function calls.
const MAX_NESTING: usize = 64;
/// RFC 9535 §2.1: integers must be within the I-JSON range.
const MAX_INT: i64 = (1 << 53) - 1;

pub(crate) fn parse(text: &str) -> Result<Query, DomainError> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() > MAX_QUERY_CHARS {
        return Err(DomainError::InvalidQuery {
            position: MAX_QUERY_CHARS + 1,
            message: format!("query is longer than {MAX_QUERY_CHARS} characters"),
        });
    }
    let mut p = Parser {
        chars,
        pos: 0,
        depth: 0,
    };
    if p.chars.is_empty() {
        return Err(p.error_at(0, "query is empty; it must start with $"));
    }
    if p.peek() != Some('$') {
        return Err(p.error("a query must start with $"));
    }
    p.pos += 1;
    let (segments, _) = p.segments()?;
    if p.pos < p.chars.len() {
        let blanks_end = p.pos
            + p.chars[p.pos..]
                .iter()
                .take_while(|c| is_blank(**c))
                .count();
        return Err(match p.chars.get(blanks_end) {
            None => p.error("whitespace is not allowed at the end of a query"),
            // Report the first non-blank character (e.g. jq's `|`), not the blank.
            Some(c) => p.error_at(blanks_end, &format!("unexpected character '{c}'")),
        });
    }
    Ok(Query { segments })
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
    depth: usize,
}

fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

fn is_name_first(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || !c.is_ascii()
}

fn is_name_char(c: char) -> bool {
    is_name_first(c) || c.is_ascii_digit()
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<char> {
        self.chars.get(self.pos + offset).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() == Some(c) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn eat_str(&mut self, s: &str) -> bool {
        let n = s.chars().count();
        if self.chars.len() >= self.pos + n
            && s.chars().zip(&self.chars[self.pos..]).all(|(a, b)| a == *b)
        {
            self.pos += n;
            true
        } else {
            false
        }
    }

    fn skip_blank(&mut self) {
        while self.peek().is_some_and(is_blank) {
            self.pos += 1;
        }
    }

    fn error_at(&self, pos: usize, message: &str) -> DomainError {
        DomainError::InvalidQuery {
            position: pos + 1,
            message: message.to_string(),
        }
    }

    fn error(&self, message: &str) -> DomainError {
        self.error_at(self.pos, message)
    }

    fn expect(&mut self, c: char, what: &str) -> Result<(), DomainError> {
        if self.eat(c) {
            Ok(())
        } else {
            Err(match self.peek() {
                Some(found) => self.error(&format!("expected {what}, found '{found}'")),
                None => self.error(&format!("expected {what} but the query ended")),
            })
        }
    }

    fn enter(&mut self) -> Result<(), DomainError> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(self.error(&format!(
                "query is nested more than {MAX_NESTING} levels deep"
            )));
        }
        Ok(())
    }

    fn leave(&mut self) {
        self.depth -= 1;
    }

    /// `*(S segment)`; blanks before a non-segment are left unconsumed.
    ///
    /// Also tells whether every child segment in brackets was written without
    /// blank space inside them, which a singular query requires (RFC 9535
    /// §2.3.5.1: `name-segment = "[" name-selector "]"`, `index-segment =
    /// "[" index-selector "]"`, unlike `bracketed-selection`, which allows S).
    fn segments(&mut self) -> Result<(Vec<Segment>, bool), DomainError> {
        let mut segments = Vec::new();
        let mut brackets_without_blanks = true;
        loop {
            let save = self.pos;
            self.skip_blank();
            match self.peek() {
                Some('[') => {
                    let (selectors, without_blanks) = self.bracketed()?;
                    brackets_without_blanks &= without_blanks;
                    segments.push(Segment::Child(selectors));
                }
                Some('.') if self.peek_at(1) == Some('.') => {
                    self.pos += 2;
                    let selectors = match self.peek() {
                        Some('[') => self.bracketed()?.0,
                        Some('*') => {
                            self.pos += 1;
                            vec![Selector::Wildcard]
                        }
                        Some(c) if is_name_first(c) => vec![Selector::Name(self.shorthand_name())],
                        _ => return Err(self.error("expected [, * or a member name after ..")),
                    };
                    segments.push(Segment::Descendant(selectors));
                }
                Some('.') => {
                    self.pos += 1;
                    let selector = match self.peek() {
                        Some('*') => {
                            self.pos += 1;
                            Selector::Wildcard
                        }
                        Some(c) if is_name_first(c) => Selector::Name(self.shorthand_name()),
                        _ => {
                            return Err(self.error(
                                "expected * or a member name after . (use ['name'] for other names)",
                            ));
                        }
                    };
                    segments.push(Segment::Child(vec![selector]));
                }
                _ => {
                    self.pos = save;
                    return Ok((segments, brackets_without_blanks));
                }
            }
        }
    }

    fn shorthand_name(&mut self) -> String {
        let start = self.pos;
        while self.peek().is_some_and(is_name_char) {
            self.pos += 1;
        }
        self.chars[start..self.pos].iter().collect()
    }

    /// `"[" S selector *(S "," S selector) S "]"`, and whether there was no
    /// blank space directly inside the brackets or around the commas.
    fn bracketed(&mut self) -> Result<(Vec<Selector>, bool), DomainError> {
        self.enter()?;
        self.expect('[', "[")?;
        let mut selectors = Vec::new();
        let mut without_blanks = true;
        loop {
            without_blanks &= !self.skip_any_blank();
            selectors.push(self.selector()?);
            without_blanks &= !self.skip_any_blank();
            if self.eat(',') {
                continue;
            }
            self.expect(']', "] or ,")?;
            break;
        }
        self.leave();
        Ok((selectors, without_blanks))
    }

    /// Like [`Self::skip_blank`]; returns whether anything was skipped.
    fn skip_any_blank(&mut self) -> bool {
        let start = self.pos;
        self.skip_blank();
        self.pos != start
    }

    fn selector(&mut self) -> Result<Selector, DomainError> {
        match self.peek() {
            Some('\'' | '"') => Ok(Selector::Name(self.string_literal()?)),
            Some('*') => {
                self.pos += 1;
                Ok(Selector::Wildcard)
            }
            Some('?') => {
                self.pos += 1;
                self.skip_blank();
                Ok(Selector::Filter(self.logical_or()?))
            }
            Some(c) if c == '-' || c == ':' || c.is_ascii_digit() => self.index_or_slice(),
            Some(c) => Err(self.error(&format!("unexpected '{c}' in a selector"))),
            None => Err(self.error("expected a selector but the query ended")),
        }
    }

    fn index_or_slice(&mut self) -> Result<Selector, DomainError> {
        let start = if self.peek() == Some(':') {
            None
        } else {
            Some(self.int()?)
        };
        self.skip_blank_if_followed_by(':');
        if !self.eat(':') {
            return match start {
                Some(i) => Ok(Selector::Index(i)),
                None => Err(self.error("expected an index")),
            };
        }
        self.skip_blank();
        let end = if matches!(self.peek(), Some(c) if c == '-' || c.is_ascii_digit()) {
            Some(self.int()?)
        } else {
            None
        };
        self.skip_blank_if_followed_by(':');
        let step = if self.eat(':') {
            self.skip_blank();
            if matches!(self.peek(), Some(c) if c == '-' || c.is_ascii_digit()) {
                Some(self.int()?)
            } else {
                None
            }
        } else {
            None
        };
        Ok(Selector::Slice { start, end, step })
    }

    /// Skips blanks only when `c` follows them (so `[1 ]` still works).
    fn skip_blank_if_followed_by(&mut self, c: char) {
        let save = self.pos;
        self.skip_blank();
        if self.peek() != Some(c) {
            self.pos = save;
        }
    }

    /// `"0" / (["-"] DIGIT1 *DIGIT)` within ±(2^53 − 1).
    fn int(&mut self) -> Result<i64, DomainError> {
        let start = self.pos;
        let negative = self.eat('-');
        let digits_start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        let digits: String = self.chars[digits_start..self.pos].iter().collect();
        if digits.is_empty() {
            return Err(self.error("expected digits"));
        }
        if digits.len() > 1 && digits.starts_with('0') {
            return Err(self.error_at(start, "integers must not have leading zeros"));
        }
        if negative && digits == "0" {
            return Err(self.error_at(start, "-0 is not a valid index"));
        }
        let magnitude: i64 = digits
            .parse()
            .ok()
            .filter(|n| *n <= MAX_INT)
            .ok_or_else(|| self.error_at(start, "integer is out of range (±(2^53 - 1))"))?;
        Ok(if negative { -magnitude } else { magnitude })
    }

    /// A single- or double-quoted string literal with JSON-style escapes.
    fn string_literal(&mut self) -> Result<String, DomainError> {
        let start = self.pos;
        let quote = self.peek().unwrap_or('"');
        self.pos += 1;
        let mut out = String::new();
        loop {
            let Some(c) = self.peek() else {
                return Err(self.error_at(start, "unterminated string literal"));
            };
            self.pos += 1;
            match c {
                c if c == quote => return Ok(out),
                '\\' => out.push(self.escape(quote)?),
                c if (c as u32) < 0x20 => {
                    return Err(self.error_at(
                        self.pos - 1,
                        "control characters must be escaped in string literals",
                    ));
                }
                c => out.push(c),
            }
        }
    }

    fn escape(&mut self, quote: char) -> Result<char, DomainError> {
        let at = self.pos - 1;
        let Some(c) = self.peek() else {
            return Err(self.error_at(at, "unterminated escape sequence"));
        };
        self.pos += 1;
        Ok(match c {
            'b' => '\u{08}',
            'f' => '\u{0C}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '/' => '/',
            '\\' => '\\',
            c if c == quote => c,
            'u' => {
                let high = self.hex4(at)?;
                if (0xD800..0xDC00).contains(&high) {
                    if !(self.eat('\\') && self.eat('u')) {
                        return Err(self.error_at(at, "unpaired surrogate in \\u escape"));
                    }
                    let low = self.hex4(at)?;
                    if !(0xDC00..0xE000).contains(&low) {
                        return Err(self.error_at(at, "invalid low surrogate in \\u escape"));
                    }
                    let code = 0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00);
                    char::from_u32(code).ok_or_else(|| self.error_at(at, "invalid \\u escape"))?
                } else if (0xDC00..0xE000).contains(&high) {
                    return Err(self.error_at(at, "unpaired surrogate in \\u escape"));
                } else {
                    char::from_u32(high).ok_or_else(|| self.error_at(at, "invalid \\u escape"))?
                }
            }
            other => {
                return Err(self.error_at(at, &format!("invalid escape sequence \\{other}")));
            }
        })
    }

    fn hex4(&mut self, at: usize) -> Result<u32, DomainError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let digit = self
                .peek()
                .and_then(|c| c.to_digit(16))
                .ok_or_else(|| self.error_at(at, "\\u must be followed by four hex digits"))?;
            value = value * 16 + digit;
            self.pos += 1;
        }
        Ok(value)
    }

    // --- filter expressions (RFC 9535 §2.3.5) ------------------------------

    fn logical_or(&mut self) -> Result<LogicalExpr, DomainError> {
        self.enter()?;
        let mut terms = vec![self.logical_and()?];
        loop {
            let save = self.pos;
            self.skip_blank();
            if self.eat_str("||") {
                self.skip_blank();
                terms.push(self.logical_and()?);
            } else {
                self.pos = save;
                break;
            }
        }
        self.leave();
        Ok(if terms.len() == 1 {
            terms.remove(0)
        } else {
            LogicalExpr::Or(terms)
        })
    }

    fn logical_and(&mut self) -> Result<LogicalExpr, DomainError> {
        let mut terms = vec![self.basic()?];
        loop {
            let save = self.pos;
            self.skip_blank();
            if self.eat_str("&&") {
                self.skip_blank();
                terms.push(self.basic()?);
            } else {
                self.pos = save;
                break;
            }
        }
        Ok(if terms.len() == 1 {
            terms.remove(0)
        } else {
            LogicalExpr::And(terms)
        })
    }

    fn basic(&mut self) -> Result<LogicalExpr, DomainError> {
        if self.peek() == Some('!') && self.peek_at(1) != Some('=') {
            const NOT_HINT: &str =
                "! applies to a test or a parenthesized expression; use != or !(...)";
            let not_at = self.pos;
            self.pos += 1;
            self.skip_blank();
            let inner = if self.peek() == Some('(') {
                self.paren()?
            } else {
                match self.comparable_or_test()? {
                    Operand::Test(t) => {
                        let save = self.pos;
                        self.skip_blank();
                        if self.comparison_op().is_some() {
                            return Err(self.error_at(not_at, NOT_HINT));
                        }
                        self.pos = save;
                        t
                    }
                    Operand::Comparable(_) => return Err(self.error_at(not_at, NOT_HINT)),
                }
            };
            return Ok(LogicalExpr::Not(Box::new(inner)));
        }
        if self.peek() == Some('(') {
            return self.paren();
        }
        let at = self.pos;
        let left = self.comparable_or_test()?;
        let save = self.pos;
        self.skip_blank();
        if let Some(op) = self.comparison_op() {
            self.skip_blank();
            let left = self.as_comparable(left, at)?;
            let right_at = self.pos;
            let right = self.comparable_or_test()?;
            let right = self.as_comparable(right, right_at)?;
            return Ok(LogicalExpr::Compare(left, op, right));
        }
        self.pos = save;
        match left {
            Operand::Test(t) => Ok(t),
            Operand::Comparable(Comparable::Function(f)) => Err(self.error_at(
                at,
                &format!(
                    "{}() returns a value, so it must be compared (for example {}(...) == 1)",
                    f.name(),
                    f.name()
                ),
            )),
            Operand::Comparable(_) => {
                Err(self.error_at(at, "a literal must be compared with something (==, <, …)"))
            }
        }
    }

    fn paren(&mut self) -> Result<LogicalExpr, DomainError> {
        self.expect('(', "(")?;
        self.skip_blank();
        let inner = self.logical_or()?;
        self.skip_blank();
        self.expect(')', ")")?;
        Ok(inner)
    }

    fn comparison_op(&mut self) -> Option<CmpOp> {
        for (text, op) in [
            ("==", CmpOp::Eq),
            ("!=", CmpOp::Ne),
            ("<=", CmpOp::Le),
            (">=", CmpOp::Ge),
            ("<", CmpOp::Lt),
            (">", CmpOp::Gt),
        ] {
            if self.eat_str(text) {
                return Some(op);
            }
        }
        None
    }

    fn as_comparable(&self, operand: Operand, at: usize) -> Result<Comparable, DomainError> {
        match operand {
            Operand::Comparable(c) => Ok(c),
            Operand::Test(LogicalExpr::Exists(q)) if q.is_singular() => Ok(Comparable::Query(q)),
            Operand::Test(LogicalExpr::Exists(q)) if q.has_only_name_and_index_segments() => {
                Err(self.error_at(
                    at,
                    "a compared query must not have whitespace inside its brackets (write @[0], not @[ 0 ])",
                ))
            }
            Operand::Test(_) => Err(self.error_at(
                at,
                "only singular queries (names and indexes only, like @.a[0]) can be compared",
            )),
        }
    }

    fn comparable_or_test(&mut self) -> Result<Operand, DomainError> {
        match self.peek() {
            Some('@' | '$') => Ok(Operand::Test(LogicalExpr::Exists(self.filter_query()?))),
            Some('\'' | '"') => Ok(Operand::Comparable(Comparable::Literal(JsonValue::String(
                self.string_literal()?,
            )))),
            Some(c) if c == '-' || c.is_ascii_digit() => {
                Ok(Operand::Comparable(Comparable::Literal(self.number()?)))
            }
            Some(c) if c.is_ascii_lowercase() => {
                let at = self.pos;
                let name: String = {
                    let start = self.pos;
                    while self
                        .peek()
                        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
                    {
                        self.pos += 1;
                    }
                    self.chars[start..self.pos].iter().collect()
                };
                if self.peek() == Some('(') {
                    return Ok(Operand::Comparable(Comparable::Function(
                        self.function(&name, at)?,
                    )));
                }
                match name.as_str() {
                    "true" => Ok(Operand::Comparable(Comparable::Literal(JsonValue::Bool(
                        true,
                    )))),
                    "false" => Ok(Operand::Comparable(Comparable::Literal(JsonValue::Bool(
                        false,
                    )))),
                    "null" => Ok(Operand::Comparable(Comparable::Literal(JsonValue::Null))),
                    _ => Err(self.error_at(at, &format!("unknown name '{name}'"))),
                }
            }
            Some(c) => Err(self.error(&format!("unexpected '{c}' in a filter expression"))),
            None => Err(self.error("the filter expression ended unexpectedly")),
        }
    }

    fn filter_query(&mut self) -> Result<FilterQuery, DomainError> {
        let relative = self.peek() == Some('@');
        self.pos += 1;
        let (segments, brackets_without_blanks) = self.segments()?;
        Ok(FilterQuery {
            relative,
            segments,
            brackets_without_blanks,
        })
    }

    /// `(int / "-0") [frac] [exp]`, kept as exact JSON number text.
    fn number(&mut self) -> Result<JsonValue, DomainError> {
        let start = self.pos;
        self.eat('-');
        let int_start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.pos += 1;
        }
        let int_len = self.pos - int_start;
        if int_len == 0 {
            return Err(self.error("expected a number"));
        }
        if int_len > 1 && self.chars[int_start] == '0' {
            return Err(self.error_at(start, "numbers must not have leading zeros"));
        }
        if self.peek() == Some('.') {
            self.pos += 1;
            let frac_start = self.pos;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(self.error("expected digits after the decimal point"));
            }
        }
        if matches!(self.peek(), Some('e' | 'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some('+' | '-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(self.error("expected digits in the exponent"));
            }
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        serde_json::from_str::<JsonValue>(&text)
            .map_err(|_| self.error_at(start, "invalid number literal"))
    }

    fn function(&mut self, name: &str, at: usize) -> Result<Function, DomainError> {
        self.enter()?;
        self.expect('(', "(")?;
        self.skip_blank();
        let arg_at = self.pos;
        let function = match name {
            "length" => {
                let arg = match self.comparable_or_test()? {
                    Operand::Comparable(c) => c,
                    other => self.as_comparable(other, arg_at)?,
                };
                Function::Length(Box::new(arg))
            }
            "count" | "value" => {
                let query = match self.comparable_or_test()? {
                    Operand::Test(LogicalExpr::Exists(q)) => q,
                    _ => {
                        return Err(self.error_at(
                            arg_at,
                            &format!("{name}() takes a query argument, like {name}(@.items)"),
                        ));
                    }
                };
                if name == "count" {
                    Function::Count(query)
                } else {
                    Function::Value(query)
                }
            }
            "match" | "search" => {
                return Err(self.error_at(
                    at,
                    &format!("{name}() is not supported (regular expressions are not available)"),
                ));
            }
            other => return Err(self.error_at(at, &format!("unknown function '{other}()'"))),
        };
        self.skip_blank();
        if self.peek() == Some(',') {
            return Err(self.error(&format!("{name}() takes exactly one argument")));
        }
        self.expect(')', ")")?;
        self.leave();
        Ok(function)
    }
}

/// Either side of a filter expression before its role is known.
enum Operand {
    Comparable(Comparable),
    Test(LogicalExpr),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn err(text: &str) -> (usize, String) {
        match parse(text).unwrap_err() {
            DomainError::InvalidQuery { position, message } => (position, message),
            other => panic!("unexpected error {other:?}"),
        }
    }

    #[test]
    fn accepts_rfc_examples() {
        for q in [
            "$",
            "$.store.book[*].author",
            "$..author",
            "$.store.*",
            "$.store..price",
            "$..book[2]",
            "$..book[2].author",
            "$..book[2].publisher",
            "$..book[-1]",
            "$..book[0,1]",
            "$..book[:2]",
            "$..book[?@.isbn]",
            "$..book[?@.price<10]",
            "$..*",
            "$['store']['book'][0]",
            "$[\"a\"]",
            "$[1:3]",
            "$[5:]",
            "$[1:5:2]",
            "$[5:1:-2]",
            "$[::-1]",
            "$[ 1 : 2 : 1 ]",
            "$[?@.a == 'b' && (@.c > 1 || !@.d)]",
            "$[?length(@.a) >= 2]",
            "$[?count(@.*) == 1]",
            "$[?value(@..color) == \"red\"]",
            "$[?@.a == $.b]",
            "$['\\u263A', '\\'']",
            "$.ü",
            "$ .a [0]",
            "$[?@ == -0.5e-3]",
        ] {
            parse(q).unwrap_or_else(|e| panic!("{q}: {e}"));
        }
    }

    #[test]
    fn rejects_invalid_queries_with_positions() {
        assert_eq!(err("").0, 1);
        assert_eq!(err("a.b"), (1, "a query must start with $".into()));
        assert_eq!(err("$.").0, 3);
        assert!(err("$ ").1.contains("whitespace"));
        assert_eq!(err("$.a | .b"), (5, "unexpected character '|'".into()));
        assert!(err(" $").1.contains("must start with $"));
        assert!(err("$[01]").1.contains("leading zeros"));
        assert!(err("$[-0]").1.contains("-0"));
        assert!(err("$[9007199254740992]").1.contains("out of range"));
        assert!(err("$['a]").1.contains("unterminated"));
        assert!(err("$['\\x']").1.contains("invalid escape"));
        assert!(err("$[?@.* == 1]").1.contains("singular"));
        assert!(err("$[?length(@.a)]").1.contains("must be compared"));
        assert!(err("$[?1]").1.contains("literal"));
        assert!(err("$[?match(@.a, 'x')]").1.contains("not supported"));
        assert!(err("$[?foo(@)]").1.contains("unknown function"));
        assert!(err("$[?count(1) == 1]").1.contains("query argument"));
        assert!(err("$[1").1.contains("expected ]"));
        assert!(err("$.a.b]").1.contains("unexpected character"));
        assert!(err("$..").1.contains("after .."));
        assert!(err("$[?!@.a == 1]").1.contains("!"));
    }

    #[test]
    fn limits_length_and_nesting() {
        let long = format!("$.{}", "a".repeat(MAX_QUERY_CHARS));
        assert!(err(&long).1.contains("longer than"));
        let deep = format!("$[?{}@.a{}]", "(".repeat(100), ")".repeat(100));
        assert!(err(&deep).1.contains("nested"));
    }

    #[test]
    fn singular_queries() {
        let q = parse("$[?@.a[0] == 1]").unwrap();
        let Segment::Child(sel) = &q.segments[0] else {
            panic!()
        };
        let Selector::Filter(LogicalExpr::Compare(Comparable::Query(fq), CmpOp::Eq, _)) = &sel[0]
        else {
            panic!("{q:?}")
        };
        assert!(fq.relative && fq.is_singular());
    }

    /// RFC 9535 §2.3.5.1: the segments of a singular query allow no blank
    /// space inside their brackets, unlike a bracketed selection. Regression
    /// for two cases of the JSONPath Compliance Test Suite (task 1059).
    #[test]
    fn singular_queries_reject_whitespace_inside_brackets() {
        for q in [
            "$[?@[ 0 ] == 1]",  // compliance suite: singular index segment
            "$[?@['a' ] == 1]", // compliance suite: singular name segment
            "$[?@[0 ] == 1]",
            "$[?@[ 0] == 1]",
            "$[?@[\t0] == 1]",
            "$[?@[\n'a'] == 1]",
            "$[?@[\r\n'a'\r\n] == 1]",
            "$[?@.a[ 0 ] == 1]",
            "$[?@[ 'a' ].b == 1]",
            "$[?1 == @[ 0 ]]",
            "$[?$[ 'a' ] == 1]",
            "$[?@[0] == @[ 1 ]]",
            "$[?length(@[ 'a' ]) == 1]",
        ] {
            let (_, message) = err(q);
            assert!(
                message.contains("whitespace inside its brackets"),
                "{q}: {message}"
            );
        }
        assert_eq!(err("$[?@[ 0 ] == 1]").0, 4);
        assert_eq!(err("$[?1 == @['a' ]]").0, 9);
        // Not singular for another reason: the existing message stays.
        assert!(
            err("$[?@[ 0, 1 ] == 1]")
                .1
                .contains("only singular queries")
        );
    }

    /// Blank space stays valid wherever RFC 9535 allows it.
    #[test]
    fn whitespace_stays_valid_outside_singular_query_brackets() {
        for q in [
            "$[?@[0] == 1]",
            "$[?@['a'] == 1]",
            "$[?@[\"a\"] == 1]",
            "$[?@['a b'] == 1]",
            "$[?@['a'][0].b == 1]",
            "$[?@ [0] == 1]",
            "$[?@.a [0] == 1]",
            "$[?@\t['a']\n[0] == 1]",
            "$[ ?@[0]==1 ]",
            "$[?  @[0]  ==  1  ]",
            "$[?(@[0] == 1)]",
            "$[?1 == $['a']]",
            "$[?length(@['a']) == 1]",
            // Not compared, so not required to be singular: blanks are allowed.
            "$[ 0 ]",
            "$[ 'a' , 0 ]",
            "$ [ 0 ]",
            "$..[ 0 ]",
            "$[?@[ 0 ]]",
            "$[?!@[ 'a' ]]",
            "$[?@[ 0 ] && @[ 'a' ]]",
            "$[?count(@[ 0 ]) == 1]",
            "$[?value(@[ 'a' ]) == 1]",
            "$[?@[ 0 : 1 ]]",
        ] {
            parse(q).unwrap_or_else(|e| panic!("{q}: {e}"));
        }
    }

    #[test]
    fn whitespace_inside_brackets_does_not_change_the_segments() {
        let query = |q: &str| {
            let parsed = parse(q).unwrap();
            let Segment::Child(sel) = &parsed.segments[0] else {
                panic!()
            };
            let Selector::Filter(LogicalExpr::Exists(fq)) = &sel[0] else {
                panic!("{parsed:?}")
            };
            fq.clone()
        };
        let compact = query("$[?@['a'][0]]");
        let spaced = query("$[?@[ 'a' ][ 0 ]]");
        assert_eq!(compact.segments, spaced.segments);
        assert!(compact.is_singular());
        assert!(!spaced.is_singular());
        assert!(spaced.has_only_name_and_index_segments());
        assert!(query("$[?@ ['a'] [0]]").is_singular());
    }
}
