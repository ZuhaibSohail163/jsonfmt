//! RFC 6902 JSON Patch and RFC 7396 JSON Merge Patch (Task 1130). Rules are
//! specified in docs/SPEC.md §4.12.
//!
//! * JSON Patch applies `add`, `remove`, `replace`, `move`, `copy` and `test`
//!   in order to a copy of the document. It is atomic: the first failing
//!   operation fails the whole patch and the document is returned unchanged.
//! * JSON Pointers follow RFC 6901 (`~0` is `~`, `~1` is `/`; array indexes
//!   are `0` or have no leading zero; `-` appends, for `add` only).
//! * `test` compares values like the structural diff does: numbers by exact
//!   value (`1.0` equals `1`), objects ignoring member order.
//! * A value cannot be moved into one of its own children.
//! * Work is bounded ([`MAX_PATCH_WORK`], charged before a copy is made) and
//!   the result must stay within the nesting limit. Repeated `copy` operations
//!   therefore cannot overflow the stack, and their memory is bounded: at
//!   worst about that of a maximum-size input (docs/SPEC.md §4.12).
//! * Errors name the operation index and its pointer, never values.

use super::number::values_equal;
use super::{DomainError, JsonValue};

/// Which patch format a patch document is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PatchKind {
    /// RFC 6902 JSON Patch: an array of operations.
    #[default]
    Json,
    /// RFC 7396 JSON Merge Patch: a partial document; `null` removes.
    Merge,
}

impl PatchKind {
    /// Name for messages and the GUI.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Json => "JSON Patch",
            Self::Merge => "JSON Merge Patch",
        }
    }
}

/// Upper bound on the values one patch may insert, copy or compare (counted
/// as JSON values, recursively).
pub(crate) const MAX_PATCH_WORK: u64 = 50_000_000;

/// Applies `patch` to a copy of `doc`.
///
/// # Errors
///
/// [`DomainError::Patch`] for an invalid patch document, a failing operation,
/// exhausted work budget or a result nested deeper than `max_depth`.
pub(crate) fn apply(
    doc: &JsonValue,
    patch: &JsonValue,
    kind: PatchKind,
    max_depth: usize,
) -> Result<JsonValue, DomainError> {
    match kind {
        PatchKind::Json => apply_json_patch(doc, patch, max_depth, MAX_PATCH_WORK),
        PatchKind::Merge => {
            let result = merge(doc.clone(), patch);
            if depth(&result) > max_depth {
                return Err(DomainError::Patch {
                    index: None,
                    pointer: None,
                    message: too_deep(max_depth),
                });
            }
            Ok(result)
        }
    }
}

fn too_deep(max_depth: usize) -> String {
    format!("the result would be nested deeper than the limit of {max_depth}")
}

/// RFC 7396 §2 `MergePatch(Target, Patch)`.
fn merge(target: JsonValue, patch: &JsonValue) -> JsonValue {
    let JsonValue::Object(members) = patch else {
        return patch.clone();
    };
    let mut target = match target {
        JsonValue::Object(map) => map,
        _ => serde_json::Map::new(),
    };
    for (key, value) in members {
        if value.is_null() {
            target.shift_remove(key);
        } else if let Some(slot) = target.get_mut(key) {
            let old = std::mem::take(slot);
            *slot = merge(old, value);
        } else {
            target.insert(key.clone(), merge(JsonValue::Null, value));
        }
    }
    JsonValue::Object(target)
}

struct Op<'p> {
    name: &'p str,
    path: &'p str,
    tokens: Vec<String>,
}

/// `work_limit` is [`MAX_PATCH_WORK`]; tests pass a smaller one.
fn apply_json_patch(
    doc: &JsonValue,
    patch: &JsonValue,
    max_depth: usize,
    work_limit: u64,
) -> Result<JsonValue, DomainError> {
    let JsonValue::Array(ops) = patch else {
        return Err(DomainError::Patch {
            index: None,
            pointer: None,
            message: "a JSON Patch must be an array of operations".into(),
        });
    };
    let mut result = doc.clone();
    let mut work: u64 = 0;
    for (index, raw) in ops.iter().enumerate() {
        let fail = |pointer: Option<&str>, message: String| DomainError::Patch {
            index: Some(index),
            pointer: pointer.map(str::to_string),
            message,
        };
        let JsonValue::Object(fields) = raw else {
            return Err(fail(None, "an operation must be an object".into()));
        };
        let name = match fields.get("op") {
            Some(JsonValue::String(s)) => s.as_str(),
            Some(_) => return Err(fail(None, "\"op\" must be a string".into())),
            None => return Err(fail(None, "\"op\" is missing".into())),
        };
        let path = match fields.get("path") {
            Some(JsonValue::String(s)) => s.as_str(),
            Some(_) => return Err(fail(None, "\"path\" must be a string".into())),
            None => return Err(fail(None, "\"path\" is missing".into())),
        };
        let tokens = parse_pointer(path).map_err(|m| fail(Some(path), m))?;
        let op = Op { name, path, tokens };
        let value = |budget: &mut u64| -> Result<JsonValue, DomainError> {
            let v = fields
                .get("value")
                .ok_or_else(|| fail(Some(path), "\"value\" is missing".into()))?;
            charge(budget, v, work_limit).map_err(|m| fail(Some(path), m))?;
            Ok(v.clone())
        };
        let from = || -> Result<(&str, Vec<String>), DomainError> {
            match fields.get("from") {
                Some(JsonValue::String(s)) => parse_pointer(s)
                    .map(|t| (s.as_str(), t))
                    .map_err(|m| fail(Some(s), m)),
                Some(_) => Err(fail(Some(path), "\"from\" must be a string".into())),
                None => Err(fail(Some(path), "\"from\" is missing".into())),
            }
        };
        match op.name {
            "add" => {
                let v = value(&mut work)?;
                check_depth(&op.tokens, &v, max_depth).map_err(|m| fail(Some(op.path), m))?;
                add(&mut result, &op.tokens, v).map_err(|m| fail(Some(op.path), m))?;
            }
            "remove" => {
                remove(&mut result, &op.tokens).map_err(|m| fail(Some(op.path), m))?;
            }
            "replace" => {
                let v = value(&mut work)?;
                check_depth(&op.tokens, &v, max_depth).map_err(|m| fail(Some(op.path), m))?;
                replace(&mut result, &op.tokens, v).map_err(|m| fail(Some(op.path), m))?;
            }
            "test" => {
                let v = value(&mut work)?;
                let current = get(&result, &op.tokens).map_err(|m| fail(Some(op.path), m))?;
                if !values_equal(current, &v) {
                    return Err(fail(Some(op.path), "test failed: the value differs".into()));
                }
            }
            "move" => {
                let (from_text, from_tokens) = from()?;
                if op.tokens.len() > from_tokens.len() && op.tokens.starts_with(&from_tokens) {
                    return Err(fail(
                        Some(from_text),
                        "cannot move a value into one of its own children".into(),
                    ));
                }
                if from_tokens != op.tokens {
                    let moved =
                        remove(&mut result, &from_tokens).map_err(|m| fail(Some(from_text), m))?;
                    check_depth(&op.tokens, &moved, max_depth)
                        .map_err(|m| fail(Some(op.path), m))?;
                    add(&mut result, &op.tokens, moved).map_err(|m| fail(Some(op.path), m))?;
                } else {
                    get(&result, &from_tokens).map_err(|m| fail(Some(from_text), m))?;
                }
            }
            "copy" => {
                let (from_text, from_tokens) = from()?;
                let source = get(&result, &from_tokens).map_err(|m| fail(Some(from_text), m))?;
                // Charged and checked before cloning, so a copy over the budget is never made.
                charge(&mut work, source, work_limit).map_err(|m| fail(Some(op.path), m))?;
                check_depth(&op.tokens, source, max_depth).map_err(|m| fail(Some(op.path), m))?;
                let copied = source.clone();
                add(&mut result, &op.tokens, copied).map_err(|m| fail(Some(op.path), m))?;
            }
            other => {
                return Err(fail(
                    Some(op.path),
                    format!(
                        "unknown operation \"{}\" (expected add, remove, replace, move, copy or test)",
                        super::safe_snippet(other)
                    ),
                ));
            }
        }
    }
    Ok(result)
}

/// RFC 6901 JSON Pointer → reference tokens.
fn parse_pointer(pointer: &str) -> Result<Vec<String>, String> {
    if pointer.is_empty() {
        return Ok(Vec::new());
    }
    let Some(rest) = pointer.strip_prefix('/') else {
        return Err("a JSON Pointer must be empty or start with \"/\"".into());
    };
    rest.split('/').map(unescape).collect()
}

fn unescape(token: &str) -> Result<String, String> {
    let mut out = String::with_capacity(token.len());
    let mut chars = token.chars();
    while let Some(c) = chars.next() {
        if c == '~' {
            match chars.next() {
                Some('0') => out.push('~'),
                Some('1') => out.push('/'),
                _ => return Err("invalid \"~\" escape in the JSON Pointer (use ~0 or ~1)".into()),
            }
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

/// An array index token. `-` (the end) is accepted only when `append` is set.
fn index(token: &str, len: usize, append: bool) -> Result<usize, String> {
    if token == "-" {
        return if append {
            Ok(len)
        } else {
            Err("\"-\" refers to a nonexistent array element".into())
        };
    }
    let valid = !token.is_empty()
        && token.bytes().all(|b| b.is_ascii_digit())
        && (token == "0" || !token.starts_with('0'));
    if !valid {
        return Err("an array index must be a number without leading zeros".into());
    }
    let max = if append { len } else { len.saturating_sub(1) };
    match token.parse::<usize>() {
        Ok(i) if i <= max && (append || len > 0) => Ok(i),
        _ => Err("the array index is out of bounds".into()),
    }
}

fn get<'a>(root: &'a JsonValue, tokens: &[String]) -> Result<&'a JsonValue, String> {
    let mut node = root;
    for token in tokens {
        node = match node {
            JsonValue::Object(map) => map.get(token).ok_or("the path does not exist")?,
            JsonValue::Array(items) => &items[index(token, items.len(), false)?],
            _ => return Err("the path does not exist".into()),
        };
    }
    Ok(node)
}

fn get_mut<'a>(root: &'a mut JsonValue, tokens: &[String]) -> Result<&'a mut JsonValue, String> {
    let mut node = root;
    for token in tokens {
        node = match node {
            JsonValue::Object(map) => map.get_mut(token).ok_or("the path does not exist")?,
            JsonValue::Array(items) => {
                let i = index(token, items.len(), false)?;
                &mut items[i]
            }
            _ => return Err("the path does not exist".into()),
        };
    }
    Ok(node)
}

fn add(root: &mut JsonValue, tokens: &[String], value: JsonValue) -> Result<(), String> {
    let Some((last, parents)) = tokens.split_last() else {
        *root = value;
        return Ok(());
    };
    match get_mut(root, parents)? {
        JsonValue::Object(map) => {
            map.insert(last.clone(), value);
            Ok(())
        }
        JsonValue::Array(items) => {
            let i = index(last, items.len(), true)?;
            items.insert(i, value);
            Ok(())
        }
        _ => Err("the parent is not an object or array".into()),
    }
}

fn remove(root: &mut JsonValue, tokens: &[String]) -> Result<JsonValue, String> {
    let Some((last, parents)) = tokens.split_last() else {
        return Err("cannot remove the whole document".into());
    };
    match get_mut(root, parents)? {
        JsonValue::Object(map) => map
            .shift_remove(last)
            .ok_or_else(|| "the path does not exist".into()),
        JsonValue::Array(items) => {
            let i = index(last, items.len(), false)?;
            Ok(items.remove(i))
        }
        _ => Err("the path does not exist".into()),
    }
}

fn replace(root: &mut JsonValue, tokens: &[String], value: JsonValue) -> Result<(), String> {
    *get_mut(root, tokens)? = value;
    Ok(())
}

fn charge(budget: &mut u64, value: &JsonValue, limit: u64) -> Result<(), String> {
    *budget += count(value);
    if *budget > limit {
        return Err(format!(
            "the patch inserts, copies or compares more than {} values",
            super::query::group_thousands(limit)
        ));
    }
    Ok(())
}

fn check_depth(tokens: &[String], value: &JsonValue, max_depth: usize) -> Result<(), String> {
    if tokens.len() + depth(value) > max_depth {
        return Err(too_deep(max_depth));
    }
    Ok(())
}

/// Number of JSON values in `value`, itself included.
fn count(value: &JsonValue) -> u64 {
    1 + match value {
        JsonValue::Array(items) => items.iter().map(count).sum(),
        JsonValue::Object(map) => map.values().map(count).sum(),
        _ => 0,
    }
}

/// Nesting depth of arrays and objects (`[]` is 1, a scalar 0).
fn depth(value: &JsonValue) -> usize {
    match value {
        JsonValue::Array(items) => 1 + items.iter().map(depth).max().unwrap_or(0),
        JsonValue::Object(map) => 1 + map.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> JsonValue {
        serde_json::from_str(s).unwrap()
    }

    fn patch(doc: &str, ops: &str) -> Result<JsonValue, DomainError> {
        apply(&v(doc), &v(ops), PatchKind::Json, 100)
    }

    fn merge_patch(doc: &str, p: &str) -> JsonValue {
        apply(&v(doc), &v(p), PatchKind::Merge, 100).unwrap()
    }

    /// RFC 6902 Appendix A examples.
    #[test]
    fn rfc_6902_appendix_a() {
        let ok = [
            // A.1 – A.10
            (
                r#"{"foo":"bar"}"#,
                r#"[{"op":"add","path":"/baz","value":"qux"}]"#,
                r#"{"foo":"bar","baz":"qux"}"#,
            ),
            (
                r#"{"foo":["bar","baz"]}"#,
                r#"[{"op":"add","path":"/foo/1","value":"qux"}]"#,
                r#"{"foo":["bar","qux","baz"]}"#,
            ),
            (
                r#"{"baz":"qux","foo":"bar"}"#,
                r#"[{"op":"remove","path":"/baz"}]"#,
                r#"{"foo":"bar"}"#,
            ),
            (
                r#"{"foo":["bar","qux","baz"]}"#,
                r#"[{"op":"remove","path":"/foo/1"}]"#,
                r#"{"foo":["bar","baz"]}"#,
            ),
            (
                r#"{"baz":"qux","foo":"bar"}"#,
                r#"[{"op":"replace","path":"/baz","value":"boo"}]"#,
                r#"{"baz":"boo","foo":"bar"}"#,
            ),
            (
                r#"{"foo":{"bar":"baz","waldo":"fred"},"qux":{"corge":"grault"}}"#,
                r#"[{"op":"move","from":"/foo/waldo","path":"/qux/thud"}]"#,
                r#"{"foo":{"bar":"baz"},"qux":{"corge":"grault","thud":"fred"}}"#,
            ),
            (
                r#"{"foo":["all","grass","cows","eat"]}"#,
                r#"[{"op":"move","from":"/foo/1","path":"/foo/3"}]"#,
                r#"{"foo":["all","cows","eat","grass"]}"#,
            ),
            (
                r#"{"baz":"qux","foo":["a",2,"c"]}"#,
                r#"[{"op":"test","path":"/baz","value":"qux"},{"op":"test","path":"/foo/1","value":2}]"#,
                r#"{"baz":"qux","foo":["a",2,"c"]}"#,
            ),
            (
                r#"{"foo":"bar"}"#,
                r#"[{"op":"add","path":"/child","value":{"grandchild":{}}}]"#,
                r#"{"foo":"bar","child":{"grandchild":{}}}"#,
            ),
            (
                r#"{"foo":"bar"}"#,
                r#"[{"op":"add","path":"/baz","value":"qux","xyz":123}]"#,
                r#"{"foo":"bar","baz":"qux"}"#,
            ),
            // A.14 escape ordering, A.16 adding an array value
            (
                r#"{"/":9,"~1":10}"#,
                r#"[{"op":"test","path":"/~01","value":10}]"#,
                r#"{"/":9,"~1":10}"#,
            ),
            (
                r#"{"foo":["bar"]}"#,
                r#"[{"op":"add","path":"/foo/-","value":["abc","def"]}]"#,
                r#"{"foo":["bar",["abc","def"]]}"#,
            ),
        ];
        for (doc, ops, want) in ok {
            assert_eq!(patch(doc, ops).unwrap(), v(want), "{ops}");
        }
        // A.9 failing test, A.12 adding to a nonexistent target, A.13 invalid
        // (here: unknown) operation, A.15 comparing strings and numbers.
        let failing = [
            (
                r#"{"baz":"qux"}"#,
                r#"[{"op":"test","path":"/baz","value":"bar"}]"#,
                0,
            ),
            (
                r#"{"foo":"bar"}"#,
                r#"[{"op":"add","path":"/baz/bat","value":"qux"}]"#,
                0,
            ),
            (
                r#"{"/":9,"~1":10}"#,
                r#"[{"op":"test","path":"/~01","value":"10"}]"#,
                0,
            ),
            (
                r#"{}"#,
                r#"[{"op":"add","path":"/a","value":1},{"op":"frobnicate","path":"/a"}]"#,
                1,
            ),
        ];
        for (doc, ops, at) in failing {
            match patch(doc, ops) {
                Err(DomainError::Patch { index, .. }) => assert_eq!(index, Some(at), "{ops}"),
                other => panic!("{ops}: {other:?}"),
            }
        }
    }

    #[test]
    fn atomic_and_error_messages_name_index_and_pointer_only() {
        let doc = v(r#"{"secret":"s3cr3t","a":[1]}"#);
        let ops =
            v(r#"[{"op":"remove","path":"/secret"},{"op":"replace","path":"/a/5","value":"x"}]"#);
        let err = apply(&doc, &ops, PatchKind::Json, 100).unwrap_err();
        assert_eq!(
            err.to_string(),
            "cannot apply patch: operation 1 (\"/a/5\"): the array index is out of bounds"
        );
        assert!(!err.to_string().contains("s3cr3t"));
        // The input is untouched (the patch works on a copy).
        assert_eq!(doc["secret"], "s3cr3t");
    }

    #[test]
    fn pointers_and_indexes() {
        assert_eq!(parse_pointer("").unwrap(), Vec::<String>::new());
        assert_eq!(parse_pointer("/a~1b/~0/").unwrap(), ["a/b", "~", ""]);
        assert!(parse_pointer("a").is_err());
        assert!(parse_pointer("/a~2").is_err());
        assert!(parse_pointer("/a~").is_err());
        assert_eq!(index("0", 1, false), Ok(0));
        assert_eq!(index("-", 3, true), Ok(3));
        assert_eq!(index("3", 3, true), Ok(3));
        for (bad, append) in [
            ("01", true),
            ("-", false),
            ("3", false),
            ("", true),
            ("+1", true),
            ("0", false),
        ] {
            let len = if bad == "0" { 0 } else { 3 };
            assert!(index(bad, len, append).is_err(), "{bad}");
        }
    }

    #[test]
    fn whole_document_operations() {
        assert_eq!(
            patch("1", r#"[{"op":"replace","path":"","value":[2]}]"#).unwrap(),
            v("[2]")
        );
        assert_eq!(
            patch("1", r#"[{"op":"add","path":"","value":{}}]"#).unwrap(),
            v("{}")
        );
        assert!(patch("1", r#"[{"op":"remove","path":""}]"#).is_err());
        assert_eq!(patch("[1]", "[]").unwrap(), v("[1]"));
    }

    #[test]
    fn move_copy_and_test_rules() {
        let err = patch(
            r#"{"a":{"b":1}}"#,
            r#"[{"op":"move","from":"/a","path":"/a/b/c"}]"#,
        )
        .unwrap_err();
        assert!(err.to_string().contains("its own children"), "{err}");
        assert_eq!(
            patch(r#"{"a":1}"#, r#"[{"op":"move","from":"/a","path":"/a"}]"#).unwrap(),
            v(r#"{"a":1}"#)
        );
        assert_eq!(
            patch(r#"{"a":[1]}"#, r#"[{"op":"copy","from":"/a","path":"/b"}]"#).unwrap(),
            v(r#"{"a":[1],"b":[1]}"#)
        );
        // Numbers compare by value, objects ignore member order.
        assert!(patch(r#"{"n":1.0,"o":{"x":1,"y":2}}"#, r#"[{"op":"test","path":"/n","value":1},{"op":"test","path":"/o","value":{"y":2,"x":1}}]"#).is_ok());
        for (ops, message) in [
            (r#"{}"#, "a JSON Patch must be an array"),
            (r#"[1]"#, "must be an object"),
            (r#"[{"path":"/a"}]"#, "\"op\" is missing"),
            (r#"[{"op":"add"}]"#, "\"path\" is missing"),
            (r#"[{"op":"add","path":"/a"}]"#, "\"value\" is missing"),
            (r#"[{"op":"copy","path":"/a"}]"#, "\"from\" is missing"),
            (r#"[{"op":1,"path":"/a"}]"#, "\"op\" must be a string"),
        ] {
            let err = patch("{}", ops).unwrap_err();
            assert!(err.to_string().contains(message), "{ops}: {err}");
        }
    }

    #[test]
    fn repeated_copies_are_bounded() {
        // Each copy nests the document one level deeper; the depth limit stops it.
        let ops: Vec<String> = (0..150)
            .map(|_| r#"{"op":"copy","from":"","path":"/a"}"#.to_string())
            .collect();
        let err = patch(r#"{"a":1}"#, &format!("[{}]", ops.join(","))).unwrap_err();
        assert!(matches!(err, DomainError::Patch { .. }), "{err}");
        // Doubling copies are stopped by the work budget, here 10,000 values:
        // reaching the real MAX_PATCH_WORK this way needs about 3 GB, too much for
        // a test on a CI runner. Each copy appends /x to itself, so the charges
        // are 9, 18, 36, ... 4,608 (cumulative 9,207); the copy at index 10
        // (9,216 values) goes over and is refused before it is cloned.
        let doubling = vec![r#"{"op":"copy","from":"/x","path":"/x/-"}"#; 40];
        let doc: JsonValue = serde_json::from_str(r#"{"x":[1,2,3,4,5,6,7,8]}"#).unwrap();
        let ops: JsonValue = serde_json::from_str(&format!("[{}]", doubling.join(","))).unwrap();
        let err = apply_json_patch(&doc, &ops, 1_000, 10_000).unwrap_err();
        assert!(
            matches!(
                &err,
                DomainError::Patch {
                    index: Some(10),
                    ..
                }
            ),
            "{err}"
        );
        assert!(
            err.to_string()
                .contains("copies or compares more than 10,000 values"),
            "{err}"
        );
    }

    /// RFC 7396 Appendix A.
    #[test]
    fn rfc_7396_appendix_a() {
        let cases = [
            (r#"{"a":"b"}"#, r#"{"a":"c"}"#, r#"{"a":"c"}"#),
            (r#"{"a":"b"}"#, r#"{"b":"c"}"#, r#"{"a":"b","b":"c"}"#),
            (r#"{"a":"b"}"#, r#"{"a":null}"#, r#"{}"#),
            (r#"{"a":"b","b":"c"}"#, r#"{"a":null}"#, r#"{"b":"c"}"#),
            (r#"{"a":["b"]}"#, r#"{"a":"c"}"#, r#"{"a":"c"}"#),
            (r#"{"a":"c"}"#, r#"{"a":["b"]}"#, r#"{"a":["b"]}"#),
            (
                r#"{"a":{"b":"c"}}"#,
                r#"{"a":{"b":"d","c":null}}"#,
                r#"{"a":{"b":"d"}}"#,
            ),
            (r#"{"a":[{"b":"c"}]}"#, r#"{"a":[1]}"#, r#"{"a":[1]}"#),
            (r#"["a","b"]"#, r#"["c","d"]"#, r#"["c","d"]"#),
            (r#"{"a":"b"}"#, r#"["c"]"#, r#"["c"]"#),
            (r#"{"a":"foo"}"#, r#"null"#, r#"null"#),
            (r#"{"a":"foo"}"#, r#""bar""#, r#""bar""#),
            (r#"{"e":null}"#, r#"{"a":1}"#, r#"{"e":null,"a":1}"#),
            (r#"[1,2]"#, r#"{"a":"b","c":null}"#, r#"{"a":"b"}"#),
            (
                r#"{}"#,
                r#"{"a":{"bb":{"ccc":null}}}"#,
                r#"{"a":{"bb":{}}}"#,
            ),
        ];
        for (doc, p, want) in cases {
            assert_eq!(merge_patch(doc, p), v(want), "{doc} + {p}");
        }
        // Member order of the target is kept; new members are appended.
        let merged = merge_patch(r#"{"z":1,"a":2}"#, r#"{"z":3,"m":4}"#);
        let keys: Vec<&String> = merged.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["z", "a", "m"]);
        let err = apply(&v("{}"), &v(r#"{"a":{"b":{"c":1}}}"#), PatchKind::Merge, 2).unwrap_err();
        assert!(
            err.to_string()
                .contains("nested deeper than the limit of 2")
        );
    }
}
