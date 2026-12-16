//! `AppContext`: the dispatcher shared by the GUI and the CLI (Task 1019).
//! It holds the ports and limits and routes each command to its use case, so
//! both front ends go through one code path. The production wiring
//! (`AppContext::new`) lives in the crate's composition root, `composition.rs`,
//! which keeps this layer free of infrastructure imports.

use std::fmt;
use std::sync::Arc;

use super::commands::{
    Command, CommandOutput, ConvertJson, FormatJson, ImportJson, LinesJson, MinifyJson, QueryJson,
    RedactJson, RepairJson, ValidateJson,
};
use super::ports::{FormatConverter, FormatImporter, JsonParser, JsonSerializer};
use super::use_cases as handlers;
use crate::domain::{
    DiffOptions, DiffReport, DomainError, FormatOptions, InputFormat, JsonDocument, Limits,
    OutputFormat, PatchKind, QueryReport, RedactReport, RepairReport, ValidationReport,
};

struct Inner {
    parser: Box<dyn JsonParser>,
    serializer: Box<dyn JsonSerializer>,
    converters: Vec<Box<dyn FormatConverter>>,
    importers: Vec<Box<dyn FormatImporter>>,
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
        Self::from_ports(parser, serializer, converters, Vec::new(), limits)
    }

    /// Like [`AppContext::from_parts`], with importers for non-JSON input
    /// formats (ADR 0017).
    pub fn from_ports(
        parser: Box<dyn JsonParser>,
        serializer: Box<dyn JsonSerializer>,
        converters: Vec<Box<dyn FormatConverter>>,
        importers: Vec<Box<dyn FormatImporter>>,
        limits: Limits,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                parser,
                serializer,
                converters,
                importers,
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

    /// Input formats this context can read, in a stable order: JSON and JSON
    /// Lines always, plus every format with a registered importer.
    pub fn supported_sources(&self) -> Vec<InputFormat> {
        let mut sources = vec![InputFormat::Json, InputFormat::JsonLines];
        sources.extend(self.inner.importers.iter().map(|i| i.source()));
        sources.sort();
        sources.dedup();
        sources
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
            Command::Lines(c) => self.lines(&c),
            Command::Import(c) => self.import(&c).map(CommandOutput::Text),
            Command::Repair(c) => self.repair(&c).map(CommandOutput::Repair),
            Command::Redact(c) => self.redact(&c).map(CommandOutput::Redact),
        }
    }

    /// Validates or minifies JSON Lines record by record (docs/SPEC.md §4.14).
    ///
    /// # Errors
    ///
    /// Input errors as for [`AppContext::format`], located at the record's
    /// line; a blank line is a [`DomainError::Parse`] error.
    pub fn lines(&self, cmd: &LinesJson) -> Result<CommandOutput, DomainError> {
        let i = &self.inner;
        handlers::handle_lines(cmd, i.parser.as_ref(), i.serializer.as_ref(), &i.limits)
    }

    /// Reads JSON Lines, CSV or YAML (or JSON) and writes pretty JSON
    /// (ADR 0017, docs/SPEC.md §5).
    ///
    /// # Errors
    ///
    /// Size and empty-input errors, JSON errors for JSON and JSON Lines,
    /// [`DomainError::Import`] / [`DomainError::ImportLimit`] /
    /// [`DomainError::NestingTooDeep`] for CSV and YAML, and
    /// [`DomainError::InvalidOption`] for a format without an importer.
    pub fn import(&self, cmd: &ImportJson) -> Result<String, DomainError> {
        let i = &self.inner;
        handlers::handle_import(
            cmd,
            i.parser.as_ref(),
            i.serializer.as_ref(),
            &i.importers,
            &i.limits,
        )
    }

    /// Conservatively repairs almost-JSON (docs/SPEC.md §4.11). Valid input
    /// is returned byte-identical with no repairs.
    ///
    /// # Errors
    ///
    /// Input that the four repairs cannot make valid: the strict parser's
    /// error at its position in the original input. Limits as for
    /// [`AppContext::format`].
    pub fn repair(&self, cmd: &RepairJson) -> Result<RepairReport, DomainError> {
        let i = &self.inner;
        handlers::handle_repair(cmd, i.parser.as_ref(), &i.limits)
    }

    /// Replaces the values selected by keys and JSONPath queries
    /// (docs/SPEC.md §4.13).
    ///
    /// # Errors
    ///
    /// Input errors as for [`AppContext::format`],
    /// [`DomainError::InvalidOption`] without any key or path, and
    /// [`DomainError::QueryLimit`] from a query.
    pub fn redact(&self, cmd: &RedactJson) -> Result<RedactReport, DomainError> {
        let i = &self.inner;
        handlers::handle_redact(cmd, i.parser.as_ref(), i.serializer.as_ref(), &i.limits)
    }

    /// Applies a JSON Patch (RFC 6902) or JSON Merge Patch (RFC 7396) to a
    /// copy of `doc` and writes the result as pretty JSON (docs/SPEC.md
    /// §4.12). Parse both documents with [`AppContext::parse`] first, so input
    /// errors name the document they belong to.
    ///
    /// # Errors
    ///
    /// [`DomainError::Patch`] naming the failing operation; nothing is changed.
    pub fn patch(
        &self,
        doc: &JsonDocument,
        patch: &JsonDocument,
        kind: PatchKind,
        format: &FormatOptions,
    ) -> Result<String, DomainError> {
        let i = &self.inner;
        handlers::handle_patch(doc, patch, kind, format, i.serializer.as_ref(), &i.limits)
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
