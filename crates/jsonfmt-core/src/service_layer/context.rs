//! `AppContext`: the composition root and dispatcher shared by the GUI and
//! the CLI (Task 1019). It builds the real adapters once and routes each
//! command to its handler, so both front ends go through one code path.

use std::fmt;
use std::sync::Arc;

use super::handlers;
use crate::adapters::{CsvConverter, JsonWriter, SerdeJsonParser, XmlConverter, YamlConverter};
use crate::domain::{
    Command, CommandOutput, ConvertJson, DomainError, FormatJson, Limits, MinifyJson, OutputFormat,
    ValidateJson, ValidationReport,
};
use crate::ports::{FormatConverter, JsonParser, JsonSerializer};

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

impl Default for AppContext {
    fn default() -> Self {
        Self::new()
    }
}

impl AppContext {
    /// Real adapters and default limits. Both front ends use exactly this.
    pub fn new() -> Self {
        Self::with_limits(Limits::default())
    }

    pub fn with_limits(limits: Limits) -> Self {
        Self::from_parts(
            Box::new(SerdeJsonParser),
            Box::new(JsonWriter),
            vec![
                Box::new(XmlConverter),
                Box::new(CsvConverter),
                Box::new(YamlConverter),
            ],
            limits,
        )
    }

    /// Custom wiring, mainly for tests with fake ports.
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

    pub fn dispatch(&self, command: Command) -> Result<CommandOutput, DomainError> {
        match command {
            Command::Format(c) => self.format(&c).map(CommandOutput::Text),
            Command::Minify(c) => self.minify(&c).map(CommandOutput::Text),
            Command::Validate(c) => self.validate(&c).map(CommandOutput::Valid),
            Command::Convert(c) => self.convert(&c).map(CommandOutput::Text),
        }
    }

    pub fn format(&self, cmd: &FormatJson) -> Result<String, DomainError> {
        let i = &self.inner;
        handlers::handle_format_json(cmd, i.parser.as_ref(), i.serializer.as_ref(), &i.limits)
    }

    pub fn minify(&self, cmd: &MinifyJson) -> Result<String, DomainError> {
        let i = &self.inner;
        handlers::handle_minify_json(cmd, i.parser.as_ref(), i.serializer.as_ref(), &i.limits)
    }

    pub fn validate(&self, cmd: &ValidateJson) -> Result<ValidationReport, DomainError> {
        let i = &self.inner;
        handlers::handle_validate_json(cmd, i.parser.as_ref(), &i.limits)
    }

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
