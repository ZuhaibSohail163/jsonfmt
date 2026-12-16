//! Redaction of sensitive values (Task 1131). Rules are specified in
//! docs/SPEC.md §4.13.
//!
//! * A *key* rule matches object members with that name at any depth
//!   (ASCII and Unicode case-insensitively by default); the member's whole
//!   value, including any subtree, is replaced.
//! * A *path* rule is an RFC 9535 JSONPath query; every node it selects is
//!   replaced (`$` replaces the whole document).
//! * The replacement is a JSON string (default `[REDACTED]`).
//! * Overlaps are deterministic: when one target lies inside another, only
//!   the outer one is replaced and counted. The count is the number of
//!   distinct locations replaced.
//! * Redaction is best-effort: it changes exactly the matched locations.
//!   Values elsewhere (for example a secret inside a free-text field) stay.

use super::query::{Location, select_locations};
use super::{DomainError, FormatOptions, JsonPathQuery, JsonValue};

/// The default replacement text.
pub const DEFAULT_REPLACEMENT: &str = "[REDACTED]";

/// What to redact and how (docs/SPEC.md §4.13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactOptions {
    /// Member names to redact at any depth.
    pub keys: Vec<String>,
    /// JSONPath queries whose matches are redacted.
    pub paths: Vec<JsonPathQuery>,
    /// The string that replaces each redacted value.
    pub replacement: String,
    /// Match `keys` exactly instead of case-insensitively.
    pub case_sensitive: bool,
    /// Indentation and key order of the output.
    pub format: FormatOptions,
}

impl Default for RedactOptions {
    fn default() -> Self {
        Self {
            keys: Vec::new(),
            paths: Vec::new(),
            replacement: DEFAULT_REPLACEMENT.into(),
            case_sensitive: false,
            format: FormatOptions::default(),
        }
    }
}

/// Redacted JSON and how many values were replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedactReport {
    /// The redacted document as pretty JSON.
    pub text: String,
    /// Number of distinct locations replaced.
    pub redacted: usize,
}

/// Replaces every matched location in `value` (rules in the module docs) and
/// returns the number of locations replaced.
///
/// # Errors
///
/// [`DomainError::InvalidOption`] when no key or path is given, and
/// [`DomainError::QueryLimit`] from a JSONPath rule.
pub(crate) fn redact(value: &mut JsonValue, options: &RedactOptions) -> Result<usize, DomainError> {
    if options.keys.is_empty() && options.paths.is_empty() {
        return Err(DomainError::InvalidOption {
            option: "redact".into(),
            value: String::new(),
            reason: "give at least one key or JSONPath to redact".into(),
        });
    }
    let keys: Vec<String> = options
        .keys
        .iter()
        .map(|k| normalize(k, options.case_sensitive))
        .collect();
    let mut targets = Vec::new();
    if !keys.is_empty() {
        collect_keys(
            value,
            &keys,
            options.case_sensitive,
            &mut Vec::new(),
            &mut targets,
        );
    }
    for query in &options.paths {
        targets.extend(select_locations(query, value)?);
    }
    targets.sort();
    targets.dedup();
    // Sorted lexicographically, every descendant of a target directly
    // follows it, so comparing with the last kept target finds overlaps.
    let mut kept: Vec<Vec<Location>> = Vec::new();
    for target in targets {
        if kept.last().is_some_and(|outer| target.starts_with(outer)) {
            continue;
        }
        kept.push(target);
    }
    for target in &kept {
        if let Some(slot) = locate_mut(value, target) {
            *slot = JsonValue::String(options.replacement.clone());
        }
    }
    Ok(kept.len())
}

fn normalize(key: &str, case_sensitive: bool) -> String {
    if case_sensitive {
        key.to_string()
    } else {
        key.to_lowercase()
    }
}

fn collect_keys(
    value: &JsonValue,
    keys: &[String],
    case_sensitive: bool,
    path: &mut Vec<Location>,
    out: &mut Vec<Vec<Location>>,
) {
    match value {
        JsonValue::Object(map) => {
            for (name, child) in map {
                path.push(Location::Name(name.clone()));
                if keys.contains(&normalize(name, case_sensitive)) {
                    out.push(path.clone());
                } else {
                    collect_keys(child, keys, case_sensitive, path, out);
                }
                path.pop();
            }
        }
        JsonValue::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                path.push(Location::Index(i));
                collect_keys(child, keys, case_sensitive, path, out);
                path.pop();
            }
        }
        _ => {}
    }
}

fn locate_mut<'a>(value: &'a mut JsonValue, path: &[Location]) -> Option<&'a mut JsonValue> {
    let mut node = value;
    for step in path {
        node = match (node, step) {
            (JsonValue::Object(map), Location::Name(n)) => map.get_mut(n)?,
            (JsonValue::Array(items), Location::Index(i)) => items.get_mut(*i)?,
            _ => return None,
        };
    }
    Some(node)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(doc: &str, keys: &[&str], paths: &[&str], case_sensitive: bool) -> (JsonValue, usize) {
        let mut value: JsonValue = serde_json::from_str(doc).unwrap();
        let options = RedactOptions {
            keys: keys.iter().map(|k| k.to_string()).collect(),
            paths: paths
                .iter()
                .map(|p| JsonPathQuery::parse(p).unwrap())
                .collect(),
            case_sensitive,
            ..RedactOptions::default()
        };
        let n = redact(&mut value, &options).unwrap();
        (value, n)
    }

    fn v(s: &str) -> JsonValue {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn keys_at_any_depth_case_insensitive_by_default() {
        let doc =
            r#"{"Password":"a","user":{"password":{"x":1}},"list":[{"PASSWORD":2},{"other":3}]}"#;
        let (out, n) = run(doc, &["password"], &[], false);
        assert_eq!(n, 3);
        assert_eq!(
            out,
            v(
                r#"{"Password":"[REDACTED]","user":{"password":"[REDACTED]"},"list":[{"PASSWORD":"[REDACTED]"},{"other":3}]}"#
            )
        );
        let (_, n) = run(doc, &["password"], &[], true);
        assert_eq!(n, 1);
        // Unicode case folding: "ÄPFEL" matches "äpfel".
        assert_eq!(run(r#"{"ÄPFEL":1}"#, &["äpfel"], &[], false).1, 1);
    }

    #[test]
    fn paths_and_overlaps_are_deterministic() {
        let doc = r#"{"a":{"token":"t","b":[1,2,3]},"c":"x"}"#;
        // The key match $.a.token lies inside the path match $.a: counted once.
        let (out, n) = run(doc, &["token"], &["$.a", "$.a.b[0]"], false);
        assert_eq!(n, 1);
        assert_eq!(out, v(r#"{"a":"[REDACTED]","c":"x"}"#));
        // Duplicated selections count once.
        let (out, n) = run(doc, &[], &["$.a.b[0]", "$.a.b[0,0]", "$..b[2]"], false);
        assert_eq!(n, 2);
        assert_eq!(out["a"]["b"], v(r#"["[REDACTED]",2,"[REDACTED]"]"#));
        // The whole document.
        let (out, n) = run(doc, &[], &["$"], false);
        assert_eq!((out, n), (JsonValue::String("[REDACTED]".into()), 1));
        // No match is not an error.
        assert_eq!(run(doc, &["nope"], &["$.zzz"], false).1, 0);
    }

    #[test]
    fn replacement_and_validation() {
        let mut value = v(r#"{"k":1}"#);
        let options = RedactOptions {
            keys: vec!["k".into()],
            replacement: "***".into(),
            ..RedactOptions::default()
        };
        assert_eq!(redact(&mut value, &options), Ok(1));
        assert_eq!(value, v(r#"{"k":"***"}"#));
        let err = redact(&mut value, &RedactOptions::default()).unwrap_err();
        assert!(matches!(err, DomainError::InvalidOption { .. }));
    }
}
