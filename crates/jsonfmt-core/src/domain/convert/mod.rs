//! Pure JSON → XML / CSV / YAML / JSON Lines conversions (docs/SPEC.md §4).
//!
//! Each converter is a function `(&JsonValue, &ConvertOptions) -> Result<String,
//! DomainError>` with no I/O and no shared state. Unrepresentable values fail with
//! [`DomainError::UnsupportedConversion`](crate::domain::DomainError) and a JSON path.
//! They are exposed to the application layer through the `FormatConverter` port
//! by thin adapters in `infrastructure::adapters`.

mod csv;
mod jsonl;
mod xml;
mod yaml;

pub(crate) use csv::to_csv;
pub(crate) use jsonl::to_json_lines;
pub(crate) use xml::to_xml;
pub(crate) use yaml::to_yaml;
