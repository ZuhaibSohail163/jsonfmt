//! Exact comparison of JSON numbers by value.
//!
//! The value model keeps every number's source text (docs/SPEC.md §2.1), so
//! `1`, `1.0`, `10e-1` and `1E0` are different texts for the same value.
//! Query filters (Task 1059) and the structural diff (Task 1060) compare
//! numbers by value. Converting to `f64` would be lossy for long integers and
//! decimals, so this compares the decimal digits exactly instead.

use std::cmp::Ordering;

use super::JsonValue;

/// A JSON number in normalized scientific form: `0.d1d2… × 10^exponent`.
#[derive(Debug, PartialEq, Eq)]
struct Decimal {
    negative: bool,
    /// Significant digits without leading or trailing zeros; empty for zero.
    digits: Vec<u8>,
    exponent: i64,
}

/// Exponents beyond this are clamped; no real document needs more, and the
/// comparison stays correct for every number within ±10^(10^15).
const MAX_EXPONENT: i64 = 1_000_000_000_000_000;

impl Decimal {
    /// Parses JSON number text (`-12.5e3`). Input is assumed valid JSON number
    /// syntax; anything unexpected is treated as zero digits.
    fn parse(text: &str) -> Self {
        let (negative, rest) = match text.strip_prefix('-') {
            Some(r) => (true, r),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let (mantissa, exp_text) = match rest.find(['e', 'E']) {
            Some(i) => (&rest[..i], &rest[i + 1..]),
            None => (rest, ""),
        };
        let (int_part, frac_part) = mantissa.split_once('.').unwrap_or((mantissa, ""));
        let mut exponent = parse_exponent(exp_text);
        let mut digits: Vec<u8> = int_part
            .bytes()
            .chain(frac_part.bytes())
            .filter(u8::is_ascii_digit)
            .map(|b| b - b'0')
            .collect();
        // value = 0.<int_part><frac_part> × 10^(exp + len(int_part))
        exponent = exponent.saturating_add(i64::try_from(int_part.len()).unwrap_or(MAX_EXPONENT));
        let leading = digits.iter().take_while(|d| **d == 0).count();
        digits.drain(..leading);
        exponent = exponent.saturating_sub(i64::try_from(leading).unwrap_or(MAX_EXPONENT));
        while digits.last() == Some(&0) {
            digits.pop();
        }
        if digits.is_empty() {
            // All zeros: -0 equals 0.
            return Self {
                negative: false,
                digits,
                exponent: 0,
            };
        }
        Self {
            negative,
            digits,
            exponent: exponent.clamp(-MAX_EXPONENT, MAX_EXPONENT),
        }
    }

    fn magnitude_cmp(&self, other: &Self) -> Ordering {
        match (self.digits.is_empty(), other.digits.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => self
                .exponent
                .cmp(&other.exponent)
                .then_with(|| self.digits.cmp(&other.digits)),
        }
    }
}

fn parse_exponent(text: &str) -> i64 {
    let (negative, digits) = match text.strip_prefix('-') {
        Some(d) => (true, d),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let mut value: i64 = 0;
    for b in digits.bytes().filter(u8::is_ascii_digit) {
        value = value.saturating_mul(10).saturating_add(i64::from(b - b'0'));
        if value > MAX_EXPONENT {
            value = MAX_EXPONENT;
            break;
        }
    }
    if negative { -value } else { value }
}

/// Compares two JSON number texts by numeric value, exactly (`"1.0"` equals
/// `"1"`).
pub(crate) fn compare_number_text(a: &str, b: &str) -> Ordering {
    let (a, b) = (Decimal::parse(a), Decimal::parse(b));
    match (a.negative, b.negative) {
        (false, true) => Ordering::Greater,
        (true, false) => Ordering::Less,
        (false, false) => a.magnitude_cmp(&b),
        (true, true) => b.magnitude_cmp(&a),
    }
}

/// Deep equality of JSON values in the sense of RFC 9535 §2.3.5.2.2 and the
/// structural diff: numbers compare by value, objects ignore member order.
pub(crate) fn values_equal(a: &JsonValue, b: &JsonValue) -> bool {
    match (a, b) {
        (JsonValue::Number(x), JsonValue::Number(y)) => {
            compare_number_text(&x.to_string(), &y.to_string()) == Ordering::Equal
        }
        (JsonValue::Array(x), JsonValue::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| values_equal(p, q))
        }
        (JsonValue::Object(x), JsonValue::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, v)| y.get(k).is_some_and(|w| values_equal(v, w)))
        }
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_values_with_different_text() {
        for (a, b) in [
            ("1", "1.0"),
            ("1", "1e0"),
            ("10", "1E1"),
            ("0.5", "5e-1"),
            ("-0", "0"),
            ("0.000", "0e10"),
            ("100", "1.00e2"),
            ("18446744073709551616", "1.8446744073709551616e19"),
        ] {
            assert_eq!(compare_number_text(a, b), Ordering::Equal, "{a} vs {b}");
        }
    }

    #[test]
    fn ordering_is_exact() {
        for (a, b) in [
            ("1", "2"),
            ("-2", "-1"),
            ("-1", "0"),
            ("0", "1e-400"),
            ("0.1", "0.11"),
            ("9007199254740992", "9007199254740993"), // not distinguishable as f64
            ("1e400", "1e401"),
            ("-1e401", "-1e400"),
            (
                "123456789012345678901234567890.1",
                "123456789012345678901234567890.2",
            ),
        ] {
            assert_eq!(compare_number_text(a, b), Ordering::Less, "{a} < {b}");
            assert_eq!(compare_number_text(b, a), Ordering::Greater, "{b} > {a}");
        }
    }

    #[test]
    fn huge_exponents_do_not_overflow() {
        assert_eq!(
            compare_number_text("1e99999999999999999999999", "1e9"),
            Ordering::Greater
        );
        assert_eq!(
            compare_number_text("1e-99999999999999999999999", "0"),
            Ordering::Greater
        );
    }

    #[test]
    fn deep_equality_ignores_member_order_and_number_spelling() {
        let a: JsonValue = serde_json::from_str(r#"{"a":[1,{"b":2.0}],"c":null}"#).unwrap();
        let b: JsonValue = serde_json::from_str(r#"{"c":null,"a":[1.0,{"b":2}]}"#).unwrap();
        assert!(values_equal(&a, &b));
        let c: JsonValue = serde_json::from_str(r#"{"c":null,"a":[{"b":2},1]}"#).unwrap();
        assert!(!values_equal(&a, &c), "array order matters");
        assert!(!values_equal(&JsonValue::Null, &JsonValue::Bool(false)));
    }
}
