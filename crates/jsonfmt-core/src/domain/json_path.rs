//! JSON-path rendering for conversion diagnostics (`$`, `$.key`, `$[0]`,
//! `$["odd key"]`). Used by the converters to say *where* a value cannot be
//! represented.

use super::errors::safe_snippet;
use super::serialize::write_json_string;

/// One step of a JSON path used in conversion diagnostics.
#[derive(Debug, Clone, Copy)]
pub(crate) enum PathSeg<'a> {
    Key(&'a str),
    Index(usize),
}

/// Renders `$`, `$.key`, `$[0]` or `$["odd key"]`.
pub(crate) fn render_path(path: &[PathSeg<'_>]) -> String {
    let mut out = String::from("$");
    for seg in path {
        match seg {
            PathSeg::Index(i) => out.push_str(&format!("[{i}]")),
            PathSeg::Key(k) if is_identifier(k) => {
                out.push('.');
                out.push_str(k);
            }
            PathSeg::Key(k) => {
                out.push('[');
                write_json_string(&mut out, &safe_snippet(k));
                out.push(']');
            }
        }
    }
    out
}

fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_rendering() {
        assert_eq!(render_path(&[]), "$");
        assert_eq!(
            render_path(&[PathSeg::Key("a"), PathSeg::Index(2), PathSeg::Key("b c")]),
            "$.a[2][\"b c\"]"
        );
        assert_eq!(render_path(&[PathSeg::Key("1x")]), "$[\"1x\"]");
        assert_eq!(render_path(&[PathSeg::Key("q\"")]), "$[\"q\\\"\"]");
    }
}
