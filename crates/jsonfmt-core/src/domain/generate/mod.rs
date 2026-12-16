//! Type generation from a JSON sample: TypeScript declarations and JSON
//! Schema (draft 2020-12) (Task 1058), C# records, Python `TypedDict`
//! classes and Rust serde structs (Tasks 1134–1136). All are pure functions
//! over the domain value model. They share the shape inference in [`infer`]
//! (and the C#/Python/Rust generators the naming helpers in `names`);
//! rendering is separate so each output can change without affecting the
//! others.

mod csharp;
pub(crate) mod infer;
mod names;
mod python;
mod rust;
mod schema;
mod typescript;

pub(crate) use csharp::to_csharp;
pub(crate) use python::to_python;
pub(crate) use rust::to_rust;
pub(crate) use schema::to_json_schema;
pub(crate) use typescript::to_typescript;
