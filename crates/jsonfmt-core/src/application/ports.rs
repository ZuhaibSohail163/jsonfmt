//! Ports: the minimal traits the use cases depend on (Task 1014).
//!
//! They exist for two concrete reasons: handler tests substitute fakes for them
//! (Task 1020), and converters are registered in `AppContext` by target format
//! so that adding a format means adding one adapter. Importers (ADR 0017) are
//! registered the same way by input format. Nothing here mentions a UI.

use crate::domain::{
    ConvertOptions, DomainError, FormatOptions, ImportOptions, InputFormat, JsonDocument,
    JsonValue, Limits, OutputFormat,
};

/// Turns text into a parsed document, enforcing the supplied limits.
pub trait JsonParser: Send + Sync {
    /// Parses exactly one JSON value, enforcing `limits`.
    ///
    /// # Errors
    ///
    /// [`DomainError::EmptyInput`], [`DomainError::Parse`], [`DomainError::DuplicateKey`],
    /// [`DomainError::InputTooLarge`] or [`DomainError::NestingTooDeep`].
    fn parse(&self, input: &str, limits: &Limits) -> Result<JsonDocument, DomainError>;
}

/// Serializes a value back to JSON text.
pub trait JsonSerializer: Send + Sync {
    /// Pretty-printed JSON without a trailing newline.
    fn pretty(&self, value: &JsonValue, options: &FormatOptions) -> String;
    /// JSON without insignificant whitespace.
    fn compact(&self, value: &JsonValue, sort_keys: bool) -> String;
}

/// Converts a value into one target format.
pub trait FormatConverter: Send + Sync {
    /// The format this converter produces (used for registration).
    fn target(&self) -> OutputFormat;
    /// Converts `value`.
    ///
    /// # Errors
    ///
    /// [`DomainError::UnsupportedConversion`] with a JSON path when a value cannot be represented.
    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError>;
}

/// Reads one non-JSON input format into the JSON value model (ADR 0017).
pub trait FormatImporter: Send + Sync {
    /// The format this importer reads (used for registration).
    fn source(&self) -> InputFormat;
    /// Reads `input` (BOM removed, not blank, within the size limit),
    /// enforcing `limits.max_depth` on the result.
    ///
    /// # Errors
    ///
    /// [`DomainError::Import`] with a line and column for input that is not
    /// valid in this format or has no JSON representation,
    /// [`DomainError::NestingTooDeep`] and [`DomainError::ImportLimit`].
    fn import(
        &self,
        input: &str,
        options: &ImportOptions,
        limits: &Limits,
    ) -> Result<JsonValue, DomainError>;
}
