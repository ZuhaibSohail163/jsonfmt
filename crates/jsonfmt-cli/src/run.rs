//! Subcommand workflows (Tasks 1064, 1081, 1092; 1059 query, 1060 diff): build a core command from
//! the parsed arguments, run it through the shared `AppContext`, and route the
//! result. Input/output lives in `io`, error reporting in `failure`.

use std::path::{Path, PathBuf};

use jsonfmt_core::infrastructure::fs::write_output_file;
use jsonfmt_core::{
    AppContext, Command, ConvertJson, ConvertOptions, DiffFormat, DiffOptions, FormatJson,
    FormatOptions, JsonPathQuery, MinifyJson, OutputFormat, QueryJson, QueryOptions, ValidateJson,
    with_trailing_newline,
};

use crate::args::{Cli, CommandArgs, DiffArgs, InputArg, OutputArgs};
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
            transform(ctx, streams, &a.input, &a.output, |input| {
                Command::Minify(MinifyJson { input, sort_keys })
            })
        }
        CommandArgs::Convert(a) => {
            if let Err(f) = check_convert_options(a.to, a.indent.is_some(), a.csv_formula.is_some())
            {
                f.report(streams.stderr);
                return f.exit_code();
            }
            let options = ConvertOptions {
                indent: a.indent.unwrap_or_default(),
                sort_keys: a.sort_keys,
                csv_formula_policy: a.csv_formula.unwrap_or_default(),
            };
            let target = a.to;
            transform(ctx, streams, &a.input, &a.output, |input| {
                Command::Convert(ConvertJson {
                    input,
                    target,
                    options,
                })
            })
        }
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
        CommandArgs::Validate(a) => return validate(ctx, streams, &a.inputs, a.quiet),
        CommandArgs::Update(a) => return crate::update::run(&a, streams),
        CommandArgs::Diff(a) => {
            return match diff(ctx, streams, &a) {
                Ok(code) => code,
                Err(f) => {
                    f.report(streams.stderr);
                    f.exit_code()
                }
            };
        }
    };
    match result {
        Ok(()) => 0,
        Err(f) => {
            f.report(streams.stderr);
            f.exit_code()
        }
    }
}

/// Rejects option combinations that would silently do nothing (Task 1082).
fn check_convert_options(
    to: OutputFormat,
    has_indent: bool,
    has_csv_formula: bool,
) -> Result<(), Failure> {
    if to == OutputFormat::Csv && has_indent {
        return Err(Failure::Usage(
            "--indent cannot be used with --to csv (CSV has no indentation)".into(),
        ));
    }
    if to != OutputFormat::Csv && has_csv_formula {
        return Err(Failure::Usage(format!(
            "--csv-formula only applies to --to csv, not --to {}",
            to.as_str()
        )));
    }
    Ok(())
}

/// format / minify / convert: one input, one output.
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

/// Exit status of `diff` when the documents differ (not an error; docs/CLI.md §3).
pub const DIFFERENCES_FOUND: u8 = 6;

/// diff (Task 1060): read and parse both documents (errors name the file),
/// compare, write the report. Exit 0 when equal, [`DIFFERENCES_FOUND`] otherwise.
fn diff(ctx: &AppContext, streams: &mut Streams<'_>, a: &DiffArgs) -> Result<u8, Failure> {
    let left = Source::from_arg(Some(&a.left));
    let right = Source::from_arg(Some(&a.right));
    if matches!(left, Source::Stdin { .. }) && matches!(right, Source::Stdin { .. }) {
        return Err(Failure::Usage(
            "standard input (\"-\") can only be given once".into(),
        ));
    }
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
    let mut parse = |source: &Source| {
        let text = read_source(source, streams, ctx.limits())?;
        ctx.parse(&text)
            .map_err(|error| Failure::domain(Some(source.name()), error))
    };
    let left_doc = parse(&left)?;
    let right_doc = parse(&right)?;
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

/// Validates every input (batch, read-only). Exit status is that of the
/// first failing input, or 0 when all are valid.
fn validate(ctx: &AppContext, streams: &mut Streams<'_>, inputs: &[PathBuf], quiet: bool) -> u8 {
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
        let outcome = read_source(source, streams, ctx.limits()).and_then(|text| {
            ctx.validate(&ValidateJson { input: text })
                .map_err(|error| Failure::domain(Some(source.name()), error))
        });
        match outcome {
            Ok(report) => {
                if !quiet {
                    let _ = writeln!(
                        streams.stderr,
                        "{}: valid JSON ({})",
                        source.name(),
                        report.kind
                    );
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
