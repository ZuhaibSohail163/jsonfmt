//! Application layer: the use cases both front ends call.
//!
//! * [`commands`]: one input struct per user intent plus [`Command`] /
//!   [`CommandOutput`].
//! * [`ports`]: the traits the use cases need (parser, serializer,
//!   converter, importer), implemented in `infrastructure`.
//! * `use_cases`: one function per command (validate input → parse → execute).
//! * [`AppContext`]: holds the ports and limits and dispatches commands.
//!
//! This layer depends on `domain` only. Real adapters are wired in by the
//! crate's composition root (`AppContext::new`), never imported here
//! (enforced by `tests/architecture.rs`).

pub mod commands;
mod context;
#[cfg(test)]
mod fakes;
pub mod ports;
pub mod update;
mod use_cases;

pub use commands::{
    Command, CommandOutput, ConvertJson, FormatJson, ImportJson, LinesAction, LinesJson,
    MinifyJson, QueryJson, RedactJson, RepairJson, ValidateJson,
};
pub use context::AppContext;
