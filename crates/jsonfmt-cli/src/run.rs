//! Subcommand workflows (Tasks 1064, 1081, 1092; 1059 query, 1060 diff; v0.3.0:
//! 1128 JSON Lines, 1129 repair, 1130 patch, 1131 redact, 1132/1133 import):
//! build a core command from the parsed arguments, run it through the shared
//! `AppContext`, and route the result. Input/output lives in `io`, error
//! reporting in `failure`.

use std::path::{Path, PathBuf};

use jsonfmt_core::infrastructure::fs::write_output_file;
use jsonfmt_core::{
    AppContext, Command, CommandOutput, ConvertJson, ConvertOptions, CsvImportOptions, DiffFormat,
    DiffOptions, FormatJson, FormatOptions, ImportJson, ImportOptions, InputFormat, JsonDocument,
    JsonPathQuery, LinesAction, LinesJson, MinifyJson, OutputFormat, PatchKind, QueryJson,
    QueryOptions, RedactJson, RedactOptions, RepairJson, ValidateJson, with_trailing_newline,
};

use crate::args::{
    Cli, CommandArgs, ConvertArgs, ConvertTarget, DiffArgs, InputArg, OutputArgs, PatchArgs,
    RedactArgs, RepairArgs,
};
use crate::failure::Failure;
use crate::io::{Source, Streams, check_destination, read_source, write_stdout};

/// Runs one parsed command line and returns the process exit status.
pub fn run(cli: Cli, ctx: &AppContext, streams: &mut Streams<'_>) -> u8 {
    let result = match cli.command {
        CommandArgs::Format(a) => {
            let options = FormatOptions {
                indent: a.indent,
                sort_keys: a.sort_keys,
            };
            transform(ctx, streams, &a.input, &a.output, |input| {
                Command::Format(FormatJson { input, options })
            })
        }
        CommandArgs::Minify(a) => {
            let sort_keys = a.sort_keys;
            let jsonl = a.jsonl || is_json_lines(a.input.input.as_deref());
            transform(ctx, streams, &a.input, &a.output, |input| {
                if jsonl {
                    Command::Lines(LinesJson {
                        input,
                        action: LinesAction::Minify { sort_keys },
                    })
                } else {
                    Command::Minify(MinifyJson { input, sort_keys })
                }
            })
        }
        CommandArgs::Convert(a) => match convert_command(&a) {
            Ok(build) => transform(ctx, streams, &a.input, &a.output, build),
            Err(f) => Err(f),
        },
        CommandArgs::Query(a) => {
            // Parse the query first: a bad query is a usage error and costs no I/O.
            let query = match JsonPathQuery::parse(&a.query) {
                Ok(q) => q,
                Err(error) => {
                    let f = Failure::domain(None, error);
                    f.report(streams.stderr);
                    return f.exit_code();
                }
            };
            let options = QueryOptions {
                indent: a.indent,
                sort_keys: a.sort_keys,
                with_paths: a.paths,
            };
            transform(ctx, streams, &a.input, &a.output, |input| {
                Command::Query(QueryJson {
                    input,
                    query,
                    options,
                })
            })
        }
        CommandArgs::Validate(a) => return validate(ctx, streams, &a.inputs, a.quiet, a.jsonl),
        CommandArgs::Update(a) => return crate::update::run(&a, streams),
        CommandArgs::Diff(a) => return finish(diff(ctx, streams, &a), streams),
        CommandArgs::Repair(a) => return finish(repair(ctx, streams, &a), streams),
        CommandArgs::Patch(a) => patch(ctx, streams, &a),
        CommandArgs::Redact(a) => redact(ctx, streams, &a),
    };
    finish(result.map(|()| 0), streams)
}

/// Reports a failure and turns it into the exit status.
fn finish(result: Result<u8, Failure>, streams: &mut Streams<'_>) -> u8 {
    match result {
        Ok(code) => code,
        Err(f) => {
            f.report(streams.stderr);
            f.exit_code()
        }
    }
}

/// True when the file name says JSON Lines (`.jsonl`, `.ndjson`).
fn is_json_lines(path: Option<&Path>) -> bool {
    path.and_then(Path::file_name)
        .and_then(|name| name.to_str())
        .is_some_and(|name| InputFormat::from_file_name(name) == InputFormat::JsonLines)
}

type BuildCommand = Box<dyn FnOnce(String) -> Command>;

/// `convert`: JSON to a target format, or (`--to json`) any input format to
/// JSON. The input format is `--from`, else the file extension when
/// converting `--to json`, else JSON. Option combinations that would do
/// nothing are usage errors (Task 1082).
fn convert_command(a: &ConvertArgs) -> Result<BuildCommand, Failure> {
    let has_csv_input_options = a.csv_header.is_some() || a.csv_types || a.csv_delimiter.is_some();
    match a.to {
        ConvertTarget::Json => {
            let from = a.from.unwrap_or_else(|| {
                a.input
                    .input
                    .as_deref()
                    .filter(|p| p.as_os_str() != "-")
                    .and_then(Path::file_name)
                    .and_then(|name| name.to_str())
                    .map_or(InputFormat::Json, InputFormat::from_file_name)
            });
            if a.csv_formula.is_some() {
                return Err(Failure::Usage(
                    "--csv-formula only applies to --to csv, not --to json".into(),
                ));
            }
            if from != InputFormat::Csv && has_csv_input_options {
                return Err(Failure::Usage(format!(
                    "--csv-header, --csv-types and --csv-delimiter only apply to --from csv, \
                     not {}",
                    describe_source(a.from, from)
                )));
            }
            let options = ImportOptions {
                csv: CsvImportOptions {
                    no_header: a.csv_header == Some(false),
                    infer_types: a.csv_types,
                    delimiter: a.csv_delimiter.unwrap_or_default(),
                },
            };
            let format = FormatOptions {
                indent: a.indent.unwrap_or_default(),
                sort_keys: a.sort_keys,
            };
            Ok(Box::new(move |input| {
                Command::Import(ImportJson {
                    input,
                    from,
                    options,
                    format,
                })
            }))
        }
        ConvertTarget::Format(target) => {
            if let Some(from) = a.from.filter(|f| *f != InputFormat::Json) {
                return Err(Failure::Usage(format!(
                    "--from {} can only be converted --to json (convert the JSON result in a \
                     second step)",
                    from.as_str()
                )));
            }
            if has_csv_input_options {
                return Err(Failure::Usage(
                    "--csv-header, --csv-types and --csv-delimiter only apply to --from csv \
                     --to json"
                        .into(),
                ));
            }
            check_convert_options(target, a.indent.is_some(), a.csv_formula.is_some())?;
            let options = ConvertOptions {
                indent: a.indent.unwrap_or_default(),
                sort_keys: a.sort_keys,
                csv_formula_policy: a.csv_formula.unwrap_or_default(),
            };
            Ok(Box::new(move |input| {
                Command::Convert(ConvertJson {
                    input,
                    target,
                    options,
                })
            }))
        }
    }
}

/// "--from yaml" or "a .yaml file" in a usage error.
fn describe_source(explicit: Option<InputFormat>, from: InputFormat) -> String {
    match explicit {
        Some(f) => format!("--from {}", f.as_str()),
        None => format!("{} input", from.display_name()),
    }
}

/// Rejects option combinations that would silently do nothing (Task 1082).
fn check_convert_options(
    to: OutputFormat,
    has_indent: bool,
    has_csv_formula: bool,
) -> Result<(), Failure> {
    if matches!(to, OutputFormat::Csv | OutputFormat::JsonLines) && has_indent {
        return Err(Failure::Usage(format!(
            "--indent cannot be used with --to {} ({} has no indentation)",
            to.as_str(),
            to.display_name()
        )));
    }
    if to != OutputFormat::Csv && has_csv_formula {
        return Err(Failure::Usage(format!(
            "--csv-formula only applies to --to csv, not --to {}",
            to.as_str()
        )));
    }
    Ok(())
}

/// format / minify / convert / redact: one input, one output.
fn transform(
    ctx: &AppContext,
    streams: &mut Streams<'_>,
    input: &InputArg,
    output: &OutputArgs,
    build: impl FnOnce(String) -> Command,
) -> Result<(), Failure> {
    let source = Source::from_arg(input.input.as_deref());
    let destination = output.output.as_deref().filter(|p| p.as_os_str() != "-");
    if let Some(dest) = destination {
        check_destination(&source, dest, output.force)?;
    }

    let text = read_source(&source, streams, ctx.limits())?;
    let output_text = match ctx.dispatch(build(text)) {
        Ok(output) => output.into_text().unwrap_or_default(),
        Err(error) => return Err(Failure::domain(Some(source.name()), error)),
    };
    emit(streams, destination, output.force, &output_text)
}

/// Writes a result to the destination file (atomically) or to stdout, with
/// exactly one trailing newline.
fn emit(
    streams: &mut Streams<'_>,
    destination: Option<&Path>,
    force: bool,
    text: &str,
) -> Result<(), Failure> {
    let bytes = with_trailing_newline(text);
    match destination {
        Some(dest) => write_output_file(dest, bytes.as_bytes(), force)
            .map_err(|error| Failure::domain(None, error)),
        None => write_stdout(streams.stdout, bytes.as_bytes()),
    }
}

/// Reads and strictly parses one document; errors name the source.
fn parse_source(
    ctx: &AppContext,
    streams: &mut Streams<'_>,
    source: &Source,
) -> Result<JsonDocument, Failure> {
    let text = read_source(source, streams, ctx.limits())?;
    ctx.parse(&text)
        .map_err(|error| Failure::domain(Some(source.name()), error))
}

/// Refuses two documents from standard input.
fn one_stdin(a: &Source, b: &Source) -> Result<(), Failure> {
    if matches!(a, Source::Stdin { .. }) && matches!(b, Source::Stdin { .. }) {
        return Err(Failure::Usage(
            "standard input (\"-\") can only be given once".into(),
        ));
    }
    Ok(())
}

/// Exit status of `diff` when the documents differ, and of `repair --check`
/// when the input needs repairs (not errors; docs/CLI.md §3).
pub const DIFFERENCES_FOUND: u8 = 6;

/// diff (Task 1060): read and parse both documents (errors name the file),
/// compare, write the report. Exit 0 when equal, [`DIFFERENCES_FOUND`] otherwise.
fn diff(ctx: &AppContext, streams: &mut Streams<'_>, a: &DiffArgs) -> Result<u8, Failure> {
    let left = Source::from_arg(Some(&a.left));
    let right = Source::from_arg(Some(&a.right));
    one_stdin(&left, &right)?;
    if a.indent.is_some() && a.format == DiffFormat::Text {
        return Err(Failure::Usage(
            "--indent only applies to --format json-patch".into(),
        ));
    }
    let destination = a.output.output.as_deref().filter(|p| p.as_os_str() != "-");
    if let Some(dest) = destination {
        check_destination(&left, dest, a.output.force)?;
        check_destination(&right, dest, a.output.force)?;
    }
    let left_doc = parse_source(ctx, streams, &left)?;
    let right_doc = parse_source(ctx, streams, &right)?;
    let options = DiffOptions {
        format: a.format,
        indent: a.indent.unwrap_or_default(),
    };
    let report = ctx.compare(&left_doc, &right_doc, &options);
    emit(streams, destination, a.output.force, &report.text)?;
    Ok(if report.is_identical() {
        0
    } else {
        DIFFERENCES_FOUND
    })
}

/// repair (Task 1129): the repaired JSON goes to the output, one line per
/// repair (location and kind, never content) to stderr. With `--check`
/// nothing is written: exit 0 when the input is valid JSON,
/// [`DIFFERENCES_FOUND`] when it needs repairs.
fn repair(ctx: &AppContext, streams: &mut Streams<'_>, a: &RepairArgs) -> Result<u8, Failure> {
    let source = Source::from_arg(a.input.input.as_deref());
    let destination = a.output.output.as_deref().filter(|p| p.as_os_str() != "-");
    if let Some(dest) = destination {
        check_destination(&source, dest, a.output.force)?;
    }
    let text = read_source(&source, streams, ctx.limits())?;
    let name = source.name();
    let report = ctx
        .repair(&RepairJson { input: text })
        .map_err(|error| Failure::domain(Some(name.clone()), error))?;
    // One write: stderr is unbuffered, and a large input can need many repairs.
    let mut lines = String::new();
    for repair in &report.repairs {
        lines.push_str(&format!("{name}: {repair}\n"));
    }
    let _ = streams.stderr.write_all(lines.as_bytes());
    if a.check {
        let _ = if report.repairs.is_empty() {
            writeln!(streams.stderr, "{name}: valid JSON, no repairs needed")
        } else {
            writeln!(streams.stderr, "{name}: {} needed", report.summary())
        };
        return Ok(if report.repairs.is_empty() {
            0
        } else {
            DIFFERENCES_FOUND
        });
    }
    emit(streams, destination, a.output.force, &report.text)?;
    let _ = writeln!(streams.stderr, "{name}: {}", report.summary());
    Ok(0)
}

/// patch (Task 1130): apply PATCH to DOC atomically; errors name the patch
/// file and the failing operation, never values.
fn patch(ctx: &AppContext, streams: &mut Streams<'_>, a: &PatchArgs) -> Result<(), Failure> {
    let document = Source::from_arg(Some(&a.document));
    let patch = Source::from_arg(Some(&a.patch));
    one_stdin(&document, &patch)?;
    let destination = a.output.output.as_deref().filter(|p| p.as_os_str() != "-");
    if let Some(dest) = destination {
        check_destination(&document, dest, a.output.force)?;
        check_destination(&patch, dest, a.output.force)?;
    }
    let document_value = parse_source(ctx, streams, &document)?;
    let patch_value = parse_source(ctx, streams, &patch)?;
    let kind = if a.merge {
        PatchKind::Merge
    } else {
        PatchKind::Json
    };
    let format = FormatOptions {
        indent: a.indent,
        sort_keys: a.sort_keys,
    };
    let text = ctx
        .patch(&document_value, &patch_value, kind, &format)
        .map_err(|error| Failure::domain(Some(patch.name()), error))?;
    emit(streams, destination, a.output.force, &text)
}

/// redact (Task 1131): the redacted JSON goes to the output, the number of
/// redacted values to stderr (never the values).
fn redact(ctx: &AppContext, streams: &mut Streams<'_>, a: &RedactArgs) -> Result<(), Failure> {
    // Checked before reading: a usage error must not wait for stdin.
    if a.keys.is_empty() && a.paths.is_empty() {
        return Err(Failure::Usage(
            "nothing to redact: give at least one --key or --path".into(),
        ));
    }
    let source = Source::from_arg(a.input.input.as_deref());
    let destination = a.output.output.as_deref().filter(|p| p.as_os_str() != "-");
    if let Some(dest) = destination {
        check_destination(&source, dest, a.output.force)?;
    }
    let text = read_source(&source, streams, ctx.limits())?;
    let options = RedactOptions {
        keys: a.keys.clone(),
        paths: a.paths.clone(),
        replacement: a.replacement.clone(),
        case_sensitive: a.case_sensitive,
        format: FormatOptions {
            indent: a.indent,
            sort_keys: a.sort_keys,
        },
    };
    let report = ctx
        .redact(&RedactJson {
            input: text,
            options,
        })
        .map_err(|error| Failure::domain(Some(source.name()), error))?;
    emit(streams, destination, a.output.force, &report.text)?;
    if !a.quiet {
        let _ = writeln!(
            streams.stderr,
            "{}: redacted {} value{}",
            source.name(),
            report.redacted,
            if report.redacted == 1 { "" } else { "s" }
        );
    }
    Ok(())
}

/// Validates every input (batch, read-only). Exit status is that of the
/// first failing input, or 0 when all are valid. `.jsonl`/`.ndjson` files,
/// and every input with `--jsonl`, are validated as JSON Lines.
fn validate(
    ctx: &AppContext,
    streams: &mut Streams<'_>,
    inputs: &[PathBuf],
    quiet: bool,
    jsonl: bool,
) -> u8 {
    let sources: Vec<Source> = if inputs.is_empty() {
        vec![Source::Stdin { explicit: false }]
    } else {
        inputs.iter().map(|p| Source::from_arg(Some(p))).collect()
    };
    if sources
        .iter()
        .filter(|s| matches!(s, Source::Stdin { .. }))
        .count()
        > 1
    {
        let f = Failure::Usage("standard input (\"-\") can only be given once".into());
        f.report(streams.stderr);
        return f.exit_code();
    }

    let mut status = 0u8;
    for source in &sources {
        let lines = jsonl || matches!(source, Source::File(p) if is_json_lines(Some(p)));
        let outcome = read_source(source, streams, ctx.limits()).and_then(|text| {
            let result = if lines {
                ctx.lines(&LinesJson {
                    input: text,
                    action: LinesAction::Validate,
                })
                .map(|output| match output {
                    CommandOutput::Lines(report) => format!(
                        "valid JSON Lines ({} record{})",
                        report.records,
                        if report.records == 1 { "" } else { "s" }
                    ),
                    _ => "valid JSON Lines".into(),
                })
            } else {
                ctx.validate(&ValidateJson { input: text })
                    .map(|report| format!("valid JSON ({})", report.kind))
            };
            result.map_err(|error| Failure::domain(Some(source.name()), error))
        });
        match outcome {
            Ok(summary) => {
                if !quiet {
                    let _ = writeln!(streams.stderr, "{}: {summary}", source.name());
                }
            }
            Err(f) => {
                f.report(streams.stderr);
                if status == 0 {
                    status = f.exit_code();
                }
            }
        }
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn run_args(args: &[&str], stdin: &str) -> (u8, String, String) {
        let cli =
            Cli::try_parse_from(std::iter::once("jsonfmt").chain(args.iter().copied())).unwrap();
        let mut input = stdin.as_bytes();
        let mut out = Vec::new();
        let mut err = Vec::new();
        let mut streams = Streams {
            stdin: &mut input,
            stdin_is_terminal: false,
            stdout: &mut out,
            stderr: &mut err,
        };
        let code = run(cli, &AppContext::new(), &mut streams);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    #[test]
    fn stdout_carries_only_data() {
        let (code, out, err) = run_args(&["format"], "{\"a\":1}");
        assert_eq!(
            (code, out.as_str(), err.as_str()),
            (0, "{\n  \"a\": 1\n}\n", "")
        );
    }

    #[test]
    fn errors_go_to_stderr_with_source_name() {
        let (code, out, err) = run_args(&["minify"], "[1,");
        assert_eq!(code, 1);
        assert_eq!(out, "");
        assert!(
            err.starts_with("jsonfmt: error: <stdin>: invalid JSON at line 1"),
            "{err}"
        );
    }

    #[test]
    fn incompatible_convert_options_are_usage_errors() {
        assert_eq!(
            run_args(&["convert", "--to", "csv", "--indent", "4"], "[]").0,
            2
        );
        assert_eq!(
            run_args(&["convert", "--to", "xml", "--csv-formula", "off"], "[]").0,
            2
        );
        assert_eq!(
            run_args(&["convert", "--to", "csv", "--csv-formula", "off"], "[]").0,
            0
        );
        assert_eq!(
            run_args(&["convert", "--to", "jsonl", "--indent", "2"], "[1]").0,
            2
        );
        for args in [
            &["convert", "--from", "yaml", "--to", "xml"][..],
            &["convert", "--to", "json", "--csv-types"],
            &[
                "convert",
                "--from",
                "yaml",
                "--to",
                "json",
                "--csv-delimiter",
                "tab",
            ],
            &["convert", "--to", "yaml", "--csv-header", "false"],
            &[
                "convert",
                "--from",
                "csv",
                "--to",
                "json",
                "--csv-formula",
                "off",
            ],
        ] {
            assert_eq!(run_args(args, "a").0, 2, "{args:?}");
        }
    }

    #[test]
    fn convert_to_json_reads_other_formats() {
        let (code, out, _) = run_args(
            &[
                "convert",
                "--from",
                "csv",
                "--to",
                "json",
                "--csv-types",
                "-i",
                "tab",
            ],
            "a,b\n1,x\n",
        );
        assert_eq!(
            (code, out.as_str()),
            (0, "[\n\t{\n\t\t\"a\": 1,\n\t\t\"b\": \"x\"\n\t}\n]\n")
        );
        let (code, out, _) = run_args(&["convert", "--from", "yaml", "--to", "json"], "a: 1\n");
        assert_eq!((code, out.as_str()), (0, "{\n  \"a\": 1\n}\n"));
        let (code, out, _) = run_args(&["convert", "--from", "jsonl", "--to", "json"], "1\n2\n");
        assert_eq!((code, out.as_str()), (0, "[\n  1,\n  2\n]\n"));
        let (code, out, _) = run_args(&["convert", "--to", "jsonl"], "[{\"a\": 1}, 2]");
        assert_eq!((code, out.as_str()), (0, "{\"a\":1}\n2\n"));
    }

    #[test]
    fn json_lines_validate_and_minify() {
        let (code, _, err) = run_args(&["validate", "--jsonl"], "1\n{}\n");
        assert_eq!(
            (code, err.as_str()),
            (0, "<stdin>: valid JSON Lines (2 records)\n")
        );
        let (code, _, err) = run_args(&["validate", "--jsonl"], "1\n\n2");
        assert_eq!(code, 1);
        assert!(err.contains("line 2, column 1"), "{err}");
        let (code, out, _) = run_args(&["minify", "--jsonl"], "[1, 2]\r\n{ }\r\n");
        assert_eq!((code, out.as_str()), (0, "[1,2]\n{}\n"));
    }

    #[test]
    fn repair_writes_json_and_reports_locations() {
        let (code, out, err) = run_args(&["repair"], "{a: 'b',}");
        assert_eq!((code, out.as_str()), (0, "{\"a\": \"b\"}\n"));
        assert_eq!(
            err,
            "<stdin>: line 1, column 2: quoted an unquoted object key\n\
             <stdin>: line 1, column 5: replaced single quotes with double quotes\n\
             <stdin>: line 1, column 8: removed a trailing comma\n\
             <stdin>: 3 repairs\n"
        );
        let (code, out, err) = run_args(&["repair", "--check"], "[1,]");
        assert_eq!((code, out.as_str()), (DIFFERENCES_FOUND, ""));
        assert!(err.ends_with("<stdin>: 1 repair needed\n"), "{err}");
        let (code, _, err) = run_args(&["repair", "--check"], "[1]");
        assert_eq!(
            (code, err.as_str()),
            (0, "<stdin>: valid JSON, no repairs needed\n")
        );
        assert_eq!(run_args(&["repair", "--check"], "[1 2]").0, 1);
    }

    #[test]
    fn redact_needs_a_selector_and_reports_a_count() {
        let (code, out, err) = run_args(&["redact"], "{}");
        assert_eq!((code, out.as_str()), (2, ""));
        assert!(err.contains("give at least one --key or --path"), "{err}");
        let (code, out, err) = run_args(
            &["redact", "-k", "PASSWORD"],
            "{\"password\": \"hunter2\", \"a\": {\"Password\": 1}}",
        );
        assert_eq!(code, 0);
        assert_eq!(
            out,
            "{\n  \"password\": \"[REDACTED]\",\n  \"a\": {\n    \"Password\": \"[REDACTED]\"\n  }\n}\n"
        );
        assert_eq!(err, "<stdin>: redacted 2 values\n");
        assert!(!err.contains("hunter2"));
    }

    #[test]
    fn terminal_stdin_without_input_is_a_usage_error() {
        let cli = Cli::try_parse_from(["jsonfmt", "format"]).unwrap();
        let mut input: &[u8] = b"";
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let mut streams = Streams {
            stdin: &mut input,
            stdin_is_terminal: true,
            stdout: &mut out,
            stderr: &mut err,
        };
        assert_eq!(run(cli, &AppContext::new(), &mut streams), 2);
        assert!(String::from_utf8(err).unwrap().contains("no input"));
    }
}
