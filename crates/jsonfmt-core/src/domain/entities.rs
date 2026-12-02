//! Domain entities and options (Task 1009).

use std::fmt;
use std::str::FromStr;

use super::errors::DomainError;

/// The in-memory JSON value model.
///
/// This is `serde_json::Value` built with the `preserve_order` (object keys keep
/// input order) and `arbitrary_precision` (numbers keep their exact source text)
/// features. See `docs/SPEC.md` §2 for the number and key-order policy.
pub type JsonValue = serde_json::Value;

/// A successfully parsed JSON document.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonDocument {
    value: JsonValue,
}

impl JsonDocument {
    /// Wraps an already parsed value.
    pub fn new(value: JsonValue) -> Self {
        Self { value }
    }

    /// The parsed value.
    pub fn value(&self) -> &JsonValue {
        &self.value
    }

    /// Takes ownership of the parsed value.
    pub fn into_value(self) -> JsonValue {
        self.value
    }

    /// Type of the top-level value.
    pub fn kind(&self) -> ValueKind {
        ValueKind::of(&self.value)
    }
}

/// The JSON type of a value. Used for validation reports and diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueKind {
    /// `{…}`
    Object,
    /// `[…]`
    Array,
    /// `"…"`
    String,
    /// Any JSON number.
    Number,
    /// `true` or `false`.
    Boolean,
    /// `null`.
    Null,
}

impl ValueKind {
    /// Type of `value`.
    pub fn of(value: &JsonValue) -> Self {
        match value {
            JsonValue::Object(_) => Self::Object,
            JsonValue::Array(_) => Self::Array,
            JsonValue::String(_) => Self::String,
            JsonValue::Number(_) => Self::Number,
            JsonValue::Bool(_) => Self::Boolean,
            JsonValue::Null => Self::Null,
        }
    }

    /// Lowercase name, e.g. `"object"` (used in messages).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Object => "object",
            Self::Array => "array",
            Self::String => "string",
            Self::Number => "number",
            Self::Boolean => "boolean",
            Self::Null => "null",
        }
    }
}

impl fmt::Display for ValueKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Indentation used by pretty output (JSON, XML and YAML).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IndentStyle {
    /// `n` spaces per level, `1..=IndentStyle::MAX_SPACES`.
    Spaces(u8),
    /// One horizontal tab per level. YAML forbids tabs, so YAML output uses
    /// two spaces instead (docs/SPEC.md §5).
    Tab,
}

impl IndentStyle {
    /// Largest accepted number of spaces per level.
    pub const MAX_SPACES: u8 = 16;

    /// Builds a space indent, rejecting `0` and values above [`Self::MAX_SPACES`].
    pub fn spaces(n: u8) -> Result<Self, DomainError> {
        if n == 0 || n > Self::MAX_SPACES {
            return Err(DomainError::InvalidOption {
                option: "indent".into(),
                value: n.to_string(),
                reason: format!(
                    "use 1-{} spaces or \"tab\" (use minify for no whitespace)",
                    Self::MAX_SPACES
                ),
            });
        }
        Ok(Self::Spaces(n))
    }

    /// The text emitted for one indentation level.
    pub fn unit(self) -> String {
        match self {
            Self::Spaces(n) => " ".repeat(usize::from(n)),
            Self::Tab => "\t".to_string(),
        }
    }

    /// Indentation width in spaces when tabs are not allowed (YAML).
    pub fn space_width(self) -> usize {
        match self {
            Self::Spaces(n) => usize::from(n),
            Self::Tab => 2,
        }
    }
}

impl Default for IndentStyle {
    fn default() -> Self {
        Self::Spaces(2)
    }
}

impl FromStr for IndentStyle {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let trimmed = s.trim();
        if trimmed.eq_ignore_ascii_case("tab") || trimmed == "\t" {
            return Ok(Self::Tab);
        }
        match trimmed.parse::<u8>() {
            Ok(n) => Self::spaces(n),
            Err(_) => Err(DomainError::InvalidOption {
                option: "indent".into(),
                value: s.to_string(),
                reason: format!(
                    "expected a number of spaces (1-{}) or \"tab\"",
                    Self::MAX_SPACES
                ),
            }),
        }
    }
}

impl fmt::Display for IndentStyle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spaces(n) => write!(f, "{n}"),
            Self::Tab => f.write_str("tab"),
        }
    }
}

/// Options for pretty-printed JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FormatOptions {
    /// Indentation per nesting level.
    pub indent: IndentStyle,
    /// Sort object keys recursively by Unicode code point. When `false`, input
    /// order is preserved.
    pub sort_keys: bool,
}

/// Conversion targets. JSON pretty/minify are separate commands, not targets.
/// TypeScript and JSON Schema are generation targets: they describe the
/// document's structure instead of re-encoding its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum OutputFormat {
    /// XML 1.0 (docs/SPEC.md §4.2).
    Xml,
    /// RFC 4180 CSV (docs/SPEC.md §4.3).
    Csv,
    /// YAML 1.2 (docs/SPEC.md §4.4).
    Yaml,
    /// TypeScript declarations inferred from the document as a sample
    /// (docs/SPEC.md §4.5).
    TypeScript,
    /// JSON Schema (draft 2020-12) inferred from the document as a sample
    /// (docs/SPEC.md §4.6).
    JsonSchema,
}

impl OutputFormat {
    /// Every conversion target shipped in this build. The GUI and the CLI both
    /// derive their format lists from this (via `AppContext::supported_targets`),
    /// so a format can never be offered by one interface and not the other.
    pub const ALL: [OutputFormat; 5] = [
        OutputFormat::Xml,
        OutputFormat::Csv,
        OutputFormat::Yaml,
        OutputFormat::TypeScript,
        OutputFormat::JsonSchema,
    ];

    /// Lowercase identifier used by the CLI (`--to xml`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Xml => "xml",
            Self::Csv => "csv",
            Self::Yaml => "yaml",
            Self::TypeScript => "typescript",
            Self::JsonSchema => "json-schema",
        }
    }

    /// Name for messages and the GUI, e.g. `"XML"`.
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Xml => "XML",
            Self::Csv => "CSV",
            Self::Yaml => "YAML",
            Self::TypeScript => "TypeScript",
            Self::JsonSchema => "JSON Schema",
        }
    }

    /// File extension without the leading dot, e.g. `"yaml"` or `"schema.json"`.
    pub fn file_extension(self) -> &'static str {
        match self {
            Self::Xml => "xml",
            Self::Csv => "csv",
            Self::Yaml => "yaml",
            Self::TypeScript => "ts",
            Self::JsonSchema => "schema.json",
        }
    }

    /// True for targets that generate types from the document treated as a
    /// sample, rather than converting its data (docs/SPEC.md §4.5–4.6).
    pub fn is_type_generator(self) -> bool {
        matches!(self, Self::TypeScript | Self::JsonSchema)
    }
}

impl fmt::Display for OutputFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

impl FromStr for OutputFormat {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "xml" => Ok(Self::Xml),
            "csv" => Ok(Self::Csv),
            "yaml" | "yml" => Ok(Self::Yaml),
            "typescript" | "ts" => Ok(Self::TypeScript),
            "json-schema" | "jsonschema" | "schema" => Ok(Self::JsonSchema),
            _ => Err(DomainError::UnsupportedFormat {
                name: s.to_string(),
            }),
        }
    }
}

/// How CSV output treats cells that a spreadsheet could interpret as a formula
/// (string cells or headers starting with `=`, `+`, `-`, `@`, tab or carriage
/// return). See docs/SPEC.md §4.3 (Task 1071).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CsvFormulaPolicy {
    /// Prefix the cell with a single quote `'` so spreadsheets show it as text.
    /// This is the default. It is lossy: the quote is part of the CSV data.
    #[default]
    Escape,
    /// Fail the conversion with an error naming the first offending cell.
    Reject,
    /// Write cells unchanged. Only use this when the CSV will never be opened
    /// in spreadsheet software.
    Off,
}

impl CsvFormulaPolicy {
    /// Every policy, in the order shown in the GUI.
    pub const ALL: [CsvFormulaPolicy; 3] = [Self::Escape, Self::Reject, Self::Off];

    /// Identifier used by the CLI (`--csv-formula escape`).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Escape => "escape",
            Self::Reject => "reject",
            Self::Off => "off",
        }
    }
}

impl fmt::Display for CsvFormulaPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for CsvFormulaPolicy {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "escape" => Ok(Self::Escape),
            "reject" => Ok(Self::Reject),
            "off" => Ok(Self::Off),
            _ => Err(DomainError::InvalidOption {
                option: "csv-formula".into(),
                value: s.to_string(),
                reason: "expected one of: escape, reject, off".into(),
            }),
        }
    }
}

/// Options shared by every converter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ConvertOptions {
    /// Indentation for XML, YAML, TypeScript and JSON Schema output. CSV has
    /// no indentation.
    pub indent: IndentStyle,
    /// Sort object keys recursively (also orders CSV columns).
    pub sort_keys: bool,
    /// How CSV treats formula-like cells (ignored by XML and YAML).
    pub csv_formula_policy: CsvFormulaPolicy,
}

/// Result of a successful validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ValidationReport {
    /// Type of the top-level value.
    pub kind: ValueKind,
}
