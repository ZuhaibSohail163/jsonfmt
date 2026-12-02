//! Tree view state (Task 1061): which nodes are expanded, how many children
//! each shows, and the flattened list of visible rows.
//!
//! This is presentation state only. The parsed document is shared read-only
//! (`Arc<JsonDocument>`) and read through `jsonfmt_core::domain::outline`, so
//! expanding or collapsing never modifies or copies the JSON.
//!
//! Large documents stay responsive because work is bounded by what the user
//! opens, not by document size:
//!
//! * only expanded nodes contribute rows;
//! * a node shows its children in chunks of [`CHUNK`], with a "show more"
//!   row for the rest;
//! * the view draws only the rows inside the scrolled viewport
//!   ([`TreeView::visible_range`]); the rest are replaced by spacers.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use jsonfmt_core::domain::outline;
use jsonfmt_core::{JsonDocument, JsonValue, ValueKind};

/// Children shown per node before (and per) "show more".
pub const CHUNK: usize = 500;
/// Height of every row in logical pixels (rows must have exactly this height
/// for the viewport arithmetic to hold).
pub const ROW_HEIGHT: f32 = 24.0;
/// Rows drawn above and below the viewport, so fast scrolling shows no gaps.
const OVERSCAN: usize = 20;
/// Viewport height assumed before the first scroll event reports the real one.
const DEFAULT_VIEWPORT: f32 = 800.0;
const LABEL_CHARS: usize = 60;
const PREVIEW_CHARS: usize = 100;

/// A node's position: child indexes from the root (empty for the root).
pub type NodeId = Vec<usize>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowKind {
    /// A value. `expandable` for non-empty objects and arrays.
    Node { expandable: bool, expanded: bool },
    /// "Show more" for the parent `id`, with the number of hidden children.
    More { remaining: usize },
}

/// One drawn line of the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: NodeId,
    pub depth: usize,
    /// Member name, `[index]`, or `root`.
    pub label: String,
    pub kind: ValueKind,
    /// Scalar value or `{n members}` / `[n items]`.
    pub preview: String,
    pub row: RowKind,
}

#[derive(Debug, Clone)]
pub struct TreeView {
    doc: Arc<JsonDocument>,
    /// Input revision the document was parsed from.
    pub revision: u64,
    expanded: HashSet<NodeId>,
    shown: HashMap<NodeId, usize>,
    rows: Vec<Row>,
    scroll_y: f32,
    viewport_height: f32,
}

impl TreeView {
    /// A tree with the root expanded.
    pub fn new(doc: Arc<JsonDocument>, revision: u64) -> Self {
        let mut tree = Self {
            doc,
            revision,
            expanded: HashSet::from([NodeId::new()]),
            shown: HashMap::new(),
            rows: Vec::new(),
            scroll_y: 0.0,
            viewport_height: DEFAULT_VIEWPORT,
        };
        tree.rebuild();
        tree
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    #[cfg(test)]
    pub fn document(&self) -> &JsonDocument {
        &self.doc
    }

    /// Expands a collapsed node or collapses an expanded one. Ids that are not
    /// expandable (scalars, empty containers, stale ids) are ignored.
    pub fn toggle(&mut self, id: &NodeId) {
        let Some(value) = self.resolve(id) else {
            return;
        };
        if outline::child_count(value) == 0 {
            return;
        }
        if !self.expanded.remove(id) {
            self.expanded.insert(id.clone());
        }
        self.rebuild();
    }

    /// Shows [`CHUNK`] more children of `id`.
    pub fn show_more(&mut self, id: &NodeId) {
        let Some(count) = self.resolve(id).map(outline::child_count) else {
            return;
        };
        let shown = self.shown.entry(id.clone()).or_insert(CHUNK);
        *shown = (*shown + CHUNK).min(count);
        self.rebuild();
    }

    /// Collapses everything except the root.
    pub fn collapse_all(&mut self) {
        self.expanded = HashSet::from([NodeId::new()]);
        self.shown.clear();
        self.scroll_y = 0.0;
        self.rebuild();
    }

    /// Records the scroll position and viewport height reported by the view.
    pub fn scrolled(&mut self, offset_y: f32, viewport_height: f32) {
        self.scroll_y = offset_y.max(0.0);
        if viewport_height > 0.0 {
            self.viewport_height = viewport_height;
        }
    }

    /// Indexes of the rows to draw (the viewport plus [`OVERSCAN`] rows).
    pub fn visible_range(&self) -> Range<usize> {
        let first = (self.scroll_y / ROW_HEIGHT) as usize;
        let visible = (self.viewport_height / ROW_HEIGHT).ceil() as usize + 1;
        let start = first.saturating_sub(OVERSCAN).min(self.rows.len());
        let end = (first + visible + OVERSCAN).min(self.rows.len());
        start..end
    }

    /// The value at `id`, if it still exists.
    fn resolve(&self, id: &NodeId) -> Option<&JsonValue> {
        let mut value = self.doc.value();
        for &i in id {
            value = outline::child_at(value, i)?.value;
        }
        Some(value)
    }

    fn rebuild(&mut self) {
        let mut rows = Vec::new();
        let root = self.doc.value();
        let expandable = outline::child_count(root) > 0;
        let root_id = NodeId::new();
        let expanded = expandable && self.expanded.contains(&root_id);
        rows.push(Row {
            id: root_id.clone(),
            depth: 0,
            label: "root".into(),
            kind: outline::kind(root),
            preview: outline::preview(root, PREVIEW_CHARS),
            row: RowKind::Node {
                expandable,
                expanded,
            },
        });
        if expanded {
            self.push_children(&mut rows, root, &root_id, 1);
        }
        self.rows = rows;
    }

    fn push_children(&self, rows: &mut Vec<Row>, value: &JsonValue, id: &NodeId, depth: usize) {
        let count = outline::child_count(value);
        let shown = self.shown.get(id).copied().unwrap_or(CHUNK).min(count);
        for (i, child) in outline::children(value, 0, shown).into_iter().enumerate() {
            let mut child_id = id.clone();
            child_id.push(i);
            let expandable = outline::child_count(child.value) > 0;
            let expanded = expandable && self.expanded.contains(&child_id);
            let label = outline::key_label(child.key, LABEL_CHARS);
            rows.push(Row {
                id: child_id.clone(),
                depth,
                label,
                kind: outline::kind(child.value),
                preview: outline::preview(child.value, PREVIEW_CHARS),
                row: RowKind::Node {
                    expandable,
                    expanded,
                },
            });
            if expanded {
                self.push_children(rows, child.value, &child_id, depth + 1);
            }
        }
        if count > shown {
            rows.push(Row {
                id: id.clone(),
                depth,
                label: String::new(),
                kind: outline::kind(value),
                preview: String::new(),
                row: RowKind::More {
                    remaining: count - shown,
                },
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonfmt_core::AppContext;

    fn tree(json: &str) -> TreeView {
        let doc = AppContext::new().parse(json).unwrap();
        TreeView::new(Arc::new(doc), 1)
    }

    fn lines(t: &TreeView) -> Vec<String> {
        t.rows()
            .iter()
            .map(|r| {
                let marker = match &r.row {
                    RowKind::Node {
                        expandable: true,
                        expanded: true,
                    } => "▾ ",
                    RowKind::Node {
                        expandable: true,
                        expanded: false,
                    } => "▸ ",
                    RowKind::Node { .. } => "  ",
                    RowKind::More { remaining } => {
                        return format!("{}… {remaining} more", "  ".repeat(r.depth));
                    }
                };
                format!("{}{marker}{}: {}", "  ".repeat(r.depth), r.label, r.preview)
            })
            .collect()
    }

    #[test]
    fn root_starts_expanded_and_nodes_toggle() {
        let mut t = tree(r#"{"name":"Ann","tags":["a","b"],"empty":{},"n":null}"#);
        assert_eq!(
            lines(&t),
            [
                "▾ root: {4 members}",
                "    name: \"Ann\"",
                "  ▸ tags: [2 items]",
                "    empty: {0 members}",
                "    n: null",
            ]
        );
        t.toggle(&vec![1]);
        assert_eq!(
            lines(&t)[2..5],
            [
                "  ▾ tags: [2 items]",
                "      [0]: \"a\"",
                "      [1]: \"b\""
            ]
        );
        t.toggle(&vec![1]);
        assert_eq!(lines(&t).len(), 5, "collapsed again");
        // Scalars, empty containers and stale ids are ignored.
        t.toggle(&vec![0]);
        t.toggle(&vec![2]);
        t.toggle(&vec![9, 9]);
        assert_eq!(lines(&t).len(), 5);
        t.toggle(&vec![]);
        assert_eq!(lines(&t), ["▸ root: {4 members}"]);
    }

    #[test]
    fn nested_expansion_survives_collapsing_the_parent() {
        let mut t = tree(r#"{"a":{"b":{"c":1}}}"#);
        t.toggle(&vec![0]);
        t.toggle(&vec![0, 0]);
        assert_eq!(lines(&t).last().unwrap(), "        c: 1");
        t.toggle(&vec![0]);
        assert_eq!(lines(&t).len(), 2);
        t.toggle(&vec![0]);
        assert_eq!(lines(&t).len(), 4, "inner node remembered as expanded");
        t.collapse_all();
        assert_eq!(lines(&t).len(), 2);
    }

    #[test]
    fn large_arrays_show_chunks_and_more_rows() {
        let big = format!(
            "[{}]",
            (0..1234)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        let mut t = tree(&big);
        assert_eq!(t.rows().len(), 1 + CHUNK + 1);
        assert_eq!(lines(&t).last().unwrap(), "  … 734 more");
        t.show_more(&vec![]);
        assert_eq!(t.rows().len(), 1 + 2 * CHUNK + 1);
        t.show_more(&vec![]);
        assert_eq!(t.rows().len(), 1 + 1234, "all shown, no more row");
        assert_eq!(lines(&t).last().unwrap(), "    [1233]: 1233");
    }

    #[test]
    fn scalar_and_scalar_root_documents() {
        let t = tree("\"just text\"");
        assert_eq!(lines(&t), ["  root: \"just text\""]);
        assert_eq!(t.document().value(), &JsonValue::String("just text".into()));
        let t = tree("[]");
        assert_eq!(lines(&t), ["  root: [0 items]"]);
    }

    #[test]
    fn visible_range_follows_scrolling() {
        let big = format!("[{}]", vec!["1"; 400].join(","));
        let mut t = tree(&big);
        let n = t.rows().len();
        assert_eq!(t.visible_range().start, 0);
        let initial = t.visible_range().len();
        assert!(initial < n, "only the viewport is drawn: {initial} of {n}");
        t.scrolled(ROW_HEIGHT * 200.0, 240.0);
        let r = t.visible_range();
        assert_eq!(r.start, 200 - OVERSCAN);
        assert_eq!(r.end, 200 + 11 + OVERSCAN);
        t.scrolled(ROW_HEIGHT * 10_000.0, 240.0);
        assert!(t.visible_range().is_empty() || t.visible_range().end == n);
        t.scrolled(-5.0, 0.0);
        assert_eq!(
            t.visible_range().start,
            0,
            "negative offsets clamp; zero height keeps the last"
        );
    }

    /// A large document (1,000,000 elements, ~2 MB) opens with a bounded
    /// number of rows, and the view draws only a viewport's worth of them.
    #[test]
    fn large_documents_stay_bounded() {
        let text = format!("[{}0]", "0,".repeat(999_999));
        let started = std::time::Instant::now();
        let mut t = tree(&text);
        assert_eq!(t.rows().len(), 1 + CHUNK + 1, "root, one chunk, show-more");
        assert!(t.visible_range().len() <= 2 * OVERSCAN + 40);
        for _ in 0..10 {
            t.toggle(&vec![]);
        }
        t.show_more(&vec![]);
        assert_eq!(t.rows().len(), 1 + 2 * CHUNK + 1);
        // Generous bound (parsing included); typical runs take well under a second.
        assert!(
            started.elapsed() < std::time::Duration::from_secs(20),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn long_labels_and_previews_are_shortened() {
        let key = "k".repeat(200);
        let t = tree(&format!(r#"{{"{key}":"{}"}}"#, "v".repeat(500)));
        let row = &t.rows()[1];
        assert_eq!(row.label.chars().count(), LABEL_CHARS + 1);
        assert_eq!(row.preview.chars().count(), PREVIEW_CHARS + 1);
    }
}
