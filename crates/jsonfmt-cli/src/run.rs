//! Executes a parsed command line against the shared core (Tasks 1064,
//! 1080, 1081, 1092). All streams are injected, so the logic is testable and
//! there is exactly one place that decides what goes to stdout vs stderr.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use jsonfmt_core::adapters::fs::{read_input_file, read_input_stream, write_output_file};
use jsonfmt_core::{
    AppContext, Command, CommandOutput, ConvertJson, ConvertOptions, DomainError, ErrorCategory,
    FormatJson, FormatOptions, MinifyJson, OutputFormat, ValidateJson, with_trailing_newline,
};

use crate::args::{Cli, CommandArgs, InputArg, OutputArgs};

/// Process standard streams, injected for testability.
pub struct Streams<'a> {
    pub stdin: &'a mut dyn Read,
    pub stdin_is_terminal: bool,
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
}

/// Where a document comes from; also its name in diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    Stdin { explicit: bool },
    File(PathBuf),
}

impl Source {
    fn from_arg(arg: Option<&Path>) -> Self {
        match arg {
            None => Source::Stdin { explicit: false },
            Some(p) if p.as_os_str() == "-" => Source::Stdin { explicit: true },
            Some(p) => Source::File(p.to_path_buf()),
        }
    }

    fn name(&self) -> String {
        match self {
            Source::Stdin { .. } => "<stdin>".into(),
            Source::File(p) => p.display().to_string(),
        }
    }
}

/// A failure, with enough context for a one-line diagnostic.
#[derive(Debug)]
enum Failure {
    Domain {
        source: Option<String>,
        error: DomainError,
    },
    Usage(String),
}

impl Failure {
    fn exit_code(&self) -> u8 {
        match self {
            Failure::Domain { error, .. } => error.category().exit_code(),
            Failure::Usage(_) => ErrorCategory::Usage.exit_code(),
        }
    }

    fn report(&self, stderr: &mut dyn Write) {
        let line = match self {
            Failure::Domain {
                source: Some(s),
                error,
            } => format!("jsonfmt: error: {s}: {error}"),
            Failure::Domain {
                source: None,
                error,
            } => format!("jsonfmt: error: {error}"),
            Failure::Usage(msg) => format!("jsonfmt: error: {msg}"),
        };
        // If stderr itself is gone there is nowhere left to report to.
        let _ = writeln!(stderr, "{line}");
        if let Failure::Domain {
            error: DomainError::OutputExists { .. },
            ..
        } = self
        {
            let _ = writeln!(stderr, "hint: pass --force to replace it");
        }
    }
}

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
        CommandArgs::Validate(a) => return validate(ctx, streams, &a.inputs, a.quiet),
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

fn read_source(
    ctx: &AppContext,
    source: &Source,
    streams: &mut Streams<'_>,
) -> Result<String, Failure> {
    let result = match source {
        Source::Stdin { explicit: false } if streams.stdin_is_terminal => {
            return Err(Failure::Usage(
                "no input: give a FILE argument or pipe JSON to standard input \
                 (use \"-\" to type JSON into the terminal)"
                    .into(),
            ));
        }
        Source::Stdin { .. } => read_input_stream(&mut *streams.stdin, ctx.limits()),
        Source::File(p) => read_input_file(p, ctx.limits()),
    };
    result.map_err(|error| Failure::Domain {
        source: Some(source.name()),
        error,
    })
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

    // Check the destination before doing any work, so a refused overwrite
    // costs nothing and never leaves partial state.
    if let Some(dest) = destination {
        if let Source::File(src) = &source
            && same_file(src, dest)
            && !output.force
        {
            return Err(Failure::Usage(format!(
                "output file '{}' is the input file; pass --force to replace it in place",
                dest.display()
            )));
        }
        if !output.force && dest.exists() {
            return Err(Failure::Domain {
                source: None,
                error: DomainError::OutputExists {
                    path: dest.to_path_buf(),
                },
            });
        }
    }

    let text = read_source(ctx, &source, streams)?;
    let output_text = match ctx.dispatch(build(text)) {
        Ok(CommandOutput::Text(t)) => t,
        Ok(CommandOutput::Valid(_)) => String::new(),
        Err(error) => {
            return Err(Failure::Domain {
                source: Some(source.name()),
                error,
            });
        }
    };
    let bytes = with_trailing_newline(&output_text);

    match destination {
        Some(dest) => write_output_file(dest, bytes.as_bytes(), output.force).map_err(|error| {
            Failure::Domain {
                source: None,
                error,
            }
        }),
        None => write_stdout(streams.stdout, bytes.as_bytes()),
    }
}

fn write_stdout(stdout: &mut dyn Write, bytes: &[u8]) -> Result<(), Failure> {
    match stdout.write_all(bytes).and_then(|()| stdout.flush()) {
        Ok(()) => Ok(()),
        // The reader went away (`jsonfmt format big.json | head`): not an error.
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(Failure::Domain {
            source: None,
            error: DomainError::Io {
                operation: jsonfmt_core::IoOperation::Write,
                path: Some(PathBuf::from("<stdout>")),
                kind: e.kind(),
                message: e.to_string(),
            },
        }),
    }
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
        let outcome = read_source(ctx, source, streams).and_then(|text| {
            ctx.validate(&ValidateJson { input: text })
                .map_err(|error| Failure::Domain {
                    source: Some(source.name()),
                    error,
                })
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

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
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

    #[test]
    fn broken_pipe_is_not_an_error() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::from(io::ErrorKind::BrokenPipe))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert!(write_stdout(&mut Closed, b"x").is_ok());
    }
}
