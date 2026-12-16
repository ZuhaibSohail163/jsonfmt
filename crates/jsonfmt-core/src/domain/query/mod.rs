//! JSONPath queries (Task 1059), following RFC 9535. Rules are specified in
//! docs/SPEC.md §4.7.
//!
//! * [`JsonPathQuery::parse`] validates a query once; evaluation never fails
//!   on syntax.
//! * [`run_query`] selects the matching nodes (in RFC 9535 order) and renders
//!   them as a JSON array: the values, or `{"path", "value"}` objects whose
//!   `path` is the RFC 9535 normalized path (`$['store']['book'][0]`).
//! * No match is not an error: the result is `[]`.
//! * Work and output are bounded (see `eval` and [`run_query`]).

mod ast;
mod eval;
mod parse;

pub(crate) use eval::group_thousands;
use eval::{Evaluator, Step};

use crate::domain::json_path::push_normalized_name;
use crate::domain::serialize::{to_pretty, write_json_string};
use crate::domain::{DomainError, FormatOptions, IndentStyle, JsonValue, human_bytes};

/// A syntactically valid RFC 9535 JSONPath query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonPathQuery {
    text: String,
    ast: ast::Query,
}

impl JsonPathQuery {
    /// Parses and validates `text`.
    ///
    /// # Errors
    ///
    /// [`DomainError::InvalidQuery`] with the 1-based character position of
    /// the problem.
    ///
    /// ```
    /// use jsonfmt_core::domain::JsonPathQuery;
    /// assert!(JsonPathQuery::parse("$.store.book[?@.price < 10].title").is_ok());
    /// assert!(JsonPathQuery::parse(".store").is_err());
    /// ```
    pub fn parse(text: &str) -> Result<Self, DomainError> {
        Ok(Self {
            text: text.to_string(),
            ast: parse::parse(text)?,
        })
    }

    /// The query text as given.
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

/// How query results are rendered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QueryOptions {
    /// Indentation of the JSON result.
    pub indent: IndentStyle,
    /// Sort object keys inside matched values.
    pub sort_keys: bool,
    /// Render `{"path": …, "value": …}` objects instead of bare values.
    pub with_paths: bool,
}

/// A rendered query result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryReport {
    /// JSON array of the matches (`[]` when nothing matched).
    pub text: String,
    /// Number of matched nodes.
    pub matches: usize,
}

/// Evaluates `query` against `root` and renders the matches.
///
/// `max_output_bytes` bounds the rendered text: a query can select the same
/// data many times (`$..*` repeats every nested value once per ancestor).
///
/// # Errors
///
/// [`DomainError::QueryLimit`] when evaluation needs too many steps, selects
/// too many nodes, or the rendered result would exceed `max_output_bytes`.
pub(crate) fn run_query(
    query: &JsonPathQuery,
    root: &JsonValue,
    options: &QueryOptions,
    max_output_bytes: u64,
) -> Result<QueryReport, DomainError> {
    let nodes = Evaluator::new(root).run(&query.ast, options.with_paths)?;
    let format = FormatOptions {
        indent: options.indent,
        sort_keys: options.sort_keys,
    };
    let unit = options.indent.unit();
    let limit = usize::try_from(max_output_bytes).unwrap_or(usize::MAX);
    let mut out = String::from("[");
    for (i, node) in nodes.iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        let value = to_pretty(node.value, &format);
        if options.with_paths {
            let inner = format!("{unit}{unit}");
            out.push_str(&unit);
            out.push_str("{\n");
            out.push_str(&inner);
            out.push_str("\"path\": ");
            write_json_string(&mut out, &normalized_path(&node.steps()));
            out.push_str(",\n");
            out.push_str(&inner);
            out.push_str("\"value\": ");
            push_indented(&mut out, &value, &inner);
            out.push('\n');
            out.push_str(&unit);
            out.push('}');
        } else {
            out.push_str(&unit);
            push_indented(&mut out, &value, &unit);
        }
        if out.len() > limit {
            return Err(DomainError::QueryLimit {
                message: format!(
                    "the result is larger than the {} output limit",
                    human_bytes(max_output_bytes)
                ),
            });
        }
    }
    out.push_str(if nodes.is_empty() { "]" } else { "\n]" });
    Ok(QueryReport {
        text: out,
        matches: nodes.len(),
    })
}

/// One step of a matched node's location, owned (see [`select_locations`]).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Location {
    Name(String),
    Index(usize),
}

/// The locations of every node `query` selects in `root`, in RFC 9535 order
/// (duplicates possible). Used by redaction (Task 1131), which must change
/// the selected nodes rather than render them.
///
/// # Errors
///
/// [`DomainError::QueryLimit`] as for [`run_query`].
pub(crate) fn select_locations(
    query: &JsonPathQuery,
    root: &JsonValue,
) -> Result<Vec<Vec<Location>>, DomainError> {
    let nodes = Evaluator::new(root).run(&query.ast, true)?;
    Ok(nodes
        .iter()
        .map(|node| {
            node.steps()
                .into_iter()
                .map(|step| match step {
                    Step::Name(n) => Location::Name(n.to_string()),
                    Step::Index(i) => Location::Index(i),
                })
                .collect()
        })
        .collect())
}

/// Appends pretty JSON `text`, indenting its continuation lines by `prefix`.
/// JSON strings never contain raw line breaks, so splitting on `\n` is safe.
fn push_indented(out: &mut String, text: &str, prefix: &str) {
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
            out.push_str(prefix);
        }
        out.push_str(line);
    }
}

/// RFC 9535 §2.7 normalized path, e.g. `$['a'][0]`.
fn normalized_path(steps: &[Step<'_>]) -> String {
    let mut out = String::from("$");
    for step in steps {
        match step {
            Step::Index(i) => out.push_str(&format!("[{i}]")),
            Step::Name(name) => push_normalized_name(&mut out, name),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The example document of RFC 9535 §1.5.
    const STORE: &str = r#"{ "store": {
        "book": [
          { "category": "reference", "author": "Nigel Rees",
            "title": "Sayings of the Century", "price": 8.95 },
          { "category": "fiction", "author": "Evelyn Waugh",
            "title": "Sword of Honour", "price": 12.99 },
          { "category": "fiction", "author": "Herman Melville",
            "title": "Moby Dick", "isbn": "0-553-21311-3", "price": 8.99 },
          { "category": "fiction", "author": "J. R. R. Tolkien",
            "title": "The Lord of the Rings", "isbn": "0-395-19395-8", "price": 22.99 }
        ],
        "bicycle": { "color": "red", "price": 399 }
      } }"#;

    fn doc(s: &str) -> JsonValue {
        serde_json::from_str(s).unwrap()
    }

    fn values(q: &str, root: &JsonValue) -> Vec<JsonValue> {
        let query = JsonPathQuery::parse(q).unwrap_or_else(|e| panic!("{q}: {e}"));
        Evaluator::new(root)
            .run(&query.ast, false)
            .unwrap()
            .into_iter()
            .map(|n| n.value.clone())
            .collect()
    }

    fn paths(q: &str, root: &JsonValue) -> Vec<String> {
        let query = JsonPathQuery::parse(q).unwrap();
        Evaluator::new(root)
            .run(&query.ast, true)
            .unwrap()
            .iter()
            .map(|n| normalized_path(&n.steps()))
            .collect()
    }

    /// RFC 9535 Table 2 (§1.5): every example query and its result.
    #[test]
    fn rfc_9535_table_2() {
        let root = doc(STORE);
        let authors = vec![
            doc("\"Nigel Rees\""),
            doc("\"Evelyn Waugh\""),
            doc("\"Herman Melville\""),
            doc("\"J. R. R. Tolkien\""),
        ];
        assert_eq!(values("$.store.book[*].author", &root), authors);
        assert_eq!(values("$..author", &root), authors);
        assert_eq!(values("$.store.*", &root).len(), 2);
        let mut prices: Vec<String> = values("$.store..price", &root)
            .iter()
            .map(ToString::to_string)
            .collect();
        prices.sort();
        assert_eq!(prices, ["12.99", "22.99", "399", "8.95", "8.99"]);
        assert_eq!(paths("$..book[2]", &root), ["$['store']['book'][2]"]);
        assert_eq!(
            values("$..book[2].author", &root),
            [doc("\"Herman Melville\"")]
        );
        assert!(values("$..book[2].publisher", &root).is_empty());
        assert_eq!(paths("$..book[-1]", &root), ["$['store']['book'][3]"]);
        assert_eq!(
            paths("$..book[0,1]", &root),
            ["$['store']['book'][0]", "$['store']['book'][1]"]
        );
        assert_eq!(paths("$..book[:2]", &root), paths("$..book[0,1]", &root));
        assert_eq!(
            paths("$..book[?@.isbn]", &root),
            ["$['store']['book'][2]", "$['store']['book'][3]"]
        );
        assert_eq!(
            paths("$..book[?@.price<10]", &root),
            ["$['store']['book'][0]", "$['store']['book'][2]"]
        );
        assert_eq!(values("$..*", &root).len(), 27);
    }

    #[test]
    fn filters_functions_and_logic() {
        let root = doc(STORE);
        let titles = |q: &str| values(q, &root);
        assert_eq!(
            titles("$.store.book[?@.category == 'fiction' && @.price > 20].title"),
            [doc("\"The Lord of the Rings\"")]
        );
        assert_eq!(
            titles("$.store.book[?!(@.price >= 9)].title").len(),
            2,
            "8.95 and 8.99"
        );
        assert_eq!(titles("$.store.book[?!@.isbn].title").len(), 2);
        assert_eq!(
            titles("$.store.book[?length(@.author) == 10].author"),
            [doc("\"Nigel Rees\"")]
        );
        assert_eq!(titles("$.store[?count(@.*) == 2].color"), [doc("\"red\"")]);
        assert_eq!(
            titles("$.store[?value(@.color) == 'red'].price"),
            [doc("399")]
        );
        assert_eq!(
            titles("$.store.book[?@.price == $.store.book[0].price].title").len(),
            1
        );
        assert_eq!(titles("$.store.book[?@.price == 8.950].title").len(), 1);
        assert!(titles("$.store.book[?@.nothing == 1]").is_empty());
        assert_eq!(titles("$.store.book[?@.nothing == @.missing]").len(), 4);
    }

    /// Whitespace that RFC 9535 allows inside brackets does not change results.
    #[test]
    fn whitespace_inside_brackets_selects_the_same_nodes() {
        let root = doc(r#"[[1, 2], [3], {"a": 1}, {"a": [1]}, []]"#);
        for (spaced, compact) in [
            ("$[ 0 ]", "$[0]"),
            ("$[ 0 , 2 ]", "$[0,2]"),
            ("$[?@[ 0 ]]", "$[?@[0]]"),
            ("$[?@[ 'a' ]]", "$[?@['a']]"),
            ("$[?count(@[ 0 ]) == 1]", "$[?count(@[0]) == 1]"),
            ("$[ ?@[0]==1 ]", "$[?@[0]==1]"),
            ("$[?@ ['a'] == 1]", "$[?@['a']==1]"),
        ] {
            assert_eq!(values(spaced, &root), values(compact, &root), "{spaced}");
        }
        assert_eq!(values("$[?@[0] == 1]", &root), [doc("[1, 2]")]);
        assert_eq!(values("$[?@['a'] == 1]", &root), [doc(r#"{"a": 1}"#)]);
    }

    #[test]
    fn selectors_on_the_wrong_type_select_nothing() {
        let root = doc(r#"{"a": [1, 2], "o": {"0": "zero"}}"#);
        assert!(values("$.a.b", &root).is_empty());
        assert!(values("$.o[0]", &root).is_empty(), "index on an object");
        assert_eq!(values("$.o['0']", &root), [doc("\"zero\"")]);
        assert!(values("$[0]", &root).is_empty());
        assert!(values("$.a[5]", &root).is_empty());
        assert_eq!(values("$.a[1:]", &root), [doc("2")]);
    }

    #[test]
    fn rendering_values_and_paths() {
        let root = doc(r#"{"a": {"x": 1}, "b'c": [true]}"#);
        let q = JsonPathQuery::parse("$.*").unwrap();
        let report = run_query(&q, &root, &QueryOptions::default(), u64::MAX).unwrap();
        assert_eq!(report.matches, 2);
        assert_eq!(
            report.text,
            "[\n  {\n    \"x\": 1\n  },\n  [\n    true\n  ]\n]"
        );
        let with_paths = QueryOptions {
            with_paths: true,
            ..QueryOptions::default()
        };
        let report = run_query(&q, &root, &with_paths, u64::MAX).unwrap();
        assert_eq!(
            report.text,
            "[\n  {\n    \"path\": \"$['a']\",\n    \"value\": {\n      \"x\": 1\n    }\n  },\n  {\n    \"path\": \"$['b\\\\'c']\",\n    \"value\": [\n      true\n    ]\n  }\n]"
        );
        let none = JsonPathQuery::parse("$.missing").unwrap();
        let report = run_query(&none, &root, &QueryOptions::default(), u64::MAX).unwrap();
        assert_eq!((report.text.as_str(), report.matches), ("[]", 0));
    }

    #[test]
    fn normalized_paths_escape_names() {
        assert_eq!(
            normalized_path(&[Step::Name("a'b\\c\u{1f}\n"), Step::Index(3)]),
            "$['a\\'b\\\\c\\u001f\\n'][3]"
        );
    }

    #[test]
    fn output_and_work_are_bounded() {
        // Each nested value is repeated once per ancestor by $..*.
        let mut text = String::from("1");
        for _ in 0..60 {
            text = format!("[{text},{text}]");
            if text.len() > 200_000 {
                break;
            }
        }
        let root = doc(&text);
        let q = JsonPathQuery::parse("$..*").unwrap();
        let err = run_query(&q, &root, &QueryOptions::default(), 1024 * 1024).unwrap_err();
        assert!(matches!(err, DomainError::QueryLimit { .. }), "{err}");
        assert!(err.to_string().contains("output limit"), "{err}");

        // Quadratic filter on a wide array hits the step budget.
        let wide = doc(&format!(
            "[{}]",
            vec!["{\"x\":[1,2,3,4,5,6,7,8]}"; 20_000].join(",")
        ));
        let q = JsonPathQuery::parse("$..[?@..x]").unwrap();
        let err = run_query(&q, &wide, &QueryOptions::default(), u64::MAX);
        // Either finishes within the budget or stops with a QueryLimit; never hangs.
        if let Err(e) = err {
            assert!(matches!(e, DomainError::QueryLimit { .. }), "{e}");
        }
    }
}
