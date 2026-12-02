//! Commands: one struct per user intent (Task 1010). Each command carries all
//! the data its use case needs; policy (limits, adapters) lives in `AppContext`.

use crate::domain::{
    ConvertOptions, FormatOptions, JsonPathQuery, OutputFormat, QueryOptions, QueryReport,
    ValidationReport,
};

/// Pretty-print JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatJson {
    /// JSON text to format (a leading UTF-8 BOM is ignored).
    pub input: String,
    /// Indentation and key order.
    pub options: FormatOptions,
}

/// Remove all insignificant whitespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinifyJson {
    /// JSON text to minify.
    pub input: String,
    /// Sort object keys recursively instead of keeping input order.
    pub sort_keys: bool,
}

/// Check that input is a single valid JSON value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidateJson {
    /// JSON text to validate.
    pub input: String,
}

/// Convert JSON into another format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertJson {
    /// JSON text to convert.
    pub input: String,
    /// Output format.
    pub target: OutputFormat,
    /// Indentation, key order and CSV formula policy.
    pub options: ConvertOptions,
}

/// Select parts of a document with an RFC 9535 JSONPath query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryJson {
    /// JSON text to query.
    pub input: String,
    /// The parsed query (parse it with [`JsonPathQuery::parse`] before reading
    /// input, so a bad query fails fast).
    pub query: JsonPathQuery,
    /// Result rendering.
    pub options: QueryOptions,
}

/// Any command, for dispatch through `AppContext::dispatch`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// Pretty-print; output is [`CommandOutput::Text`].
    Format(FormatJson),
    /// Minify; output is [`CommandOutput::Text`].
    Minify(MinifyJson),
    /// Validate; output is [`CommandOutput::Valid`].
    Validate(ValidateJson),
    /// Convert; output is [`CommandOutput::Text`].
    Convert(ConvertJson),
    /// Query; output is [`CommandOutput::Query`].
    Query(QueryJson),
}

impl Command {
    /// The JSON text this command operates on.
    pub fn input(&self) -> &str {
        match self {
            Self::Format(c) => &c.input,
            Self::Minify(c) => &c.input,
            Self::Validate(c) => &c.input,
            Self::Convert(c) => &c.input,
            Self::Query(c) => &c.input,
        }
    }

    /// Short verb for status messages ("format", "minify", ...).
    pub fn name(&self) -> &'static str {
        match self {
            Self::Format(_) => "format",
            Self::Minify(_) => "minify",
            Self::Validate(_) => "validate",
            Self::Convert(_) => "convert",
            Self::Query(_) => "query",
        }
    }
}

impl From<FormatJson> for Command {
    fn from(c: FormatJson) -> Self {
        Self::Format(c)
    }
}
impl From<MinifyJson> for Command {
    fn from(c: MinifyJson) -> Self {
        Self::Minify(c)
    }
}
impl From<ValidateJson> for Command {
    fn from(c: ValidateJson) -> Self {
        Self::Validate(c)
    }
}
impl From<ConvertJson> for Command {
    fn from(c: ConvertJson) -> Self {
        Self::Convert(c)
    }
}
impl From<QueryJson> for Command {
    fn from(c: QueryJson) -> Self {
        Self::Query(c)
    }
}

/// Successful result of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandOutput {
    /// Transformed text (format, minify, convert). Never has a trailing newline
    /// added by the engine; see `with_trailing_newline`.
    Text(String),
    /// Validation succeeded.
    Valid(ValidationReport),
    /// Query result: rendered matches and their count.
    Query(QueryReport),
}

impl CommandOutput {
    /// The produced text, or `None` for a validation result.
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(t) => Some(t),
            Self::Query(r) => Some(&r.text),
            Self::Valid(_) => None,
        }
    }

    /// Like [`CommandOutput::text`], taking ownership.
    pub fn into_text(self) -> Option<String> {
        match self {
            Self::Text(t) => Some(t),
            Self::Query(r) => Some(r.text),
            Self::Valid(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::ValueKind;

    #[test]
    fn command_contracts() {
        let c: Command = FormatJson {
            input: "{}".into(),
            options: FormatOptions::default(),
        }
        .into();
        assert_eq!(c.input(), "{}");
        assert_eq!(c.name(), "format");
        let c: Command = MinifyJson {
            input: "[]".into(),
            sort_keys: true,
        }
        .into();
        assert_eq!(c.name(), "minify");
        let c: Command = ValidateJson { input: "1".into() }.into();
        assert_eq!(c.name(), "validate");
        let c: Command = ConvertJson {
            input: "[]".into(),
            target: OutputFormat::Csv,
            options: ConvertOptions::default(),
        }
        .into();
        assert_eq!(c.name(), "convert");
        assert_eq!(CommandOutput::Text("x".into()).text(), Some("x"));
        assert_eq!(
            CommandOutput::Valid(ValidationReport {
                kind: ValueKind::Null
            })
            .text(),
            None
        );
    }
}
