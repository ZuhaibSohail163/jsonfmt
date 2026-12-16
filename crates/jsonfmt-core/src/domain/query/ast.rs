//! Syntax tree of an RFC 9535 JSONPath query.

use crate::domain::JsonValue;

/// `$` followed by segments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Query {
    pub(crate) segments: Vec<Segment>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Segment {
    /// `[…]`, `.name`, `.*`: selects children of each input node.
    Child(Vec<Selector>),
    /// `..[…]`, `..name`, `..*`: applies the selectors to each input node and
    /// all of its descendants.
    Descendant(Vec<Selector>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Selector {
    Name(String),
    Wildcard,
    Index(i64),
    Slice {
        start: Option<i64>,
        end: Option<i64>,
        step: Option<i64>,
    },
    Filter(LogicalExpr),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LogicalExpr {
    Or(Vec<LogicalExpr>),
    And(Vec<LogicalExpr>),
    Not(Box<LogicalExpr>),
    Compare(Comparable, CmpOp, Comparable),
    /// Existence test: true when the query selects at least one node.
    Exists(FilterQuery),
}

/// `@…` (relative to the current node) or `$…` inside a filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FilterQuery {
    pub(crate) relative: bool,
    pub(crate) segments: Vec<Segment>,
    /// No blank space inside the brackets of any child segment (`@[0]`, not
    /// `@[ 0 ]`). Blanks between segments do not count.
    pub(crate) brackets_without_blanks: bool,
}

impl FilterQuery {
    /// An RFC 9535 `singular-query` (§2.3.5.1): it selects at most one node.
    /// Every segment is a single name or index selector, written as
    /// `.name`, `[name]` or `[index]` without blank space inside the brackets.
    pub(crate) fn is_singular(&self) -> bool {
        self.brackets_without_blanks && self.has_only_name_and_index_segments()
    }

    /// Every segment is a child segment with one name or index selector.
    pub(crate) fn has_only_name_and_index_segments(&self) -> bool {
        self.segments.iter().all(|s| {
            matches!(s, Segment::Child(sel)
                if sel.len() == 1 && matches!(sel[0], Selector::Name(_) | Selector::Index(_)))
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Comparable {
    Literal(JsonValue),
    /// Always singular.
    Query(FilterQuery),
    Function(Function),
}

/// The value-returning function extensions of RFC 9535 §2.4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Function {
    Length(Box<Comparable>),
    Count(FilterQuery),
    Value(FilterQuery),
}

impl Function {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Length(_) => "length",
            Self::Count(_) => "count",
            Self::Value(_) => "value",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}
