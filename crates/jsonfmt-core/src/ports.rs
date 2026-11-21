//! Ports: the minimal traits the service layer depends on (Task 1014).
//!
//! They exist for two concrete reasons: handler tests substitute fakes for them
//! (Task 1020), and converters are registered in `AppContext` by target format
//! so that adding a format means adding one adapter. Nothing here mentions a UI.

use crate::domain::{
    ConvertOptions, DomainError, FormatOptions, JsonDocument, JsonValue, Limits, OutputFormat,
};

/// Turns text into a parsed document, enforcing the supplied limits.
pub trait JsonParser: Send + Sync {
    fn parse(&self, input: &str, limits: &Limits) -> Result<JsonDocument, DomainError>;
}

/// Serializes a value back to JSON text.
pub trait JsonSerializer: Send + Sync {
    fn pretty(&self, value: &JsonValue, options: &FormatOptions) -> String;
    fn compact(&self, value: &JsonValue, sort_keys: bool) -> String;
}

/// Converts a value into one target format.
pub trait FormatConverter: Send + Sync {
    fn target(&self) -> OutputFormat;
    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError>;
}
