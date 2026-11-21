//! Commands: one struct per user intent (Task 1010). Each command carries all
//! the data its handler needs; policy (limits, adapters) lives in `AppContext`.

use super::entities::{ConvertOptions, FormatOptions, OutputFormat, ValidationReport};

/// Pretty-print JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatJson {
    pub input: String,
    pub options: FormatOptions,
}

/// Remove all insignificant whitespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinifyJson {
    pub input: String,
    pub sort_keys: bool,
}

/// Check that input is a single valid JSON value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidateJson {
    pub input: String,
}

/// Convert JSON into another format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertJson {
    pub input: String,
    pub target: OutputFormat,
    pub options: ConvertOptions,
}

/// Any command, for dispatch through `AppContext::dispatch`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Format(FormatJson),
    Minify(MinifyJson),
    Validate(ValidateJson),
    Convert(ConvertJson),
}

impl Command {
    pub fn input(&self) -> &str {
        match self {
            Self::Format(c) => &c.input,
            Self::Minify(c) => &c.input,
            Self::Validate(c) => &c.input,
            Self::Convert(c) => &c.input,
        }
    }

    /// Short verb for status messages ("format", "minify", ...).
    pub fn name(&self) -> &'static str {
        match self {
            Self::Format(_) => "format",
            Self::Minify(_) => "minify",
            Self::Validate(_) => "validate",
            Self::Convert(_) => "convert",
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

/// Successful result of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandOutput {
    /// Transformed text (format, minify, convert). Never has a trailing newline
    /// added by the engine; see `with_trailing_newline`.
    Text(String),
    /// Validation succeeded.
    Valid(ValidationReport),
}

impl CommandOutput {
    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(t) => Some(t),
            Self::Valid(_) => None,
        }
    }

    pub fn into_text(self) -> Option<String> {
        match self {
            Self::Text(t) => Some(t),
            Self::Valid(_) => None,
        }
    }
}
