//! The GUI's only path into the shared engine (Task 1031). It contains no
//! JSON logic of its own: it builds a core `Command` and dispatches it through
//! `AppContext`, exactly as the CLI does.

use jsonfmt_core::{
    AppContext, Command, CommandOutput, ConvertJson, ConvertOptions, CsvFormulaPolicy, DiffFormat,
    DiffOptions, DiffReport, DomainError, FormatJson, FormatOptions, IndentStyle, JsonDocument,
    JsonPathQuery, MinifyJson, OutputFormat, QueryJson, QueryOptions, ValidateJson,
};

use crate::app::TaskError;

/// A user-triggered operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Operation {
    Format,
    Minify,
    Validate,
    Convert,
}

impl Operation {
    pub fn label(self) -> &'static str {
        match self {
            Self::Format => "Format",
            Self::Minify => "Minify",
            Self::Validate => "Validate",
            Self::Convert => "Convert",
        }
    }
}

/// Toolbar settings that shape a command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub indent: IndentStyle,
    pub sort_keys: bool,
    pub target: OutputFormat,
    pub csv_formula: CsvFormulaPolicy,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            indent: IndentStyle::default(),
            sort_keys: false,
            target: OutputFormat::Xml,
            csv_formula: CsvFormulaPolicy::default(),
        }
    }
}

pub fn build_command(op: Operation, settings: Settings, input: String) -> Command {
    match op {
        Operation::Format => Command::Format(FormatJson {
            input,
            options: FormatOptions {
                indent: settings.indent,
                sort_keys: settings.sort_keys,
            },
        }),
        Operation::Minify => Command::Minify(MinifyJson {
            input,
            sort_keys: settings.sort_keys,
        }),
        Operation::Validate => Command::Validate(ValidateJson { input }),
        Operation::Convert => Command::Convert(ConvertJson {
            input,
            target: settings.target,
            options: ConvertOptions {
                indent: settings.indent,
                sort_keys: settings.sort_keys,
                csv_formula_policy: settings.csv_formula,
            },
        }),
    }
}

/// Runs one operation synchronously. Called on a worker thread.
pub fn run(
    ctx: &AppContext,
    op: Operation,
    settings: Settings,
    input: String,
) -> Result<CommandOutput, DomainError> {
    ctx.dispatch(build_command(op, settings, input))
}

/// Evaluates a JSONPath query through the shared core (Task 1059), exactly as
/// `jsonfmt query` does. Called on a worker thread.
pub fn run_query(
    ctx: &AppContext,
    query: JsonPathQuery,
    options: QueryOptions,
    input: String,
) -> Result<CommandOutput, DomainError> {
    ctx.dispatch(Command::Query(QueryJson {
        input,
        query,
        options,
    }))
}

/// Parses the input for the tree view (Task 1061), within the core's limits.
pub fn parse(ctx: &AppContext, input: &str) -> Result<JsonDocument, DomainError> {
    ctx.parse(input)
}

/// Both renderings of one comparison: the readable difference list and the RFC 6902 JSON
/// Patch. Both come from the shared core (`AppContext::compare`), exactly as `jsonfmt diff`
/// with `--format text` and `--format json-patch`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub diff: DiffReport,
    pub patch: DiffReport,
}

/// Parses both documents once and compares them through the shared core (Task 1060). A
/// failure names the document it belongs to. `indent` shapes the JSON Patch.
pub fn compare(
    ctx: &AppContext,
    left: &str,
    right: &str,
    right_name: &str,
    indent: IndentStyle,
) -> Result<Comparison, TaskError> {
    let fail = |document: &str| {
        let name = document.to_string();
        move |error| TaskError::Document { name, error }
    };
    let l = ctx.parse(left).map_err(fail("input"))?;
    let r = ctx.parse(right).map_err(fail(right_name))?;
    Ok(Comparison {
        diff: ctx.compare(
            &l,
            &r,
            &DiffOptions {
                format: DiffFormat::Text,
                indent,
            },
        ),
        patch: ctx.compare(
            &l,
            &r,
            &DiffOptions {
                format: DiffFormat::JsonPatch,
                indent,
            },
        ),
    })
}

/// Runs blocking work on a dedicated OS thread so the UI thread never stalls
/// on parsing or file I/O. Resolves to `None` only if the work panicked.
pub async fn off_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    rx.await.ok()
}

#[cfg(test)]
mod tests {
    //! GUI side of the cross-interface parity suite (Task 1089): the GUI
    //! worker must produce exactly the golden outputs the CLI is tested
    //! against, so equivalent GUI and CLI actions give identical results.
    use super::*;
    use std::path::PathBuf;

    fn fixtures() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
    }

    fn input(name: &str) -> String {
        jsonfmt_core::infrastructure::fs::decode_input(
            std::fs::read(fixtures().join("valid").join(name)).unwrap(),
        )
        .unwrap()
    }

    fn golden(name: &str) -> Option<String> {
        std::fs::read_to_string(fixtures().join("expected").join(name)).ok()
    }

    #[test]
    fn gui_worker_matches_golden_outputs() {
        let ctx = AppContext::new();
        // Every valid fixture, so new fixtures are covered automatically.
        let mut names: Vec<String> = std::fs::read_dir(fixtures().join("valid"))
            .unwrap()
            .filter_map(|e| {
                let name = e.unwrap().file_name().to_string_lossy().into_owned();
                name.strip_suffix(".json").map(str::to_string)
            })
            .collect();
        names.sort();
        assert!(names.len() >= 7, "{names:?}");
        for stem in &names {
            let text = input(&format!("{stem}.json"));
            let pretty = Settings::default();
            let sorted4 = Settings {
                indent: IndentStyle::Spaces(4),
                sort_keys: true,
                ..Settings::default()
            };
            let cases: Vec<(Operation, Settings, String)> = vec![
                (Operation::Format, pretty, format!("{stem}.pretty.json")),
                (Operation::Format, sorted4, format!("{stem}.sorted4.json")),
                (Operation::Minify, pretty, format!("{stem}.min.json")),
                (
                    Operation::Convert,
                    Settings {
                        target: OutputFormat::Xml,
                        ..pretty
                    },
                    format!("{stem}.xml"),
                ),
                (
                    Operation::Convert,
                    Settings {
                        target: OutputFormat::Yaml,
                        ..pretty
                    },
                    format!("{stem}.yaml"),
                ),
                (
                    Operation::Convert,
                    Settings {
                        target: OutputFormat::Csv,
                        ..pretty
                    },
                    format!("{stem}.csv"),
                ),
                (
                    Operation::Convert,
                    Settings {
                        target: OutputFormat::TypeScript,
                        ..pretty
                    },
                    format!("{stem}.ts"),
                ),
                (
                    Operation::Convert,
                    Settings {
                        target: OutputFormat::JsonSchema,
                        ..pretty
                    },
                    format!("{stem}.schema.json"),
                ),
            ];
            for (op, settings, golden_name) in cases {
                let result = run(&ctx, op, settings, text.clone());
                match golden(&golden_name) {
                    Some(expected) => {
                        assert_eq!(
                            result.unwrap().text(),
                            Some(expected.as_str()),
                            "{golden_name}"
                        );
                    }
                    // No golden means the core rejects this conversion; the GUI must too.
                    None => assert!(result.is_err(), "{golden_name} should fail"),
                }
            }
        }
    }

    #[test]
    fn gui_errors_have_the_same_categories_as_the_cli() {
        let ctx = AppContext::new();
        let cases = [
            ("{", jsonfmt_core::ErrorCategory::InvalidInput),
            ("   ", jsonfmt_core::ErrorCategory::InvalidInput),
            ("42", jsonfmt_core::ErrorCategory::Conversion),
        ];
        for (text, category) in cases {
            let settings = Settings {
                target: OutputFormat::Csv,
                ..Settings::default()
            };
            let err = run(&ctx, Operation::Convert, settings, text.into()).unwrap_err();
            assert_eq!(err.category(), category, "{text}");
        }
    }

    #[test]
    fn off_thread_runs_work_and_returns_result() {
        let v = iced::futures::executor::block_on(off_thread(|| 21 * 2));
        assert_eq!(v, Some(42));
    }
}
