//! Infrastructure layer: integrations with the outside world, implementing the
//! application ports.
//!
//! * `SerdeJsonParser` (the [`JsonParser`](crate::application::ports::JsonParser)
//!   port): serde_json, plus depth/duplicate-key checks and error mapping.
//! * `JsonWriter`, `XmlConverter`, `CsvConverter`, `YamlConverter`: thin port
//!   adapters over the pure algorithms in `domain`.
//! * [`fs`]: bounded reading of files/streams and atomic file writes, used
//!   directly by the CLI and the GUI.
//! * [`update`]: the HTTPS release source and installation detection for
//!   update checks (the only user of the HTTP client).
//!
//! Depends on `domain` and `application::ports`; never on the composition
//! root or on any front end.

mod adapters;
pub mod fs;
mod json_parser;
pub mod update;

pub use adapters::{
    CsvConverter, JsonSchemaGenerator, JsonWriter, TypeScriptGenerator, XmlConverter, YamlConverter,
};
pub use json_parser::SerdeJsonParser;
