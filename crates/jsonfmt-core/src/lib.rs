//! # jsonfmt-core
//!
//! The shared engine behind both jsonfmt front ends: the `jsonfmt` headless CLI
//! and the `jsonfmt-gui` desktop application. Every parse, format, minify,
//! validate and convert operation goes through [`AppContext::dispatch`], so both
//! interfaces produce identical results and identical error categories.
//!
//! Layering (dependencies point inward only, see `docs/ARCHITECTURE.md`):
//!
//! * [`domain`]: entities, commands, errors and limits. Pure data, no I/O.
//! * [`ports`]: the traits the service layer needs (parser, serializer, converter).
//! * [`adapters`]: real implementations of the ports plus safe file I/O.
//! * [`service_layer`]: handlers and the [`AppContext`] dispatcher.
//!
//! This crate has no dependency on iced, clap, or any other UI or argument-parsing crate.

pub mod adapters;
pub mod domain;
pub mod ports;
pub mod service_layer;

pub use domain::{
    Command, CommandOutput, ConvertJson, ConvertOptions, CsvFormulaPolicy, DomainError,
    ErrorCategory, FormatJson, FormatOptions, IndentStyle, IoOperation, JsonDocument, JsonValue,
    Limits, MinifyJson, OutputFormat, ValidateJson, ValidationReport, ValueKind, human_bytes,
};
pub use service_layer::AppContext;

/// Ensures text written to a file or stream ends with exactly one trailing
/// newline. Both the CLI and the GUI "Save output" action use this, so files
/// written by either interface are byte-identical (docs/SPEC.md §6).
pub fn with_trailing_newline(text: &str) -> std::borrow::Cow<'_, str> {
    if text.is_empty() || text.ends_with('\n') {
        std::borrow::Cow::Borrowed(text)
    } else {
        std::borrow::Cow::Owned(format!("{text}\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::with_trailing_newline;

    #[test]
    fn trailing_newline_is_added_once() {
        assert_eq!(with_trailing_newline("{}"), "{}\n");
        assert_eq!(with_trailing_newline("a\r\n"), "a\r\n");
        assert_eq!(with_trailing_newline(""), "");
    }
}
