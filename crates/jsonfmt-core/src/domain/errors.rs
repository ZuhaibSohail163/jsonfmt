//! Structured domain errors and their stable categories (Task 1011, 1080).

use std::fmt;
use std::io;
use std::path::PathBuf;

use super::entities::OutputFormat;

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
        line: usize,
        column: usize,
        message: String,
    },
    /// An object contains the same key twice. Rejected rather than silently
    /// keeping one value (docs/SPEC.md §2.3).
    DuplicateKey {
        key: String,
        line: usize,
        column: usize,
    },
    /// Input bytes are not UTF-8 (including UTF-16 input).
    InvalidEncoding { message: String },
    /// Input is larger than `Limits::max_input_bytes`. `size` is `None` when
    /// reading stopped at the limit (streams), so the true size is unknown.
    InputTooLarge { size: Option<u64>, max: u64 },
    /// Arrays/objects are nested deeper than `Limits::max_depth`.
    NestingTooDeep {
        max: usize,
        line: usize,
        column: usize,
    },
    /// The requested output format does not exist in this build.
    UnsupportedFormat { name: String },
    /// An option value is out of range or not applicable.
    InvalidOption {
        option: String,
        value: String,
        reason: String,
    },
    /// The JSON is valid but cannot be represented in the target format.
    /// `path` is a JSONPath-like location such as `$[3].address`.
    UnsupportedConversion {
        format: OutputFormat,
        path: String,
        reason: String,
    },
    /// A file or stream operation failed.
    Io {
        operation: IoOperation,
        path: Option<PathBuf>,
        kind: io::ErrorKind,
        message: String,
    },
    /// The output file exists and overwriting was not permitted.
    OutputExists { path: PathBuf },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IoOperation {
    Read,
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
    pub fn category(&self) -> ErrorCategory {
        match self {
            Self::EmptyInput
            | Self::Parse { .. }
            | Self::DuplicateKey { .. }
            | Self::InvalidEncoding { .. } => ErrorCategory::InvalidInput,
            Self::UnsupportedFormat { .. } | Self::InvalidOption { .. } => ErrorCategory::Usage,
            Self::Io { .. } | Self::OutputExists { .. } => ErrorCategory::Io,
            Self::UnsupportedConversion { .. } => ErrorCategory::Conversion,
            Self::InputTooLarge { .. } | Self::NestingTooDeep { .. } => ErrorCategory::Limit,
        }
    }

    /// `(line, column)` when the error points into the input text.
    pub fn location(&self) -> Option<(usize, usize)> {
        match self {
            Self::Parse { line, column, .. }
            | Self::DuplicateKey { line, column, .. }
            | Self::NestingTooDeep { line, column, .. } => Some((*line, *column)),
            _ => None,
        }
    }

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
