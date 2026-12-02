//! Read-only outline of a parsed document for tree views (Task 1061).
//!
//! Front ends ask for one window of children at a time ([`children`]), so a
//! view never has to materialize a node with a million members. Values are
//! summarized by [`preview`] with bounded length. Nothing here mutates or
//! copies the document.

use super::serialize::{to_compact, write_json_string};
use super::{JsonValue, ValueKind};

/// How a child is addressed within its parent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChildKey<'a> {
    /// Object member name.
    Name(&'a str),
    /// Array index.
    Index(usize),
}

/// One child of an object or array.
#[derive(Debug, Clone, Copy)]
pub struct OutlineChild<'a> {
    /// Member name or index.
    pub key: ChildKey<'a>,
    /// The child value.
    pub value: &'a JsonValue,
}

/// Number of direct children (members or elements; 0 for scalars).
pub fn child_count(value: &JsonValue) -> usize {
    match value {
        JsonValue::Object(map) => map.len(),
        JsonValue::Array(items) => items.len(),
        _ => 0,
    }
}

/// Up to `limit` children starting at position `start`, in document order.
pub fn children(value: &JsonValue, start: usize, limit: usize) -> Vec<OutlineChild<'_>> {
    match value {
        JsonValue::Object(map) => map
            .iter()
            .skip(start)
            .take(limit)
            .map(|(k, v)| OutlineChild {
                key: ChildKey::Name(k),
                value: v,
            })
            .collect(),
        JsonValue::Array(items) => items
            .iter()
            .enumerate()
            .skip(start)
            .take(limit)
            .map(|(i, v)| OutlineChild {
                key: ChildKey::Index(i),
                value: v,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// The `n`-th child (document order), if any.
pub fn child_at(value: &JsonValue, n: usize) -> Option<OutlineChild<'_>> {
    children(value, n, 1).into_iter().next()
}

/// A one-line summary of `value`, at most `max_chars` characters (plus `…`):
/// scalars as compact JSON (`"text"`, `12.50`, `true`, `null`), containers as
/// a count (`{3 members}`, `[0 items]`).
pub fn preview(value: &JsonValue, max_chars: usize) -> String {
    let text = match value {
        JsonValue::Object(map) => {
            let n = map.len();
            format!("{{{n} member{}}}", if n == 1 { "" } else { "s" })
        }
        JsonValue::Array(items) => {
            let n = items.len();
            format!("[{n} item{}]", if n == 1 { "" } else { "s" })
        }
        scalar => to_compact(scalar, false),
    };
    truncate(&text, max_chars)
}

/// The label of a child key as shown in a tree: names as JSON strings when
/// they need quoting (empty, spaces, control characters), indexes as `[i]`.
pub fn key_label(key: ChildKey<'_>, max_chars: usize) -> String {
    match key {
        ChildKey::Index(i) => format!("[{i}]"),
        ChildKey::Name(name) => {
            let plain = !name.is_empty()
                && name
                    .chars()
                    .all(|c| !c.is_control() && !c.is_whitespace() && c != '"');
            if plain {
                truncate(name, max_chars)
            } else {
                let mut quoted = String::new();
                write_json_string(&mut quoted, name);
                truncate(&quoted, max_chars)
            }
        }
    }
}

/// The JSON type of `value` (re-exported convenience for tree rows).
pub fn kind(value: &JsonValue) -> ValueKind {
    ValueKind::of(value)
}

fn truncate(text: &str, max_chars: usize) -> String {
    match text.char_indices().nth(max_chars) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> JsonValue {
        serde_json::from_str(s).unwrap()
    }

    #[test]
    fn windows_of_children_in_document_order() {
        let doc = v(r#"{"b":1,"a":[10,20,30],"c":{}}"#);
        assert_eq!(child_count(&doc), 3);
        let keys: Vec<ChildKey<'_>> = children(&doc, 1, 5).iter().map(|c| c.key).collect();
        assert_eq!(keys, [ChildKey::Name("a"), ChildKey::Name("c")]);
        let arr = &doc["a"];
        let window: Vec<String> = children(arr, 1, 1)
            .iter()
            .map(|c| format!("{:?}={}", c.key, c.value))
            .collect();
        assert_eq!(window, ["Index(1)=20"]);
        assert!(children(&v("1"), 0, 10).is_empty());
        assert_eq!(child_count(&v("\"x\"")), 0);
        assert_eq!(child_at(&doc, 2).unwrap().key, ChildKey::Name("c"));
        assert!(child_at(&doc, 3).is_none());
    }

    #[test]
    fn previews_are_bounded() {
        assert_eq!(preview(&v(r#"{"a":1}"#), 40), "{1 member}");
        assert_eq!(preview(&v("[]"), 40), "[0 items]");
        assert_eq!(preview(&v("[1,2]"), 40), "[2 items]");
        assert_eq!(preview(&v("12.50"), 40), "12.50");
        assert_eq!(preview(&v("\"a\\nb\""), 40), "\"a\\nb\"");
        assert_eq!(preview(&v("null"), 40), "null");
        assert_eq!(
            preview(&v(&format!("\"{}\"", "x".repeat(100))), 10),
            "\"xxxxxxxxx…"
        );
        assert_eq!(kind(&v("true")), ValueKind::Boolean);
    }

    #[test]
    fn key_labels() {
        assert_eq!(key_label(ChildKey::Index(3), 20), "[3]");
        assert_eq!(key_label(ChildKey::Name("name"), 20), "name");
        assert_eq!(key_label(ChildKey::Name(""), 20), "\"\"");
        assert_eq!(key_label(ChildKey::Name("a b"), 20), "\"a b\"");
        assert_eq!(key_label(ChildKey::Name("x\ny"), 20), "\"x\\ny\"");
        assert_eq!(key_label(ChildKey::Name("é"), 20), "é");
        assert_eq!(key_label(ChildKey::Name("abcdef"), 3), "abc…");
    }
}
