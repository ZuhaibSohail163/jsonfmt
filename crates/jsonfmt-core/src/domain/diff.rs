//! Structural comparison of two JSON documents (Task 1060). Rules are
//! specified in docs/SPEC.md §4.8.
//!
//! * Objects are compared by member name; member **order is not significant**.
//! * Arrays are compared **by position**: element `i` of one side with
//!   element `i` of the other; extra elements are added or removed at the end.
//!   An insertion at the front therefore shows as changes plus one addition.
//!   This keeps the work linear and the result predictable for large inputs.
//! * Scalars are equal when their JSON values are equal; numbers compare by
//!   value (`1` equals `1.0`).
//! * A member that is missing on one side is *added*/*removed*; a member that
//!   is `null` on one side and something else on the other is *changed*.
//!
//! The result is a list of [`Difference`]s, rendered as readable text or as an
//! RFC 6902 JSON Patch that turns the left document into the right one.

use std::fmt::Write as _;

use super::json_path::push_normalized_name;
use super::number::values_equal;
use super::serialize::{to_compact, to_pretty};
use super::{FormatOptions, IndentStyle, JsonValue, ValueKind};

/// One step in the location of a difference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffStep {
    /// Object member name.
    Key(String),
    /// Array index.
    Index(usize),
}

/// What happened at one location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffKind {
    /// Present only in the right document.
    Added {
        /// The right value.
        new: JsonValue,
    },
    /// Present only in the left document.
    Removed {
        /// The left value.
        old: JsonValue,
    },
    /// Present on both sides with different values (possibly of different types).
    Changed {
        /// The left value.
        old: JsonValue,
        /// The right value.
        new: JsonValue,
    },
}

/// One structural difference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    /// Location from the root (empty for the root itself).
    pub path: Vec<DiffStep>,
    /// What changed there.
    pub kind: DiffKind,
}

/// How a comparison is rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DiffFormat {
    /// One line per difference plus a summary (for people).
    #[default]
    Text,
    /// RFC 6902 JSON Patch; each operation also carries the left value as
    /// `old` (ignored by patch processors).
    JsonPatch,
}

impl DiffFormat {
    /// Identifier used by the CLI (`--format text`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::JsonPatch => "json-patch",
        }
    }
}

/// Options for rendering a comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DiffOptions {
    /// Output format.
    pub format: DiffFormat,
    /// Indentation of the JSON Patch output.
    pub indent: IndentStyle,
}

/// A rendered comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffReport {
    /// The rendered differences (text or JSON Patch).
    pub text: String,
    /// Members/elements present only on the right.
    pub added: usize,
    /// Members/elements present only on the left.
    pub removed: usize,
    /// Locations with different values.
    pub changed: usize,
}

impl DiffReport {
    /// Total number of differences.
    pub fn differences(&self) -> usize {
        self.added + self.removed + self.changed
    }

    /// True when the documents are structurally equal.
    pub fn is_identical(&self) -> bool {
        self.differences() == 0
    }

    /// `"3 differences (1 added, 1 removed, 1 changed)"` or `"no differences"`.
    pub fn summary(&self) -> String {
        match self.differences() {
            0 => "no differences".into(),
            n => format!(
                "{n} difference{} ({} added, {} removed, {} changed)",
                if n == 1 { "" } else { "s" },
                self.added,
                self.removed,
                self.changed
            ),
        }
    }
}

/// All differences between `left` and `right`, in document order (left
/// order for shared and removed members, then right-only members). Removed
/// array elements are listed from the end, so the list is also a valid
/// sequence of patch operations.
pub(crate) fn diff_values(left: &JsonValue, right: &JsonValue) -> Vec<Difference> {
    let mut out = Vec::new();
    let mut path = Vec::new();
    walk(left, right, &mut path, &mut out);
    out
}

fn walk(left: &JsonValue, right: &JsonValue, path: &mut Vec<DiffStep>, out: &mut Vec<Difference>) {
    match (left, right) {
        (JsonValue::Object(a), JsonValue::Object(b)) => {
            for (key, lv) in a {
                path.push(DiffStep::Key(key.clone()));
                match b.get(key) {
                    Some(rv) => walk(lv, rv, path, out),
                    None => out.push(Difference {
                        path: path.clone(),
                        kind: DiffKind::Removed { old: lv.clone() },
                    }),
                }
                path.pop();
            }
            for (key, rv) in b {
                if !a.contains_key(key) {
                    path.push(DiffStep::Key(key.clone()));
                    out.push(Difference {
                        path: path.clone(),
                        kind: DiffKind::Added { new: rv.clone() },
                    });
                    path.pop();
                }
            }
        }
        (JsonValue::Array(a), JsonValue::Array(b)) => {
            let common = a.len().min(b.len());
            for i in 0..common {
                path.push(DiffStep::Index(i));
                walk(&a[i], &b[i], path, out);
                path.pop();
            }
            for i in (common..a.len()).rev() {
                path.push(DiffStep::Index(i));
                out.push(Difference {
                    path: path.clone(),
                    kind: DiffKind::Removed { old: a[i].clone() },
                });
                path.pop();
            }
            for (i, rv) in b.iter().enumerate().skip(common) {
                path.push(DiffStep::Index(i));
                out.push(Difference {
                    path: path.clone(),
                    kind: DiffKind::Added { new: rv.clone() },
                });
                path.pop();
            }
        }
        _ => {
            if !values_equal(left, right) {
                out.push(Difference {
                    path: path.clone(),
                    kind: DiffKind::Changed {
                        old: left.clone(),
                        new: right.clone(),
                    },
                });
            }
        }
    }
}

/// Values longer than this are shortened in the text format (the JSON Patch
/// format always carries full values).
const TEXT_VALUE_CHARS: usize = 200;

/// Renders `differences` in the requested format.
pub(crate) fn render(differences: &[Difference], options: &DiffOptions) -> DiffReport {
    let (mut added, mut removed, mut changed) = (0, 0, 0);
    for d in differences {
        match d.kind {
            DiffKind::Added { .. } => added += 1,
            DiffKind::Removed { .. } => removed += 1,
            DiffKind::Changed { .. } => changed += 1,
        }
    }
    let mut report = DiffReport {
        text: String::new(),
        added,
        removed,
        changed,
    };
    report.text = match options.format {
        DiffFormat::Text => render_text(differences, &report),
        DiffFormat::JsonPatch => render_patch(differences, options.indent),
    };
    report
}

fn render_text(differences: &[Difference], report: &DiffReport) -> String {
    let mut out = String::new();
    for d in differences {
        let path = normalized_path(&d.path);
        let _ = match &d.kind {
            DiffKind::Added { new } => writeln!(out, "+ {path}: {}", short(new)),
            DiffKind::Removed { old } => writeln!(out, "- {path}: {}", short(old)),
            DiffKind::Changed { old, new } => {
                let (ok, nk) = (ValueKind::of(old), ValueKind::of(new));
                let types = if ok == nk {
                    String::new()
                } else {
                    format!(" ({ok} → {nk})")
                };
                writeln!(out, "~ {path}: {} → {}{types}", short(old), short(new))
            }
        };
    }
    if report.is_identical() {
        out.push_str("No differences: the documents are structurally equal.");
    } else {
        let _ = write!(out, "{}.", capitalize(&report.summary()));
    }
    out
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// Compact JSON, shortened to [`TEXT_VALUE_CHARS`] characters.
fn short(value: &JsonValue) -> String {
    let text = to_compact(value, false);
    match text.char_indices().nth(TEXT_VALUE_CHARS) {
        Some((cut, _)) => format!("{}… ({} characters)", &text[..cut], text.chars().count()),
        None => text,
    }
}

fn render_patch(differences: &[Difference], indent: IndentStyle) -> String {
    let ops: Vec<JsonValue> = differences
        .iter()
        .map(|d| {
            let mut op = serde_json::Map::new();
            let (name, value, old) = match &d.kind {
                DiffKind::Added { new } => ("add", Some(new), None),
                DiffKind::Removed { old } => ("remove", None, Some(old)),
                DiffKind::Changed { old, new } => ("replace", Some(new), Some(old)),
            };
            op.insert("op".into(), name.into());
            op.insert("path".into(), json_pointer(&d.path).into());
            if let Some(v) = value {
                op.insert("value".into(), v.clone());
            }
            if let Some(v) = old {
                op.insert("old".into(), v.clone());
            }
            JsonValue::Object(op)
        })
        .collect();
    to_pretty(
        &JsonValue::Array(ops),
        &FormatOptions {
            indent,
            sort_keys: false,
        },
    )
}

/// RFC 9535 normalized path (`$['a'][0]`), as used by query results.
fn normalized_path(path: &[DiffStep]) -> String {
    let mut out = String::from("$");
    for step in path {
        match step {
            DiffStep::Index(i) => {
                let _ = write!(out, "[{i}]");
            }
            DiffStep::Key(k) => push_normalized_name(&mut out, k),
        }
    }
    out
}

/// RFC 6901 JSON Pointer (`/a/0`, `~0` for `~`, `~1` for `/`).
fn json_pointer(path: &[DiffStep]) -> String {
    let mut out = String::new();
    for step in path {
        out.push('/');
        match step {
            DiffStep::Index(i) => {
                let _ = write!(out, "{i}");
            }
            DiffStep::Key(k) => out.push_str(&k.replace('~', "~0").replace('/', "~1")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> JsonValue {
        serde_json::from_str(s).unwrap()
    }

    fn text(a: &str, b: &str) -> String {
        render(&diff_values(&v(a), &v(b)), &DiffOptions::default()).text
    }

    #[test]
    fn identical_documents_ignore_member_order_and_number_spelling() {
        let d = diff_values(
            &v(r#"{"a":1,"b":[1.0,{"c":null}]}"#),
            &v(r#"{"b":[1,{"c":null}],"a":1e0}"#),
        );
        assert!(d.is_empty(), "{d:?}");
        assert_eq!(
            text("[]", "[]"),
            "No differences: the documents are structurally equal."
        );
    }

    #[test]
    fn added_removed_changed_and_nested() {
        assert_eq!(
            text(
                r#"{"name":"a","age":1,"tags":["x"],"addr":{"city":"Oslo","zip":"1"}}"#,
                r#"{"name":"b","tags":["x","y"],"addr":{"city":"Oslo"},"new":true}"#
            ),
            "~ $['name']: \"a\" → \"b\"
- $['age']: 1
+ $['tags'][1]: \"y\"
- $['addr']['zip']: \"1\"
+ $['new']: true
5 differences (2 added, 2 removed, 1 changed)."
        );
    }

    #[test]
    fn null_versus_missing_and_type_changes() {
        assert_eq!(
            text(r#"{"a":null,"b":1,"c":"1"}"#, r#"{"b":null,"c":1}"#),
            "- $['a']: null
~ $['b']: 1 → null (number → null)
~ $['c']: \"1\" → 1 (string → number)
3 differences (0 added, 1 removed, 2 changed)."
        );
        assert_eq!(
            text("[1]", "{\"0\":1}"),
            "~ $: [1] → {\"0\":1} (array → object)\n1 difference (0 added, 0 removed, 1 changed)."
        );
    }

    #[test]
    fn arrays_compare_by_position_and_remove_from_the_end() {
        assert_eq!(
            text("[1,2,3,4]", "[0,2]"),
            "~ $[0]: 1 → 0
- $[3]: 4
- $[2]: 3
3 differences (0 added, 2 removed, 1 changed)."
        );
    }

    #[test]
    fn long_values_are_shortened_in_text_only() {
        let long = format!("\"{}\"", "x".repeat(500));
        let t = text("1", &long);
        assert!(t.contains("… (502 characters)"), "{t}");
        let patch = render(
            &diff_values(&v("1"), &v(&long)),
            &DiffOptions {
                format: DiffFormat::JsonPatch,
                ..DiffOptions::default()
            },
        );
        assert!(patch.text.contains(&"x".repeat(500)));
    }

    #[test]
    fn json_patch_output() {
        let report = render(
            &diff_values(
                &v(r#"{"a/b":1,"t~":[1,2],"keep":true}"#),
                &v(r#"{"a/b":2,"t~":[1],"x":null}"#),
            ),
            &DiffOptions {
                format: DiffFormat::JsonPatch,
                indent: IndentStyle::Spaces(2),
            },
        );
        assert_eq!(
            v(&report.text),
            v(r#"[
                {"op":"replace","path":"/a~1b","value":2,"old":1},
                {"op":"remove","path":"/t~0/1","old":2},
                {"op":"remove","path":"/keep","old":true},
                {"op":"add","path":"/x","value":null}
            ]"#)
        );
        assert_eq!((report.added, report.removed, report.changed), (1, 2, 1));
        assert_eq!(
            report.summary(),
            "4 differences (1 added, 2 removed, 1 changed)"
        );
        let root = render(
            &diff_values(&v("1"), &v("2")),
            &DiffOptions {
                format: DiffFormat::JsonPatch,
                ..DiffOptions::default()
            },
        );
        assert!(root.text.contains("\"path\": \"\""), "{}", root.text);
        let same = render(
            &[],
            &DiffOptions {
                format: DiffFormat::JsonPatch,
                ..DiffOptions::default()
            },
        );
        assert_eq!(same.text, "[]");
        assert!(same.is_identical());
    }

    #[test]
    fn paths_escape_names() {
        assert_eq!(
            normalized_path(&[DiffStep::Key("it's \"x\"\n".into()), DiffStep::Index(2)]),
            "$['it\\'s \"x\"\\n'][2]"
        );
        assert_eq!(json_pointer(&[DiffStep::Key("a/~b".into())]), "/a~1~0b");
    }
}
