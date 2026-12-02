//! Type generation from a JSON sample (Task 1058): TypeScript declarations
//! and JSON Schema (draft 2020-12). Both are pure functions over the domain
//! value model. They share only the shape inference in [`infer`]; rendering
//! is separate so either output can change without affecting the other.

pub(crate) mod infer;
mod schema;
mod typescript;

pub(crate) use schema::to_json_schema;
pub(crate) use typescript::to_typescript;
