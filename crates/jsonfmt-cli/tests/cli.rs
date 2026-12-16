//! Black-box tests: launch the compiled `jsonfmt` binary as a user or script
//! would (Task 1083). Display variables are removed from the environment, so
//! on Linux these runs also prove the CLI needs no display server (Task 1091).
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_jsonfmt");

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn fixture(rel: &str) -> PathBuf {
    fixtures().join(rel)
}

fn jsonfmt(args: &[&str], stdin: Option<&[u8]>) -> Output {
    let mut cmd = Command::new(BIN);
    cmd.args(args)
        .env_remove("DISPLAY")
        .env_remove("WAYLAND_DISPLAY")
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("spawn jsonfmt");
    if let Some(data) = stdin {
        let mut pipe = child.stdin.take().expect("stdin pipe should exist");

        if let Err(error) = pipe.write_all(data) {
            assert_eq!(
                error.kind(),
                std::io::ErrorKind::BrokenPipe,
                "unexpected error writing to CLI stdin: {error}"
            );
        }
    }
    child.wait_with_output().unwrap()
}

fn code(o: &Output) -> i32 {
    o.status.code().expect("exited normally")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

fn stderr(o: &Output) -> String {
    String::from_utf8(o.stderr.clone()).unwrap()
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

// --- help, version, usage ---------------------------------------------------

#[test]
fn help_and_version_exit_zero_on_stdout() {
    let o = jsonfmt(&["--help"], None);
    assert_eq!(code(&o), 0);
    for word in [
        "format",
        "minify",
        "validate",
        "convert",
        "query",
        "diff",
        "Exit status",
    ] {
        assert!(stdout(&o).contains(word), "help missing {word}");
    }
    let o = jsonfmt(&["--version"], None);
    assert_eq!(code(&o), 0);
    assert_eq!(
        stdout(&o).trim(),
        format!("jsonfmt {}", env!("CARGO_PKG_VERSION"))
    );
    for sub in ["format", "minify", "validate", "convert"] {
        let o = jsonfmt(&[sub, "--help"], None);
        assert_eq!(code(&o), 0, "{sub} --help");
    }
}

#[test]
fn invalid_arguments_exit_two_with_stderr_only() {
    for args in [
        &[][..],
        &["bogus"],
        &["format", "--nope"],
        &["format", "--indent", "0"],
        &["format", "--indent", "wide"],
        &["convert"],
        &["convert", "--to", "toml"],
        &["convert", "--to", "csv", "--csv-formula", "maybe"],
        &["format", "a.json", "b.json"],
        &["minify", "--indent", "2"],
    ] {
        let o = jsonfmt(args, None);
        assert_eq!(code(&o), 2, "{args:?}: {}", stderr(&o));
        assert!(
            o.stdout.is_empty() || args.is_empty(),
            "{args:?} wrote to stdout"
        );
        assert!(!stderr(&o).is_empty(), "{args:?}");
    }
}

// --- format / minify ----------------------------------------------------------

#[test]
fn format_from_stdin_file_and_dash() {
    let expected = "{\n  \"a\": [\n    1,\n    2\n  ]\n}\n";
    let o = jsonfmt(&["format"], Some(b"{\"a\":[1,2]}"));
    assert_eq!(
        (code(&o), stdout(&o).as_str(), stderr(&o).as_str()),
        (0, expected, "")
    );
    let o = jsonfmt(&["format", "-"], Some(b"{\"a\":[1,2]}"));
    assert_eq!(stdout(&o), expected);

    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.json");
    fs::write(&input, "{\"a\":[1,2]}").unwrap();
    let o = jsonfmt(&["format", s(&input)], None);
    assert_eq!(stdout(&o), expected);
}

#[test]
fn format_options() {
    let o = jsonfmt(
        &["format", "--indent", "tab", "--sort-keys"],
        Some(b"{\"b\":1,\"a\":{\"d\":1,\"c\":2}}"),
    );
    assert_eq!(
        stdout(&o),
        "{\n\t\"a\": {\n\t\t\"c\": 2,\n\t\t\"d\": 1\n\t},\n\t\"b\": 1\n}\n"
    );
    let o = jsonfmt(&["format", "-i", "4"], Some(b"[1]"));
    assert_eq!(stdout(&o), "[\n    1\n]\n");
}

#[test]
fn minify_and_crlf_input() {
    let o = jsonfmt(
        &["minify"],
        Some(b"{\r\n  \"a\" : [ 1 , true , null ]\r\n}\r\n"),
    );
    assert_eq!(
        (code(&o), stdout(&o).as_str()),
        (0, "{\"a\":[1,true,null]}\n")
    );
    let o = jsonfmt(&["minify", "-s"], Some(b"{\"b\":1,\"a\":2}"));
    assert_eq!(stdout(&o), "{\"a\":2,\"b\":1}\n");
}

#[test]
fn top_level_primitives() {
    for v in ["42", "\"s\"", "true", "null"] {
        let o = jsonfmt(&["format"], Some(v.as_bytes()));
        assert_eq!(stdout(&o), format!("{v}\n"));
    }
}

// --- validate -----------------------------------------------------------------

#[test]
fn validate_reports_on_stderr_and_uses_exit_codes() {
    let o = jsonfmt(&["validate"], Some(b"[1]"));
    assert_eq!(code(&o), 0);
    assert!(o.stdout.is_empty(), "validate never writes to stdout");
    assert!(stderr(&o).contains("<stdin>: valid JSON (array)"));

    let o = jsonfmt(&["validate", "-q"], Some(b"[1]"));
    assert_eq!((code(&o), o.stderr.len()), (0, 0));

    let bad = fixture("invalid/trailing_comma.json");
    let o = jsonfmt(&["validate", s(&bad)], None);
    assert_eq!(code(&o), 1);
    let err = stderr(&o);
    assert!(
        err.contains("trailing_comma.json: invalid JSON at line 1, column 17"),
        "{err}"
    );
}

#[test]
fn validate_batch_continues_and_returns_first_failure() {
    let good = fixture("valid/config.json");
    let bad = fixture("invalid/duplicate_key.json");
    let missing = fixture("valid/does-not-exist.json");
    let o = jsonfmt(&["validate", s(&good), s(&missing), s(&bad)], None);
    assert_eq!(code(&o), 3, "first failure is the missing file (I/O)");
    let err = stderr(&o);
    assert!(err.contains("config.json: valid JSON (object)"), "{err}");
    assert!(err.contains("does-not-exist.json: could not read"), "{err}");
    assert!(
        err.contains("duplicate object key \"id\" at line 3"),
        "{err}"
    );

    let o = jsonfmt(&["validate", "-", "-"], Some(b"1"));
    assert_eq!(code(&o), 2);
}

#[test]
fn every_invalid_fixture_exits_one() {
    for entry in fs::read_dir(fixtures().join("invalid")).unwrap() {
        let path = entry.unwrap().path();
        let o = jsonfmt(&["validate", s(&path)], None);
        assert_eq!(code(&o), 1, "{}: {}", path.display(), stderr(&o));
        assert!(o.stdout.is_empty());
    }
}

// --- encodings ------------------------------------------------------------------

#[test]
fn encodings() {
    let o = jsonfmt(&["minify"], Some(b"\xEF\xBB\xBF{\"a\": 1}"));
    assert_eq!(
        (code(&o), stdout(&o).as_str()),
        (0, "{\"a\":1}\n"),
        "UTF-8 BOM accepted"
    );
    let o = jsonfmt(&["minify"], Some(b"\xFF\xFE{\x00}\x00"));
    assert_eq!(code(&o), 1);
    assert!(stderr(&o).contains("UTF-16"), "{}", stderr(&o));
    let o = jsonfmt(&["minify"], Some(b"[\"\xC3\x28\"]"));
    assert_eq!(code(&o), 1);
    assert!(stderr(&o).contains("invalid UTF-8"));
    let o = jsonfmt(&["minify"], Some("[\"héllo 😀\"]".as_bytes()));
    assert_eq!(stdout(&o), "[\"héllo 😀\"]\n");
}

// --- errors and exit codes ------------------------------------------------------

#[test]
fn exit_codes_for_each_error_class() {
    let o = jsonfmt(&["format"], Some(b"{\"a\":}"));
    assert_eq!(code(&o), 1);
    assert!(o.stdout.is_empty());

    let o = jsonfmt(&["format"], Some(b"   "));
    assert_eq!(code(&o), 1);
    assert!(stderr(&o).contains("input is empty"));

    let o = jsonfmt(&["format", s(&fixture("nope/missing.json"))], None);
    assert_eq!(code(&o), 3);
    let o = jsonfmt(&["format", s(&fixtures())], None);
    assert_eq!(code(&o), 3, "directory as input");

    let o = jsonfmt(&["convert", "--to", "csv"], Some(b"[{\"a\":{\"b\":1}}]"));
    assert_eq!(code(&o), 4);
    assert!(stderr(&o).contains("$[0].a"), "{}", stderr(&o));
    assert!(o.stdout.is_empty());

    let deep = format!("{}{}", "[".repeat(101), "]".repeat(101));
    let o = jsonfmt(&["validate"], Some(deep.as_bytes()));
    assert_eq!(code(&o), 5);
    assert!(stderr(&o).contains("nesting depth exceeds the limit of 100"));
}

#[test]
fn oversized_stdin_is_rejected_with_bounded_memory() {
    // 64 MiB + 1 byte of whitespace: rejected by the limit, not parsed.
    let big = vec![b' '; 64 * 1024 * 1024 + 1];
    let o = jsonfmt(&["validate"], Some(&big));
    assert_eq!(code(&o), 5, "{}", stderr(&o));
    assert!(stderr(&o).contains("exceeds the 64 MiB size limit"));
}

// --- output files and overwrite safety --------------------------------------------

#[test]
fn output_file_is_created_and_stdout_stays_empty() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.json");
    let o = jsonfmt(&["minify", "-o", s(&out)], Some(b"[ 1 ]"));
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(o.stdout.is_empty());
    assert_eq!(fs::read_to_string(&out).unwrap(), "[1]\n");
    // "-o -" means stdout.
    let o = jsonfmt(&["minify", "-o", "-"], Some(b"[ 1 ]"));
    assert_eq!(stdout(&o), "[1]\n");
}

#[test]
fn existing_output_is_never_overwritten_without_force() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.json");
    fs::write(&out, "precious").unwrap();
    let o = jsonfmt(&["minify", "-o", s(&out)], Some(b"[1]"));
    assert_eq!(code(&o), 3);
    assert!(stderr(&o).contains("already exists"), "{}", stderr(&o));
    assert!(stderr(&o).contains("--force"));
    assert_eq!(fs::read_to_string(&out).unwrap(), "precious");

    let o = jsonfmt(&["minify", "-o", s(&out), "--force"], Some(b"[1]"));
    assert_eq!(code(&o), 0);
    assert_eq!(fs::read_to_string(&out).unwrap(), "[1]\n");
}

#[test]
fn failed_run_leaves_existing_output_intact() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out.json");
    fs::write(&out, "precious").unwrap();
    let o = jsonfmt(&["format", "-o", s(&out), "--force"], Some(b"{broken"));
    assert_eq!(code(&o), 1);
    assert_eq!(fs::read_to_string(&out).unwrap(), "precious");
    let o = jsonfmt(
        &["convert", "--to", "csv", "-o", s(&out), "-f"],
        Some(b"42"),
    );
    assert_eq!(code(&o), 4);
    assert_eq!(fs::read_to_string(&out).unwrap(), "precious");
    let names: Vec<_> = fs::read_dir(dir.path()).unwrap().collect();
    assert_eq!(names.len(), 1, "no temporary files left behind");
}

#[test]
fn input_output_conflict_requires_force() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("data.json");
    fs::write(&file, "{\"a\":1}").unwrap();
    let o = jsonfmt(&["format", s(&file), "-o", s(&file)], None);
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("is the input file"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\"a\":1}");
    let o = jsonfmt(&["format", s(&file), "-o", s(&file), "--force"], None);
    assert_eq!(code(&o), 0);
    assert_eq!(fs::read_to_string(&file).unwrap(), "{\n  \"a\": 1\n}\n");
}

#[test]
fn unwritable_destination_is_an_io_error() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("missing-dir").join("out.json");
    let o = jsonfmt(&["minify", "-o", s(&out)], Some(b"1"));
    assert_eq!(code(&o), 3, "{}", stderr(&o));
    let o = jsonfmt(&["minify", "-o", s(dir.path()), "-f"], Some(b"1"));
    assert_eq!(code(&o), 3, "directory as output");
}

// --- conversions --------------------------------------------------------------------

#[test]
fn conversions_match_golden_files() {
    for (args, golden) in [
        (&["convert", "--to", "xml"][..], "people.xml"),
        (&["convert", "--to", "csv"], "people.csv"),
        (&["convert", "-t", "yaml"], "people.yaml"),
        (&["convert", "-t", "yml"], "people.yaml"),
    ] {
        let mut full = args.to_vec();
        let input = fixture("valid/people.json");
        full.push(s(&input));
        let o = jsonfmt(&full, None);
        assert_eq!(code(&o), 0, "{args:?}: {}", stderr(&o));
        let expected = fs::read_to_string(fixture(&format!("expected/{golden}"))).unwrap();
        let expected = if expected.ends_with('\n') {
            expected
        } else {
            format!("{expected}\n")
        };
        assert_eq!(stdout(&o), expected, "{args:?}");
    }
}

#[test]
fn csv_formula_policies() {
    let input = b"[{\"a\":\"=1+1\"}]";
    let o = jsonfmt(&["convert", "--to", "csv"], Some(input));
    assert_eq!(stdout(&o), "a\r\n'=1+1\r\n");
    let o = jsonfmt(
        &["convert", "--to", "csv", "--csv-formula", "off"],
        Some(input),
    );
    assert_eq!(stdout(&o), "a\r\n=1+1\r\n");
    let o = jsonfmt(
        &["convert", "--to", "csv", "--csv-formula", "reject"],
        Some(input),
    );
    assert_eq!(code(&o), 4);
}

#[test]
fn incompatible_combinations_exit_two() {
    let o = jsonfmt(&["convert", "--to", "csv", "--indent", "4"], Some(b"[]"));
    assert_eq!(code(&o), 2);
    let o = jsonfmt(
        &["convert", "--to", "yaml", "--csv-formula", "off"],
        Some(b"[]"),
    );
    assert_eq!(code(&o), 2);
}

/// Regression: user-reported order document (escaped quote in a nested
/// string) is accepted from a file and from stdin with CRLF line endings.
#[test]
fn regression_order_document_with_escaped_quote() {
    let path = fixture("regression/order_escaped_quote.json");
    let o = jsonfmt(&["validate", s(&path)], None);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stderr(&o).contains("valid JSON (object)"));

    let original = fs::read_to_string(&path).unwrap();
    let o = jsonfmt(&["format", s(&path)], None);
    assert_eq!(
        (code(&o), stdout(&o)),
        (0, original.clone()),
        "format is a no-op on this file"
    );

    let crlf = original.replace('\n', "\r\n");
    let o = jsonfmt(&["minify"], Some(crlf.as_bytes()));
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(
        stdout(&o).contains(r#""title":"Ultrabook 14\"""#),
        "{}",
        stdout(&o)
    );
}

// --- type generation (Task 1058) --------------------------------------------------

#[test]
fn type_generation_targets_match_golden_files_and_aliases() {
    for (args, golden) in [
        (&["convert", "--to", "typescript"][..], "people.ts"),
        (&["convert", "-t", "ts"], "people.ts"),
        (&["convert", "--to", "json-schema"], "people.schema.json"),
        (&["convert", "-t", "schema"], "people.schema.json"),
    ] {
        let mut full = args.to_vec();
        let input = fixture("valid/people.json");
        full.push(s(&input));
        let o = jsonfmt(&full, None);
        assert_eq!(code(&o), 0, "{args:?}: {}", stderr(&o));
        let expected = fs::read_to_string(fixture(&format!("expected/{golden}"))).unwrap();
        // Like every output: exactly one trailing newline.
        let expected = if expected.ends_with('\n') {
            expected
        } else {
            format!("{expected}\n")
        };
        assert_eq!(stdout(&o), expected, "{args:?}");
    }
}

#[test]
fn type_generation_options_and_errors() {
    // --indent applies; --csv-formula does not.
    let o = jsonfmt(
        &["convert", "--to", "ts", "--indent", "tab"],
        Some(br#"{"a":1}"#),
    );
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(stdout(&o).contains("export interface Root {\n\ta: number;\n}"));
    let o = jsonfmt(
        &["convert", "--to", "schema", "--csv-formula", "off"],
        Some(b"{}"),
    );
    assert_eq!(code(&o), 2);
    // Invalid input keeps the usual exit status and message.
    let o = jsonfmt(&["convert", "--to", "typescript"], Some(b"{\"a\":"));
    assert_eq!(code(&o), 1);
    assert!(o.stdout.is_empty());
    assert!(stderr(&o).contains("invalid JSON"), "{}", stderr(&o));
    // Unknown targets list every supported one.
    let o = jsonfmt(&["convert", "--to", "toml"], Some(b"{}"));
    assert_eq!(code(&o), 2);
    assert!(
        stderr(&o).contains("typescript, json-schema"),
        "{}",
        stderr(&o)
    );
}

// --- JSONPath query (Task 1059) ----------------------------------------------------

const STORE: &[u8] = br#"{"store":{"book":[
  {"title":"Sayings","price":8.95},
  {"title":"Sword","price":12.99},
  {"title":"Moby","price":8.99,"isbn":"0-553"}]}}"#;

#[test]
fn query_prints_matches_as_a_json_array() {
    let o = jsonfmt(&["query", "$.store.book[?@.price < 10].title"], Some(STORE));
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(stdout(&o), "[\n  \"Sayings\",\n  \"Moby\"\n]\n");
    assert!(o.stderr.is_empty());

    let o = jsonfmt(&["query", "--paths", "$..isbn"], Some(STORE));
    assert_eq!(
        stdout(&o),
        "[\n  {\n    \"path\": \"$['store']['book'][2]['isbn']\",\n    \"value\": \"0-553\"\n  }\n]\n"
    );

    // No match is a successful, empty result.
    let o = jsonfmt(&["query", "$.store.music"], Some(STORE));
    assert_eq!((code(&o), stdout(&o).as_str()), (0, "[]\n"));

    // Options shared with format.
    let o = jsonfmt(&["query", "-i", "4", "-s", "$.store.book[1]"], Some(STORE));
    assert_eq!(
        stdout(&o),
        "[\n    {\n        \"price\": 12.99,\n        \"title\": \"Sword\"\n    }\n]\n"
    );
}

#[test]
fn query_reads_files_and_writes_outputs_safely() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in.json");
    fs::write(&input, STORE).unwrap();
    let out = dir.path().join("out.json");
    let o = jsonfmt(&["query", "$..price", s(&input), "-o", s(&out)], None);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert!(o.stdout.is_empty());
    assert_eq!(
        fs::read_to_string(&out).unwrap(),
        "[\n  8.95,\n  12.99,\n  8.99\n]\n"
    );
    // Existing output is protected exactly as for other commands.
    let o = jsonfmt(&["query", "$", s(&input), "-o", s(&out)], None);
    assert_eq!(code(&o), 3);
    assert!(stderr(&o).contains("--force"));
}

#[test]
fn invalid_queries_are_usage_errors_and_read_no_input() {
    for (query, message) in [
        ("store.book", "must start with $"),
        (".items[] | .id", "must start with $"), // jq syntax is not supported (D19)
        ("$.items[*] | .id", "unexpected character"),
        ("$.store[", "query ended"),
        ("$[?@.price <]", "in a filter expression"),
        ("$[?match(@.title, 'S.*')]", "not supported"),
        ("$ ", "whitespace"),
        ("$[?@[ 0 ] == 1]", "whitespace inside its brackets"), // RFC 9535 singular query
    ] {
        // stdin is a terminal-less null device: a valid query would try to read it.
        let o = jsonfmt(&["query", query, "does-not-exist.json"], None);
        assert_eq!(code(&o), 2, "{query}: {}", stderr(&o));
        assert!(
            stderr(&o).contains("invalid JSONPath query at position"),
            "{query}: {}",
            stderr(&o)
        );
        assert!(stderr(&o).contains(message), "{query}: {}", stderr(&o));
        assert!(o.stdout.is_empty());
    }
    // Input errors keep their own exit status.
    let o = jsonfmt(&["query", "$"], Some(b"[1,"));
    assert_eq!(code(&o), 1);
    let o = jsonfmt(&["query", "$", "does-not-exist.json"], None);
    assert_eq!(code(&o), 3);
}

// --- structural diff (Task 1060) ----------------------------------------------------

fn two_files(left: &str, right: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let (l, r) = (dir.path().join("left.json"), dir.path().join("right.json"));
    fs::write(&l, left).unwrap();
    fs::write(&r, right).unwrap();
    (dir, l, r)
}

#[test]
fn diff_reports_differences_with_exit_six() {
    let (_dir, l, r) = two_files(
        r#"{"name":"Ann","age":30,"tags":["a","b"],"addr":{"city":"Oslo"}}"#,
        r#"{"age":31,"name":"Ann","tags":["a"],"addr":{"city":"Bergen","zip":"5003"},"email":null}"#,
    );
    let o = jsonfmt(&["diff", s(&l), s(&r)], None);
    assert_eq!(code(&o), 6, "{}", stderr(&o));
    assert!(o.stderr.is_empty());
    assert_eq!(
        stdout(&o),
        "~ $['age']: 30 → 31
- $['tags'][1]: \"b\"
~ $['addr']['city']: \"Oslo\" → \"Bergen\"
+ $['addr']['zip']: \"5003\"
+ $['email']: null
5 differences (2 added, 1 removed, 2 changed).
"
    );
}

#[test]
fn diff_of_equal_documents_exits_zero() {
    // Member order and number spelling do not matter; formatting never does.
    let (_dir, l, r) = two_files(
        "{\"a\": 1, \"b\": [1.0, null]}",
        "{\n  \"b\": [1, null],\n  \"a\": 1e0\n}\n",
    );
    let o = jsonfmt(&["diff", s(&l), s(&r)], None);
    assert_eq!(code(&o), 0, "{}", stderr(&o));
    assert_eq!(
        stdout(&o),
        "No differences: the documents are structurally equal.\n"
    );
    let o = jsonfmt(&["diff", "--format", "json-patch", s(&l), s(&r)], None);
    assert_eq!((code(&o), stdout(&o).as_str()), (0, "[]\n"));
}

#[test]
fn diff_json_patch_and_stdin() {
    let (_dir, l, _r) = two_files(r#"{"a":[1,2,3]}"#, "");
    let o = jsonfmt(
        &["diff", "--format", "json-patch", "-i", "tab", s(&l), "-"],
        Some(br#"{"a":[1,5]}"#),
    );
    assert_eq!(code(&o), 6, "{}", stderr(&o));
    assert!(
        o.stderr.is_empty(),
        "differences are a result, not a diagnostic"
    );
    let patch: serde_json::Value = serde_json::from_str(&stdout(&o)).unwrap();
    assert_eq!(
        patch,
        serde_json::json!([
            {"op": "replace", "path": "/a/1", "value": 5, "old": 2},
            {"op": "remove", "path": "/a/2", "old": 3}
        ])
    );
    assert!(stdout(&o).contains("\n\t{"), "tab indentation");
}

#[test]
fn diff_errors_name_the_document_and_keep_exit_codes() {
    let (_dir, l, r) = two_files("[1]", "[1,");
    let o = jsonfmt(&["diff", s(&l), s(&r)], None);
    assert_eq!(code(&o), 1);
    assert!(
        stderr(&o).contains("right.json: invalid JSON"),
        "{}",
        stderr(&o)
    );
    assert!(o.stdout.is_empty());
    let o = jsonfmt(&["diff", s(&l), "missing.json"], None);
    assert_eq!(code(&o), 3);
    let o = jsonfmt(&["diff", "-", "-"], Some(b"[]"));
    assert_eq!(code(&o), 2);
    assert!(stderr(&o).contains("only be given once"));
    let o = jsonfmt(&["diff", "-i", "4", s(&l), s(&l)], None);
    assert_eq!(code(&o), 2, "--indent needs json-patch");
    let o = jsonfmt(&["diff", "--format", "html", s(&l), s(&l)], None);
    assert_eq!(code(&o), 2);
    let o = jsonfmt(&["diff", s(&l)], None);
    assert_eq!(code(&o), 2, "two documents are required");
}

#[test]
fn diff_output_file_is_protected() {
    let (dir, l, r) = two_files("[1]", "[2]");
    let out = dir.path().join("report.txt");
    let o = jsonfmt(&["diff", s(&l), s(&r), "-o", s(&out)], None);
    assert_eq!(code(&o), 6);
    assert!(o.stdout.is_empty());
    assert!(
        fs::read_to_string(&out)
            .unwrap()
            .starts_with("~ $[0]: 1 → 2")
    );
    let o = jsonfmt(&["diff", s(&l), s(&r), "-o", s(&out)], None);
    assert_eq!(code(&o), 3, "existing output needs --force");
    let o = jsonfmt(&["diff", s(&l), s(&r), "-o", s(&l)], None);
    assert_eq!(code(&o), 2, "never overwrite an input without --force");
    assert!(stderr(&o).contains("is the input file"));
    assert_eq!(fs::read_to_string(&l).unwrap(), "[1]");
}

/// D16: exit status 6 is "documents differ", distinct from every error
/// status (1-5), and errors still win over differences.
#[test]
fn diff_exit_status_contract() {
    let (_dir, l, r) = two_files("[1]", "[2]");
    let differ = jsonfmt(&["diff", s(&l), s(&r)], None);
    assert_eq!(code(&differ), 6);
    assert!(!differ.stdout.is_empty() && differ.stderr.is_empty());
    for category in [1, 2, 3, 4, 5] {
        assert_ne!(code(&differ), category);
    }
    // An unreadable right side is an I/O error (3) even though the left exists.
    let o = jsonfmt(&["diff", s(&l), "missing.json"], None);
    assert_eq!(code(&o), 3);
    assert!(o.stdout.is_empty() && !o.stderr.is_empty());
    // --help documents the status.
    let help = jsonfmt(&["--help"], None);
    assert!(stdout(&help).contains("6  documents differ (diff only; not an error)"));
}
