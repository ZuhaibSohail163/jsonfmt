//! `AppContext`: the dispatcher shared by the GUI and the CLI (Task 1019).
//! It holds the ports and limits and routes each command to its use case, so
//! both front ends go through one code path. The production wiring
//! (`AppContext::new`) lives in the crate's composition root, `composition.rs`,
//! which keeps this layer free of infrastructure imports.

use std::fmt;
use std::sync::Arc;

use super::commands::{
    Command, CommandOutput, ConvertJson, FormatJson, MinifyJson, QueryJson, ValidateJson,
};
use super::ports::{FormatConverter, JsonParser, JsonSerializer};
use super::use_cases as handlers;
use crate::domain::{
    DiffOptions, DiffReport, DomainError, JsonDocument, Limits, OutputFormat, QueryReport,
    ValidationReport,
};

struct Inner {
    parser: Box<dyn JsonParser>,
    serializer: Box<dyn JsonSerializer>,
    converters: Vec<Box<dyn FormatConverter>>,
    limits: Limits,
}

/// Cheap to clone (`Arc`), `Send + Sync`: the GUI hands clones to worker
/// threads, the CLI uses one instance.
#[derive(Clone)]
pub struct AppContext {
    inner: Arc<Inner>,
}

impl fmt::Debug for AppContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppContext")
            .field("limits", &self.inner.limits)
            .field("targets", &self.supported_targets())
            .finish()
    }
}

impl AppContext {
    /// Custom wiring from explicit ports, for tests with fakes or for
    /// alternative adapters. Production code uses `AppContext::new()`.
    pub fn from_parts(
        parser: Box<dyn JsonParser>,
        serializer: Box<dyn JsonSerializer>,
        converters: Vec<Box<dyn FormatConverter>>,
        limits: Limits,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                parser,
                serializer,
                converters,
                limits,
            }),
        }
    }

    /// The resource limits every command is checked against.
    pub fn limits(&self) -> &Limits {
        &self.inner.limits
    }

    /// Conversion targets with a registered adapter, in a stable order. The
    /// GUI format picker and the CLI `--to` values both come from here.
    pub fn supported_targets(&self) -> Vec<OutputFormat> {
        let mut targets: Vec<OutputFormat> =
            self.inner.converters.iter().map(|c| c.target()).collect();
        targets.sort();
        targets.dedup();
        targets
    }

    /// Runs any command. This is the single entry point both front ends use.
    ///
    /// # Errors
    ///
    /// Every failure is a [`DomainError`]; nothing panics on user input.
    pub fn dispatch(&self, command: Command) -> Result<CommandOutput, DomainError> {
        match command {
            Command::Format(c) => self.format(&c).map(CommandOutput::Text),
            Command::Minify(c) => self.minify(&c).map(CommandOutput::Text),
            Command::Validate(c) => self.validate(&c).map(CommandOutput::Valid),
            Command::Convert(c) => self.convert(&c).map(CommandOutput::Text),
            Command::Query(c) => self.query(&c).map(CommandOutput::Query),
        }
    }

    /// Runs a JSONPath query (docs/SPEC.md §4.7).
    ///
    /// # Errors
    ///
    /// Input errors as for [`AppContext::format`], plus
    /// [`DomainError::QueryLimit`] when evaluation or output exceeds its bounds.
    pub fn query(&self, cmd: &QueryJson) -> Result<QueryReport, DomainError> {
        let i = &self.inner;
        handlers::handle_query_json(cmd, i.parser.as_ref(), &i.limits)
    }

    /// Compares two parsed documents structurally (docs/SPEC.md §4.8,
    /// Task 1060). Parse each side with [`AppContext::parse`] first, so input
    /// errors name the document they belong to. Never fails.
    pub fn compare(
        &self,
        left: &JsonDocument,
        right: &JsonDocument,
        options: &DiffOptions,
    ) -> DiffReport {
        handlers::handle_compare(left, right, options)
    }

    /// Parses `input` within the limits, for read-only views of the document
    /// (the GUI tree view, Task 1061) and for comparisons.
    ///
    /// # Errors
    ///
    /// Same input errors as [`AppContext::validate`].
    pub fn parse(&self, input: &str) -> Result<JsonDocument, DomainError> {
        let i = &self.inner;
        handlers::parse_checked(input, i.parser.as_ref(), &i.limits)
    }

    /// Pretty-prints `cmd.input`.
    ///
    /// # Errors
    ///
    /// Empty, oversized, too deeply nested or invalid input (including duplicate keys).
    pub fn format(&self, cmd: &FormatJson) -> Result<String, DomainError> {
        let i = &self.inner;
        handlers::handle_format_json(cmd, i.parser.as_ref(), i.serializer.as_ref(), &i.limits)
    }

    /// Removes all insignificant whitespace from `cmd.input`.
    ///
    /// # Errors
    ///
    /// Same as [`AppContext::format`].
    pub fn minify(&self, cmd: &MinifyJson) -> Result<String, DomainError> {
        let i = &self.inner;
        handlers::handle_minify_json(cmd, i.parser.as_ref(), i.serializer.as_ref(), &i.limits)
    }

    /// Checks that `cmd.input` is exactly one valid JSON value.
    ///
    /// # Errors
    ///
    /// The first problem found, with line and column where available.
    pub fn validate(&self, cmd: &ValidateJson) -> Result<ValidationReport, DomainError> {
        let i = &self.inner;
        handlers::handle_validate_json(cmd, i.parser.as_ref(), &i.limits)
    }

    /// Converts `cmd.input` to `cmd.target` (docs/SPEC.md §4).
    ///
    /// # Errors
    ///
    /// Input errors as for [`AppContext::format`], plus
    /// [`DomainError::UnsupportedConversion`] for values the target cannot hold and
    /// [`DomainError::UnsupportedFormat`] for targets without a registered converter.
    pub fn convert(&self, cmd: &ConvertJson) -> Result<String, DomainError> {
        let i = &self.inner;
        handlers::handle_convert_json(cmd, i.parser.as_ref(), &i.converters, &i.limits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ConvertOptions, FormatOptions};

    #[test]
    fn context_is_send_sync_clone() {
        fn assert_traits<T: Send + Sync + Clone + 'static>() {}
        assert_traits::<AppContext>();
    }

    #[test]
    fn advertises_all_formats_in_stable_order() {
        assert_eq!(
            AppContext::new().supported_targets(),
            OutputFormat::ALL.to_vec()
        );
    }

    #[test]
    fn dispatch_routes_every_command() {
        let ctx = AppContext::new();
        let fmt = ctx.dispatch(
            FormatJson {
                input: "[1]".into(),
                options: FormatOptions::default(),
            }
            .into(),
        );
        assert_eq!(fmt.unwrap().text(), Some("[\n  1\n]"));
        let min = ctx.dispatch(
            MinifyJson {
                input: "[ 1 ]".into(),
                sort_keys: false,
            }
            .into(),
        );
        assert_eq!(min.unwrap().text(), Some("[1]"));
        let val = ctx
            .dispatch(
                ValidateJson {
                    input: "[1]".into(),
                }
                .into(),
            )
            .unwrap();
        assert!(matches!(val, CommandOutput::Valid(_)));
        let conv = ctx.dispatch(
            ConvertJson {
                input: "[{\"a\":1}]".into(),
                target: OutputFormat::Csv,
                options: ConvertOptions::default(),
            }
            .into(),
        );
        assert_eq!(conv.unwrap().text(), Some("a\r\n1\r\n"));
    }
}
