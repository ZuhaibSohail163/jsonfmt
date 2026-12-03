//! Evaluation of a parsed query against a document (RFC 9535 §2.3–2.5).
//!
//! Work is bounded: every selected or visited node costs one step, and a
//! query stops with [`DomainError::QueryLimit`] after [`MAX_STEPS`] steps or
//! when one intermediate result holds more than [`MAX_NODES`] nodes. This
//! keeps expensive queries (`$..[?@..x]` on a large document is quadratic)
//! from running for minutes.

use std::cmp::Ordering;
use std::rc::Rc;

use super::ast::{CmpOp, Comparable, FilterQuery, Function, LogicalExpr, Query, Segment, Selector};
use crate::domain::number::{compare_number_text, values_equal};
use crate::domain::{DomainError, JsonValue};

/// Upper bound on evaluation steps for one query.
pub(crate) const MAX_STEPS: u64 = 50_000_000;
/// Upper bound on the nodes in one intermediate or final result.
pub(crate) const MAX_NODES: usize = 5_000_000;

/// One step of a normalized path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step<'a> {
    Name(&'a str),
    Index(usize),
}

/// A path as a shared linked list (cheap to extend for every child).
#[derive(Debug)]
pub(crate) struct Link<'a> {
    parent: Option<Rc<Link<'a>>>,
    step: Step<'a>,
}

/// A selected value and, when paths are tracked, its location.
#[derive(Debug, Clone)]
pub(crate) struct Node<'a> {
    pub(crate) value: &'a JsonValue,
    path: Option<Rc<Link<'a>>>,
}

impl<'a> Node<'a> {
    /// Steps from the root (empty for the root or when paths are not tracked).
    pub(crate) fn steps(&self) -> Vec<Step<'a>> {
        let mut steps = Vec::new();
        let mut link = self.path.as_deref();
        while let Some(l) = link {
            steps.push(l.step);
            link = l.parent.as_deref();
        }
        steps.reverse();
        steps
    }
}

pub(crate) struct Evaluator<'a> {
    root: &'a JsonValue,
    steps_left: u64,
}

/// The result of a comparable expression.
enum Val<'a> {
    Nothing,
    Ref(&'a JsonValue),
    Owned(JsonValue),
}

impl Val<'_> {
    fn get(&self) -> Option<&JsonValue> {
        match self {
            Self::Nothing => None,
            Self::Ref(v) => Some(v),
            Self::Owned(v) => Some(v),
        }
    }
}

impl<'a> Evaluator<'a> {
    pub(crate) fn new(root: &'a JsonValue) -> Self {
        Self {
            root,
            steps_left: MAX_STEPS,
        }
    }

    /// Runs `query` from the root; `track_paths` records each node's location.
    pub(crate) fn run(
        &mut self,
        query: &Query,
        track_paths: bool,
    ) -> Result<Vec<Node<'a>>, DomainError> {
        let start = vec![Node {
            value: self.root,
            path: None,
        }];
        self.select(&query.segments, start, track_paths)
    }

    fn tick(&mut self) -> Result<(), DomainError> {
        if self.steps_left == 0 {
            return Err(DomainError::QueryLimit {
                message: format!(
                    "the query needs more than {} evaluation steps on this document",
                    group_thousands(MAX_STEPS)
                ),
            });
        }
        self.steps_left -= 1;
        Ok(())
    }

    fn select(
        &mut self,
        segments: &[Segment],
        start: Vec<Node<'a>>,
        track: bool,
    ) -> Result<Vec<Node<'a>>, DomainError> {
        let mut current = start;
        for segment in segments {
            let mut next = Vec::new();
            for node in &current {
                match segment {
                    Segment::Child(selectors) => {
                        for selector in selectors {
                            self.apply(selector, node, track, &mut next)?;
                        }
                    }
                    Segment::Descendant(selectors) => {
                        self.descend(selectors, node, track, &mut next)?
                    }
                }
            }
            current = next;
        }
        Ok(current)
    }

    fn push(&mut self, out: &mut Vec<Node<'a>>, node: Node<'a>) -> Result<(), DomainError> {
        self.tick()?;
        if out.len() >= MAX_NODES {
            return Err(DomainError::QueryLimit {
                message: format!(
                    "the query selects more than {} nodes",
                    group_thousands(MAX_NODES as u64)
                ),
            });
        }
        out.push(node);
        Ok(())
    }

    fn child(parent: &Node<'a>, step: Step<'a>, value: &'a JsonValue, track: bool) -> Node<'a> {
        Node {
            value,
            path: track.then(|| {
                Rc::new(Link {
                    parent: parent.path.clone(),
                    step,
                })
            }),
        }
    }

    /// Children of `node` in document order.
    fn children(node: &Node<'a>, track: bool) -> Vec<Node<'a>> {
        match node.value {
            JsonValue::Object(map) => map
                .iter()
                .map(|(k, v)| Self::child(node, Step::Name(k), v, track))
                .collect(),
            JsonValue::Array(items) => items
                .iter()
                .enumerate()
                .map(|(i, v)| Self::child(node, Step::Index(i), v, track))
                .collect(),
            _ => Vec::new(),
        }
    }

    fn apply(
        &mut self,
        selector: &Selector,
        node: &Node<'a>,
        track: bool,
        out: &mut Vec<Node<'a>>,
    ) -> Result<(), DomainError> {
        self.tick()?;
        match selector {
            Selector::Name(name) => {
                if let JsonValue::Object(map) = node.value
                    && let Some((key, value)) = map.get_key_value(name)
                {
                    self.push(out, Self::child(node, Step::Name(key), value, track))?;
                }
            }
            Selector::Wildcard => {
                for child in Self::children(node, track) {
                    self.push(out, child)?;
                }
            }
            Selector::Index(i) => {
                if let JsonValue::Array(items) = node.value
                    && let Some(idx) = normalize_index(*i, items.len())
                {
                    self.push(out, Self::child(node, Step::Index(idx), &items[idx], track))?;
                }
            }
            Selector::Slice { start, end, step } => {
                if let JsonValue::Array(items) = node.value {
                    for idx in slice_indices(items.len(), *start, *end, *step) {
                        self.push(out, Self::child(node, Step::Index(idx), &items[idx], track))?;
                    }
                }
            }
            Selector::Filter(expr) => {
                for child in Self::children(node, track) {
                    self.tick()?;
                    if self.test(expr, child.value)? {
                        self.push(out, child)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Applies `selectors` to `node`, then to each descendant (preorder,
    /// arrays in order), as RFC 9535 §2.5.2.2 requires.
    fn descend(
        &mut self,
        selectors: &[Selector],
        node: &Node<'a>,
        track: bool,
        out: &mut Vec<Node<'a>>,
    ) -> Result<(), DomainError> {
        for selector in selectors {
            self.apply(selector, node, track, out)?;
        }
        for child in Self::children(node, track) {
            self.tick()?;
            self.descend(selectors, &child, track, out)?;
        }
        Ok(())
    }

    fn test(&mut self, expr: &LogicalExpr, current: &'a JsonValue) -> Result<bool, DomainError> {
        Ok(match expr {
            LogicalExpr::Or(terms) => {
                for t in terms {
                    if self.test(t, current)? {
                        return Ok(true);
                    }
                }
                false
            }
            LogicalExpr::And(terms) => {
                for t in terms {
                    if !self.test(t, current)? {
                        return Ok(false);
                    }
                }
                true
            }
            LogicalExpr::Not(inner) => !self.test(inner, current)?,
            LogicalExpr::Exists(query) => !self.filter_nodes(query, current)?.is_empty(),
            LogicalExpr::Compare(left, op, right) => {
                let l = self.comparable(left, current)?;
                let r = self.comparable(right, current)?;
                compare(l.get(), *op, r.get())
            }
        })
    }

    fn filter_nodes(
        &mut self,
        query: &FilterQuery,
        current: &'a JsonValue,
    ) -> Result<Vec<Node<'a>>, DomainError> {
        let start = Node {
            value: if query.relative { current } else { self.root },
            path: None,
        };
        self.select(&query.segments, vec![start], false)
    }

    fn comparable(
        &mut self,
        c: &Comparable,
        current: &'a JsonValue,
    ) -> Result<Val<'a>, DomainError> {
        Ok(match c {
            Comparable::Literal(v) => Val::Owned(v.clone()),
            Comparable::Query(q) => single(self.filter_nodes(q, current)?),
            Comparable::Function(Function::Length(arg)) => {
                let v = self.comparable(arg, current)?;
                let n = match v.get() {
                    Some(JsonValue::String(s)) => Some(s.chars().count()),
                    Some(JsonValue::Array(a)) => Some(a.len()),
                    Some(JsonValue::Object(o)) => Some(o.len()),
                    _ => None,
                };
                n.map_or(Val::Nothing, |n| Val::Owned(JsonValue::from(n)))
            }
            Comparable::Function(Function::Count(q)) => {
                Val::Owned(JsonValue::from(self.filter_nodes(q, current)?.len()))
            }
            Comparable::Function(Function::Value(q)) => single(self.filter_nodes(q, current)?),
        })
    }
}

fn single(nodes: Vec<Node<'_>>) -> Val<'_> {
    match nodes.as_slice() {
        [only] => Val::Ref(only.value),
        _ => Val::Nothing,
    }
}

/// RFC 9535 §2.3.5.2.2 comparison semantics.
fn compare(l: Option<&JsonValue>, op: CmpOp, r: Option<&JsonValue>) -> bool {
    let eq = || match (l, r) {
        (None, None) => true,
        (Some(a), Some(b)) => values_equal(a, b),
        _ => false,
    };
    let lt = |a: Option<&JsonValue>, b: Option<&JsonValue>| match (a, b) {
        (Some(JsonValue::Number(x)), Some(JsonValue::Number(y))) => {
            compare_number_text(&x.to_string(), &y.to_string()) == Ordering::Less
        }
        (Some(JsonValue::String(x)), Some(JsonValue::String(y))) => x < y,
        _ => false,
    };
    match op {
        CmpOp::Eq => eq(),
        CmpOp::Ne => !eq(),
        CmpOp::Lt => lt(l, r),
        CmpOp::Le => lt(l, r) || eq(),
        CmpOp::Gt => lt(r, l),
        CmpOp::Ge => lt(r, l) || eq(),
    }
}

fn normalize_index(i: i64, len: usize) -> Option<usize> {
    let len = i64::try_from(len).ok()?;
    let idx = if i < 0 { len + i } else { i };
    (0..len)
        .contains(&idx)
        .then(|| usize::try_from(idx).ok())
        .flatten()
}

/// Indices selected by a slice (RFC 9535 §2.3.4.2.2).
fn slice_indices(
    len: usize,
    start: Option<i64>,
    end: Option<i64>,
    step: Option<i64>,
) -> Vec<usize> {
    let Ok(len) = i64::try_from(len) else {
        return Vec::new();
    };
    let step = step.unwrap_or(1);
    let norm = |i: i64| if i >= 0 { i } else { len + i };
    let mut out = Vec::new();
    if step > 0 {
        let lower = norm(start.unwrap_or(0)).clamp(0, len);
        let upper = norm(end.unwrap_or(len)).clamp(0, len);
        let mut i = lower;
        while i < upper {
            out.push(i);
            i += step;
        }
    } else if step < 0 {
        let upper = norm(start.unwrap_or(len - 1)).clamp(-1, len - 1);
        let lower = norm(end.unwrap_or(-len - 1)).clamp(-1, len - 1);
        let mut i = upper;
        while lower < i {
            out.push(i);
            i += step;
        }
    }
    out.into_iter()
        .filter_map(|i| usize::try_from(i).ok())
        .collect()
}

/// `50000000` → `"50,000,000"` for messages.
pub(crate) fn group_thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_follow_rfc_9535() {
        assert_eq!(slice_indices(7, Some(1), Some(3), None), [1, 2]);
        assert_eq!(slice_indices(7, Some(5), None, None), [5, 6]);
        assert_eq!(slice_indices(7, Some(1), Some(5), Some(2)), [1, 3]);
        assert_eq!(slice_indices(7, Some(5), Some(1), Some(-2)), [5, 3]);
        assert_eq!(
            slice_indices(7, None, None, Some(-1)),
            [6, 5, 4, 3, 2, 1, 0]
        );
        assert_eq!(slice_indices(7, None, None, Some(0)), Vec::<usize>::new());
        assert_eq!(slice_indices(3, Some(-10), Some(10), None), [0, 1, 2]);
        assert_eq!(slice_indices(0, None, None, Some(-1)), Vec::<usize>::new());
    }

    #[test]
    fn indexes_normalize() {
        assert_eq!(normalize_index(-1, 3), Some(2));
        assert_eq!(normalize_index(-4, 3), None);
        assert_eq!(normalize_index(3, 3), None);
        assert_eq!(normalize_index(0, 0), None);
    }

    #[test]
    fn comparisons_follow_rfc_9535() {
        let n = |s: &str| serde_json::from_str::<JsonValue>(s).unwrap();
        let (one, one_f, two, a, b) = (n("1"), n("1.0"), n("2"), n("\"a\""), n("\"b\""));
        assert!(compare(Some(&one), CmpOp::Eq, Some(&one_f)));
        assert!(compare(Some(&one), CmpOp::Lt, Some(&two)));
        assert!(compare(Some(&a), CmpOp::Lt, Some(&b)));
        assert!(
            !compare(Some(&one), CmpOp::Lt, Some(&a)),
            "mixed types never order"
        );
        assert!(compare(None, CmpOp::Eq, None), "Nothing == Nothing");
        assert!(compare(None, CmpOp::Le, None));
        assert!(!compare(None, CmpOp::Lt, None));
        assert!(compare(Some(&one), CmpOp::Ne, None));
        assert!(compare(Some(&two), CmpOp::Ge, Some(&one)));
        assert!(compare(Some(&one), CmpOp::Ge, Some(&one_f)));
    }

    #[test]
    fn thousands() {
        assert_eq!(group_thousands(50_000_000), "50,000,000");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(group_thousands(1000), "1,000");
    }
}
