//! # jsonfmt-core
//!
//! The shared engine behind both jsonfmt front ends: the `jsonfmt` headless CLI
//! and the `jsonfmt-gui` desktop application. Every parse, format, minify,
//! validate and convert operation goes through [`AppContext::dispatch`], so both
//! interfaces produce identical results and identical error categories.
//!
//! Layers (dependencies point inward only; see `docs/ARCHITECTURE.md`):
//!
//! * [`domain`]: JSON value model, options, limits, errors, and the pure
//!   serialization, conversion, generation, repair, patch and redaction
//!   rules. No I/O.
//! * [`application`]: commands, ports (traits) and use cases, dispatched by
//!   [`AppContext`].
//! * [`infrastructure`]: serde_json parser, CSV and YAML importers, port
//!   adapters, filesystem I/O.
//! * `composition` (private): [`AppContext::new`] wires infrastructure into
//!   the application; [`update_checker`] wires the HTTPS release source into
//!   the update use case (the only network access, on explicit request).
//!
//! This crate has no dependency on iced, clap, or any other UI or
//! argument-parsing crate (checked by `tests/architecture.rs`).
//!
//! ```
//! use jsonfmt_core::{AppContext, Command, CommandOutput, FormatJson, FormatOptions};
//!
//! let ctx = AppContext::new();
//! let cmd = Command::Format(FormatJson { input: "[1,2]".into(), options: FormatOptions::default() });
//! assert_eq!(ctx.dispatch(cmd).unwrap(), CommandOutput::Text("[\n  1,\n  2\n]".into()));
//! ```

#![warn(missing_docs)]

pub mod application;
mod composition;
pub use composition::update_checker;
pub mod domain;
pub mod infrastructure;

pub use application::{
    AppContext, Command, CommandOutput, ConvertJson, FormatJson, ImportJson, LinesAction,
    LinesJson, MinifyJson, QueryJson, RedactJson, RepairJson, ValidateJson,
};
pub use domain::{
    ConvertOptions, CsvDelimiter, CsvFormulaPolicy, CsvImportOptions, DEFAULT_REPLACEMENT,
    DiffFormat, DiffOptions, DiffReport, DomainError, ErrorCategory, FormatOptions, ImportOptions,
    IndentStyle, InputFormat, IoOperation, JsonDocument, JsonPathQuery, JsonValue, Limits,
    LinesReport, OutputFormat, PatchKind, QueryOptions, QueryReport, RedactOptions, RedactReport,
    Repair, RepairKind, RepairReport, ValidationReport, ValueKind, human_bytes,
    with_trailing_newline,
};
