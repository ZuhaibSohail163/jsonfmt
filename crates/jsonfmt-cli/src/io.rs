//! CLI input/output: where documents come from, where results go, and the
//! overwrite-safety checks (Tasks 1081, 1092). File reading and atomic
//! writing themselves are the shared core's `infrastructure::fs`.

use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use jsonfmt_core::infrastructure::fs::{read_input_file, read_input_stream};
use jsonfmt_core::{DomainError, IoOperation, Limits};

use crate::failure::Failure;

/// Process standard streams, injected for testability.
pub struct Streams<'a> {
    pub stdin: &'a mut dyn Read,
    pub stdin_is_terminal: bool,
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
}

/// Where a document comes from; also its name in diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Source {
    /// Standard input; `explicit` when the user passed `-`.
    Stdin {
        explicit: bool,
    },
    File(PathBuf),
}

impl Source {
    /// `None` or `-` means standard input.
    pub(crate) fn from_arg(arg: Option<&Path>) -> Self {
        match arg {
            None => Source::Stdin { explicit: false },
            Some(p) if p.as_os_str() == "-" => Source::Stdin { explicit: true },
            Some(p) => Source::File(p.to_path_buf()),
        }
    }

    pub(crate) fn name(&self) -> String {
        match self {
            Source::Stdin { .. } => "<stdin>".into(),
            Source::File(p) => p.display().to_string(),
        }
    }
}

/// Reads and decodes a document within `limits`. Refuses to wait on an
/// interactive terminal unless the user asked for stdin explicitly (`-`).
pub(crate) fn read_source(
    source: &Source,
    streams: &mut Streams<'_>,
    limits: &Limits,
) -> Result<String, Failure> {
    let result = match source {
        Source::Stdin { explicit: false } if streams.stdin_is_terminal => {
            return Err(Failure::Usage(
                "no input: give a FILE argument or pipe JSON to standard input \
                 (use \"-\" to type JSON into the terminal)"
                    .into(),
            ));
        }
        Source::Stdin { .. } => read_input_stream(&mut *streams.stdin, limits),
        Source::File(p) => read_input_file(p, limits),
    };
    result.map_err(|error| Failure::domain(Some(source.name()), error))
}

/// Checks an output destination *before* any work is done, so a refused
/// overwrite costs nothing and never leaves partial state.
pub(crate) fn check_destination(
    source: &Source,
    destination: &Path,
    force: bool,
) -> Result<(), Failure> {
    if let Source::File(src) = source
        && same_file(src, destination)
        && !force
    {
        return Err(Failure::Usage(format!(
            "output file '{}' is the input file; pass --force to replace it in place",
            destination.display()
        )));
    }
    if !force && destination.exists() {
        return Err(Failure::domain(
            None,
            DomainError::OutputExists {
                path: destination.to_path_buf(),
            },
        ));
    }
    Ok(())
}

/// Writes result bytes to stdout. A closed reader (`jsonfmt … | head`) is
/// not an error.
pub(crate) fn write_stdout(stdout: &mut dyn Write, bytes: &[u8]) -> Result<(), Failure> {
    match stdout.write_all(bytes).and_then(|()| stdout.flush()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(e) => Err(Failure::domain(
            None,
            DomainError::Io {
                operation: IoOperation::Write,
                path: Some(PathBuf::from("<stdout>")),
                kind: e.kind(),
                message: e.to_string(),
            },
        )),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sources_from_arguments() {
        assert_eq!(Source::from_arg(None), Source::Stdin { explicit: false });
        assert_eq!(
            Source::from_arg(Some(Path::new("-"))),
            Source::Stdin { explicit: true }
        );
        let f = Source::from_arg(Some(Path::new("a.json")));
        assert_eq!(f.name(), "a.json");
        assert_eq!(Source::Stdin { explicit: true }.name(), "<stdin>");
    }

    #[test]
    fn broken_pipe_is_not_an_error() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::from(io::ErrorKind::BrokenPipe))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert!(write_stdout(&mut Closed, b"x").is_ok());
    }

    #[test]
    fn other_stdout_errors_are_io_failures() {
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("disk full"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert_eq!(write_stdout(&mut Full, b"x").unwrap_err().exit_code(), 3);
    }

    #[test]
    fn destination_checks() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("in.json");
        std::fs::write(&existing, "[]").unwrap();
        let src = Source::File(existing.clone());
        // Same file: usage error unless forced.
        assert_eq!(
            check_destination(&src, &existing, false)
                .unwrap_err()
                .exit_code(),
            2
        );
        assert!(check_destination(&src, &existing, true).is_ok());
        // Existing other file: I/O error unless forced.
        let stdin = Source::Stdin { explicit: false };
        assert_eq!(
            check_destination(&stdin, &existing, false)
                .unwrap_err()
                .exit_code(),
            3
        );
        // New file: fine.
        assert!(check_destination(&stdin, &dir.path().join("new.json"), false).is_ok());
    }
}
