//! Service layer: one handler per command plus the `AppContext` dispatcher
//! (Tasks 1015-1021). Imports `domain` and `ports` only.

mod context;
#[cfg(test)]
mod fakes;
pub mod handlers;

pub use context::AppContext;
