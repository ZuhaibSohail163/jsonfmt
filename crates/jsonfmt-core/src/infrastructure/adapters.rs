//! Port implementations backed by the pure domain algorithms.
//!
//! These are deliberately thin: each type forwards to a function in
//! `domain::serialize` or `domain::convert`. They exist so the application
//! layer can depend on the [`JsonSerializer`] / [`FormatConverter`] ports
//! (substitutable with fakes in tests, registered per target format) while the
//! algorithms themselves stay pure and independently testable.

use crate::application::ports::{FormatConverter, JsonSerializer};
use crate::domain::{
    ConvertOptions, DomainError, FormatOptions, JsonValue, OutputFormat, convert, generate,
    serialize,
};

/// [`JsonSerializer`] that writes pretty or compact JSON (docs/SPEC.md §2-3).
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonWriter;

impl JsonSerializer for JsonWriter {
    fn pretty(&self, value: &JsonValue, options: &FormatOptions) -> String {
        serialize::to_pretty(value, options)
    }

    fn compact(&self, value: &JsonValue, sort_keys: bool) -> String {
        serialize::to_compact(value, sort_keys)
    }
}

/// [`FormatConverter`] for JSON → XML (docs/SPEC.md §4.2).
#[derive(Debug, Clone, Copy, Default)]
pub struct XmlConverter;

impl FormatConverter for XmlConverter {
    fn target(&self) -> OutputFormat {
        OutputFormat::Xml
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        convert::to_xml(value, options)
    }
}

/// [`FormatConverter`] for JSON → CSV with formula-injection protection
/// (docs/SPEC.md §4.3).
#[derive(Debug, Clone, Copy, Default)]
pub struct CsvConverter;

impl FormatConverter for CsvConverter {
    fn target(&self) -> OutputFormat {
        OutputFormat::Csv
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        convert::to_csv(value, options)
    }
}

/// [`FormatConverter`] for JSON → YAML 1.2 (docs/SPEC.md §4.4).
#[derive(Debug, Clone, Copy, Default)]
pub struct YamlConverter;

impl FormatConverter for YamlConverter {
    fn target(&self) -> OutputFormat {
        OutputFormat::Yaml
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        convert::to_yaml(value, options)
    }
}

/// [`FormatConverter`] that generates TypeScript declarations from the
/// document as a sample (docs/SPEC.md §4.5).
#[derive(Debug, Clone, Copy, Default)]
pub struct TypeScriptGenerator;

impl FormatConverter for TypeScriptGenerator {
    fn target(&self) -> OutputFormat {
        OutputFormat::TypeScript
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        generate::to_typescript(value, options)
    }
}

/// [`FormatConverter`] that generates a JSON Schema (draft 2020-12) from the
/// document as a sample (docs/SPEC.md §4.6).
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonSchemaGenerator;

impl FormatConverter for JsonSchemaGenerator {
    fn target(&self) -> OutputFormat {
        OutputFormat::JsonSchema
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        generate::to_json_schema(value, options)
    }
}

/// [`FormatConverter`] for JSON → JSON Lines (docs/SPEC.md §4.9).
#[derive(Debug, Clone, Copy, Default)]
pub struct JsonLinesConverter;

impl FormatConverter for JsonLinesConverter {
    fn target(&self) -> OutputFormat {
        OutputFormat::JsonLines
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        convert::to_json_lines(value, options)
    }
}

/// [`FormatConverter`] that generates C# records for System.Text.Json from
/// the document as a sample (docs/SPEC.md §4.10).
#[derive(Debug, Clone, Copy, Default)]
pub struct CSharpGenerator;

impl FormatConverter for CSharpGenerator {
    fn target(&self) -> OutputFormat {
        OutputFormat::CSharp
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        generate::to_csharp(value, options)
    }
}

/// [`FormatConverter`] that generates Python `TypedDict` classes from the
/// document as a sample (docs/SPEC.md §4.10).
#[derive(Debug, Clone, Copy, Default)]
pub struct PythonGenerator;

impl FormatConverter for PythonGenerator {
    fn target(&self) -> OutputFormat {
        OutputFormat::Python
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        generate::to_python(value, options)
    }
}

/// [`FormatConverter`] that generates Rust serde structs from the document
/// as a sample (docs/SPEC.md §4.10).
#[derive(Debug, Clone, Copy, Default)]
pub struct RustGenerator;

impl FormatConverter for RustGenerator {
    fn target(&self) -> OutputFormat {
        OutputFormat::Rust
    }

    fn convert(&self, value: &JsonValue, options: &ConvertOptions) -> Result<String, DomainError> {
        generate::to_rust(value, options)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_converter_reports_its_target() {
        assert_eq!(XmlConverter.target(), OutputFormat::Xml);
        assert_eq!(CsvConverter.target(), OutputFormat::Csv);
        assert_eq!(YamlConverter.target(), OutputFormat::Yaml);
        assert_eq!(TypeScriptGenerator.target(), OutputFormat::TypeScript);
        assert_eq!(JsonSchemaGenerator.target(), OutputFormat::JsonSchema);
        assert_eq!(JsonLinesConverter.target(), OutputFormat::JsonLines);
        assert_eq!(CSharpGenerator.target(), OutputFormat::CSharp);
        assert_eq!(PythonGenerator.target(), OutputFormat::Python);
        assert_eq!(RustGenerator.target(), OutputFormat::Rust);
    }

    #[test]
    fn generators_forward_to_the_domain_algorithms() {
        let v: JsonValue = serde_json::from_str(r#"{"a":1}"#).unwrap();
        let opts = ConvertOptions::default();
        assert_eq!(
            TypeScriptGenerator.convert(&v, &opts),
            generate::to_typescript(&v, &opts)
        );
        assert_eq!(
            JsonSchemaGenerator.convert(&v, &opts),
            generate::to_json_schema(&v, &opts)
        );
    }

    #[test]
    fn adapters_forward_to_the_domain_algorithms() {
        let v: JsonValue = serde_json::from_str(r#"[{"a":1}]"#).unwrap();
        let opts = ConvertOptions::default();
        assert_eq!(XmlConverter.convert(&v, &opts), convert::to_xml(&v, &opts));
        assert_eq!(CsvConverter.convert(&v, &opts).unwrap(), "a\r\n1\r\n");
        assert_eq!(YamlConverter.convert(&v, &opts).unwrap(), "- \"a\": 1");
        assert_eq!(JsonWriter.compact(&v, false), "[{\"a\":1}]");
        assert_eq!(
            JsonWriter.pretty(&v, &FormatOptions::default()),
            "[\n  {\n    \"a\": 1\n  }\n]"
        );
    }
}
