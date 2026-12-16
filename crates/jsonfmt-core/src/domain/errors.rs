//! Structured domain errors and their stable categories (Task 1011, 1080).

use std::fmt;
use std::io;
use std::path::PathBuf;

use super::entities::{InputFormat, OutputFormat};

/// Every failure the engine can report. Errors are values, never panics, and
/// their `Display` text is safe to show to users: it never echoes document
/// content except a short, escaped key name for duplicate-key errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    /// Input is empty or contains only JSON whitespace.
    EmptyInput,
    /// JSON syntax error. `line` and `column` are 1-based; `column` counts
    /// Unicode scalar values (characters), not bytes.
    Parse {
        /// 1-based line of the error.
        line: usize,
        /// 1-based character column of the error.
        column: usize,
        /// Parser description, e.g. "trailing comma", possibly followed by the
        /// unclosed construct for incomplete input.
        message: String,
    },
    /// An object contains the same key twice. Rejected rather than silently
    /// keeping one value (docs/SPEC.md §2.3).
    DuplicateKey {
        /// The repeated key, after unescaping (`"a"` and `"a"` collide).
        key: String,
        /// 1-based line of the second occurrence.
        line: usize,
        /// 1-based character column just after the second occurrence.
        column: usize,
    },
    /// Input bytes are not UTF-8 (including UTF-16 input).
    InvalidEncoding {
        /// What was detected, e.g. a UTF-16 byte order mark or the offset of
        /// the first invalid byte.
        message: String,
    },
    /// Input is larger than `Limits::max_input_bytes`.
    InputTooLarge {
        /// Actual size in bytes, or `None` when reading stopped at the limit
        /// (streams), so the true size is unknown.
        size: Option<u64>,
        /// The limit that was exceeded, in bytes.
        max: u64,
    },
    /// Arrays/objects are nested deeper than `Limits::max_depth`.
    NestingTooDeep {
        /// The depth limit.
        max: usize,
        /// 1-based line of the first bracket beyond the limit.
        line: usize,
        /// 1-based character column of that bracket.
        column: usize,
    },
    /// The requested output format does not exist in this build.
    UnsupportedFormat {
        /// The name as given by the user.
        name: String,
    },
    /// An option value is out of range or not applicable.
    InvalidOption {
        /// Option name, e.g. `indent`.
        option: String,
        /// The rejected value as given.
        value: String,
        /// What would be accepted.
        reason: String,
    },
    /// The JSON is valid but cannot be represented in the target format.
    UnsupportedConversion {
        /// Target format.
        format: OutputFormat,
        /// JSONPath-like location of the value, e.g. `$[3].address`.
        path: String,
        /// Why the value cannot be represented.
        reason: String,
    },
    /// A file or stream operation failed.
    Io {
        /// Whether reading or writing failed.
        operation: IoOperation,
        /// The file involved, if any (`None` for stdin/stdout without a path).
        path: Option<PathBuf>,
        /// The underlying error kind, for programmatic handling.
        kind: io::ErrorKind,
        /// Short, portable description (see [`DomainError::io`]).
        message: String,
    },
    /// The output file exists and overwriting was not permitted.
    OutputExists {
        /// The existing destination.
        path: PathBuf,
    },
    /// A JSONPath query is not valid RFC 9535 syntax (or uses an unsupported
    /// function).
    InvalidQuery {
        /// 1-based character position of the problem in the query.
        position: usize,
        /// What is wrong.
        message: String,
    },
    /// A query was stopped because it needed too much work or output
    /// (docs/SPEC.md §4.7).
    QueryLimit {
        /// Which bound was reached.
        message: String,
    },
    /// CSV or YAML input cannot be read as JSON (docs/SPEC.md §5). The message
    /// never contains cell or scalar values.
    Import {
        /// The input format.
        format: InputFormat,
        /// 1-based line of the problem.
        line: usize,
        /// 1-based character column of the problem.
        column: usize,
        /// What is wrong, e.g. "row 4 has 3 fields but the header has 2".
        message: String,
    },
    /// Reading CSV or YAML input was stopped because the result would be too
    /// large, e.g. by YAML alias expansion (docs/SPEC.md §4.16).
    ImportLimit {
        /// The input format.
        format: InputFormat,
        /// Which bound was reached.
        message: String,
    },
    /// A JSON Patch or JSON Merge Patch cannot be applied (docs/SPEC.md §4.12).
    /// Nothing is changed when a patch fails. Messages name the operation and
    /// its JSON Pointer, never document values.
    Patch {
        /// 0-based index of the failing operation in the patch array, or
        /// `None` when the patch document as a whole is invalid.
        index: Option<usize>,
        /// The operation's `path` (or `from`) as written, if any.
        pointer: Option<String>,
        /// What is wrong.
        message: String,
    },
}

/// Direction of a failed I/O operation in [`DomainError::Io`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IoOperation {
    /// Reading input (file or stream).
    Read,
    /// Writing output (file or stream).
    Write,
}

/// Stable error classes shared by the GUI and the CLI. The CLI exit status is
/// derived from the category, so the mapping is identical everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorCategory {
    /// Input is not acceptable JSON (syntax, duplicate key, encoding, empty).
    InvalidInput,
    /// Bad command-line usage, option value or unknown format.
    Usage,
    /// File or stream I/O failed, or overwrite was refused.
    Io,
    /// Valid JSON that the target format cannot represent.
    Conversion,
    /// A resource limit (size or nesting depth) was exceeded.
    Limit,
}

impl ErrorCategory {
    /// Process exit status used by the `jsonfmt` CLI. These values are part of
    /// the public CLI contract (docs/CLI.md "Exit codes") and must not change
    /// within a major version.
    pub fn exit_code(self) -> u8 {
        match self {
            Self::InvalidInput => 1,
            Self::Usage => 2,
            Self::Io => 3,
            Self::Conversion => 4,
            Self::Limit => 5,
        }
    }

    /// Human-readable category name, e.g. "conversion error".
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidInput => "invalid input",
            Self::Usage => "usage error",
            Self::Io => "I/O error",
            Self::Conversion => "conversion error",
            Self::Limit => "limit exceeded",
        }
    }
}

impl DomainError {
    /// Stable classification of this error (drives CLI exit codes).
    pub fn category(&self) -> ErrorCategory {
        match self {
            Self::EmptyInput
            | Self::Parse { .. }
            | Self::DuplicateKey { .. }
            | Self::InvalidEncoding { .. }
            | Self::Import { .. }
            | Self::Patch { .. } => ErrorCategory::InvalidInput,
            Self::UnsupportedFormat { .. }
            | Self::InvalidOption { .. }
            | Self::InvalidQuery { .. } => ErrorCategory::Usage,
            Self::Io { .. } | Self::OutputExists { .. } => ErrorCategory::Io,
            Self::UnsupportedConversion { .. } => ErrorCategory::Conversion,
            Self::InputTooLarge { .. }
            | Self::NestingTooDeep { .. }
            | Self::QueryLimit { .. }
            | Self::ImportLimit { .. } => ErrorCategory::Limit,
        }
    }

    /// `(line, column)` when the error points into the input text.
    pub fn location(&self) -> Option<(usize, usize)> {
        match self {
            Self::Parse { line, column, .. }
            | Self::DuplicateKey { line, column, .. }
            | Self::NestingTooDeep { line, column, .. }
            | Self::Import { line, column, .. } => Some((*line, *column)),
            _ => None,
        }
    }

    /// Builds an [`DomainError::Io`] with a short, portable description of
    /// `error` (e.g. "permission denied" rather than an OS-specific text).
    pub fn io(operation: IoOperation, path: Option<PathBuf>, error: &io::Error) -> Self {
        Self::Io {
            operation,
            path,
            kind: error.kind(),
            message: describe_io_error(error),
        }
    }
}

fn describe_io_error(error: &io::Error) -> String {
    match error.kind() {
        io::ErrorKind::NotFound => "no such file or directory".into(),
        io::ErrorKind::PermissionDenied => "permission denied".into(),
        io::ErrorKind::AlreadyExists => "file already exists".into(),
        io::ErrorKind::IsADirectory => "is a directory".into(),
        _ => error.to_string(),
    }
}

/// Escapes control characters and truncates user-provided text that ends up in
/// a diagnostic, so error messages stay short, single-line and safe to log.
pub fn safe_snippet(text: &str) -> String {
    const MAX_CHARS: usize = 64;
    let mut out = String::new();
    for (count, c) in text.chars().enumerate() {
        if count == MAX_CHARS {
            out.push('…');
            break;
        }
        if c.is_control() {
            out.extend(c.escape_default());
        } else {
            out.push(c);
        }
    }
    out
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => f.write_str("input is empty; expected a JSON value"),
            Self::Parse {
                line,
                column,
                message,
            } => {
                write!(f, "invalid JSON at line {line}, column {column}: {message}")
            }
            Self::DuplicateKey { key, line, column } => write!(
                f,
                "duplicate object key \"{}\" at line {line}, column {column} \
                 (duplicate keys are rejected to avoid silent data loss)",
                safe_snippet(key)
            ),
            Self::InvalidEncoding { message } => write!(f, "invalid text encoding: {message}"),
            Self::InputTooLarge {
                size: Some(size),
                max,
            } => write!(
                f,
                "input is {} which exceeds the {} size limit",
                human_bytes(*size),
                human_bytes(*max)
            ),
            Self::InputTooLarge { size: None, max } => {
                write!(f, "input exceeds the {} size limit", human_bytes(*max))
            }
            Self::NestingTooDeep { max, line, column } => write!(
                f,
                "nesting depth exceeds the limit of {max} at line {line}, column {column}"
            ),
            Self::UnsupportedFormat { name } => {
                let supported: Vec<&str> = OutputFormat::ALL.iter().map(|f| f.as_str()).collect();
                write!(
                    f,
                    "unsupported output format \"{}\" (supported: {})",
                    safe_snippet(name),
                    supported.join(", ")
                )
            }
            Self::InvalidOption {
                option,
                value,
                reason,
            } => {
                write!(
                    f,
                    "invalid value \"{}\" for {option}: {reason}",
                    safe_snippet(value)
                )
            }
            Self::UnsupportedConversion {
                format,
                path,
                reason,
            } => {
                write!(f, "cannot convert to {format} at {path}: {reason}")
            }
            Self::Io {
                operation,
                path,
                message,
                ..
            } => {
                let verb = match operation {
                    IoOperation::Read => "read",
                    IoOperation::Write => "write",
                };
                match path {
                    Some(p) => write!(f, "could not {verb} '{}': {message}", p.display()),
                    None => write!(f, "could not {verb}: {message}"),
                }
            }
            Self::OutputExists { path } => write!(
                f,
                "output file '{}' already exists and overwriting was not permitted",
                path.display()
            ),
            Self::InvalidQuery { position, message } => write!(
                f,
                "invalid JSONPath query at position {position}: {}",
                safe_snippet(message)
            ),
            Self::QueryLimit { message } => write!(f, "query stopped: {message}"),
            Self::Import {
                format,
                line,
                column,
                message,
            } => write!(
                f,
                "invalid {format} at line {line}, column {column}: {message}"
            ),
            Self::ImportLimit { format, message } => {
                write!(f, "{format} input stopped: {message}")
            }
            Self::Patch {
                index,
                pointer,
                message,
            } => match (index, pointer) {
                (Some(i), Some(p)) => write!(
                    f,
                    "cannot apply patch: operation {i} (\"{}\"): {message}",
                    safe_snippet(p)
                ),
                (Some(i), None) => write!(f, "cannot apply patch: operation {i}: {message}"),
                (None, _) => write!(f, "cannot apply patch: {message}"),
            },
        }
    }
}

impl std::error::Error for DomainError {}

/// Formats a byte count for diagnostics (binary units).
pub fn human_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * KIB;
    if bytes >= MIB && bytes.is_multiple_of(MIB) {
        format!("{} MiB", bytes / MIB)
    } else if bytes >= MIB {
        format!("{:.1} MiB", bytes as f64 / MIB as f64)
    } else if bytes >= KIB {
        format!("{:.1} KiB", bytes as f64 / KIB as f64)
    } else {
        format!("{bytes} bytes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The user-visible wording is part of the CLI/GUI contract; pin it.
    #[test]
    fn every_variant_has_a_stable_message() {
        let io_err = |operation, path: Option<&str>, message: &str| DomainError::Io {
            operation,
            path: path.map(PathBuf::from),
            kind: io::ErrorKind::Other,
            message: message.into(),
        };
        let cases: Vec<(DomainError, &str)> = vec![
            (
                DomainError::EmptyInput,
                "input is empty; expected a JSON value",
            ),
            (
                DomainError::Parse {
                    line: 2,
                    column: 5,
                    message: "trailing comma".into(),
                },
                "invalid JSON at line 2, column 5: trailing comma",
            ),
            (
                DomainError::InvalidEncoding {
                    message: "invalid UTF-8 at byte offset 3".into(),
                },
                "invalid text encoding: invalid UTF-8 at byte offset 3",
            ),
            (
                DomainError::InputTooLarge {
                    size: Some(3 * 1024 * 1024),
                    max: 2 * 1024 * 1024,
                },
                "input is 3 MiB which exceeds the 2 MiB size limit",
            ),
            (
                DomainError::InputTooLarge {
                    size: None,
                    max: 64 * 1024 * 1024,
                },
                "input exceeds the 64 MiB size limit",
            ),
            (
                DomainError::NestingTooDeep {
                    max: 100,
                    line: 1,
                    column: 101,
                },
                "nesting depth exceeds the limit of 100 at line 1, column 101",
            ),
            (
                DomainError::UnsupportedFormat {
                    name: "toml".into(),
                },
                "unsupported output format \"toml\" (supported: xml, csv, yaml, jsonl, typescript, json-schema, csharp, python, rust)",
            ),
            (
                DomainError::InvalidOption {
                    option: "indent".into(),
                    value: "0".into(),
                    reason: "use 1-16".into(),
                },
                "invalid value \"0\" for indent: use 1-16",
            ),
            (
                DomainError::UnsupportedConversion {
                    format: OutputFormat::Csv,
                    path: "$[0].a".into(),
                    reason: "nested".into(),
                },
                "cannot convert to CSV at $[0].a: nested",
            ),
            (
                io_err(IoOperation::Read, Some("in.json"), "boom"),
                "could not read 'in.json': boom",
            ),
            (
                io_err(IoOperation::Write, None, "boom"),
                "could not write: boom",
            ),
            (
                DomainError::OutputExists {
                    path: "out.json".into(),
                },
                "output file 'out.json' already exists and overwriting was not permitted",
            ),
            (
                DomainError::InvalidQuery {
                    position: 3,
                    message: "expected ]".into(),
                },
                "invalid JSONPath query at position 3: expected ]",
            ),
            (
                DomainError::QueryLimit {
                    message: "the query selects more than 5,000,000 nodes".into(),
                },
                "query stopped: the query selects more than 5,000,000 nodes",
            ),
            (
                DomainError::Import {
                    format: InputFormat::Csv,
                    line: 4,
                    column: 1,
                    message: "row 3 has 3 fields but the header has 2".into(),
                },
                "invalid CSV at line 4, column 1: row 3 has 3 fields but the header has 2",
            ),
            (
                DomainError::ImportLimit {
                    format: InputFormat::Yaml,
                    message: "aliases expand to more than 1,000,000 values".into(),
                },
                "YAML input stopped: aliases expand to more than 1,000,000 values",
            ),
            (
                DomainError::Patch {
                    index: Some(2),
                    pointer: Some("/a/b".into()),
                    message: "the path does not exist".into(),
                },
                "cannot apply patch: operation 2 (\"/a/b\"): the path does not exist",
            ),
            (
                DomainError::Patch {
                    index: Some(0),
                    pointer: None,
                    message: "\"op\" is missing".into(),
                },
                "cannot apply patch: operation 0: \"op\" is missing",
            ),
            (
                DomainError::Patch {
                    index: None,
                    pointer: None,
                    message: "a JSON Patch must be an array of operations".into(),
                },
                "cannot apply patch: a JSON Patch must be an array of operations",
            ),
        ];
        for (err, expected) in cases {
            assert_eq!(err.to_string(), expected);
        }
        let dup = DomainError::DuplicateKey {
            key: "a\nb".into(),
            line: 1,
            column: 9,
        };
        assert!(
            dup.to_string()
                .starts_with("duplicate object key \"a\\nb\" at line 1, column 9")
        );
    }

    #[test]
    fn io_errors_get_short_portable_descriptions() {
        let cases = [
            (io::ErrorKind::NotFound, "no such file or directory"),
            (io::ErrorKind::PermissionDenied, "permission denied"),
            (io::ErrorKind::AlreadyExists, "file already exists"),
            (io::ErrorKind::IsADirectory, "is a directory"),
        ];
        for (kind, text) in cases {
            let err = DomainError::io(IoOperation::Read, None, &io::Error::from(kind));
            assert_eq!(err.to_string(), format!("could not read: {text}"));
            assert_eq!(err.category(), ErrorCategory::Io);
        }
        let other = DomainError::io(IoOperation::Write, None, &io::Error::other("disk full"));
        assert_eq!(other.to_string(), "could not write: disk full");
    }

    #[test]
    fn categories_have_names_and_byte_sizes_format() {
        let names: Vec<&str> = [
            ErrorCategory::InvalidInput,
            ErrorCategory::Usage,
            ErrorCategory::Io,
            ErrorCategory::Conversion,
            ErrorCategory::Limit,
        ]
        .iter()
        .map(|c| c.as_str())
        .collect();
        assert_eq!(
            names,
            [
                "invalid input",
                "usage error",
                "I/O error",
                "conversion error",
                "limit exceeded"
            ]
        );
        assert_eq!(human_bytes(1536), "1.5 KiB");
        assert_eq!(human_bytes(1024 * 1024 + 512 * 1024), "1.5 MiB");
        assert_eq!(human_bytes(1023), "1023 bytes");
    }
}
