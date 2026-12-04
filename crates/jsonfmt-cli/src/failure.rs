//! CLI failures: the single place that turns an error into one stderr line
//! and a process exit status (Task 1080; exit codes in docs/CLI.md §3).

use std::io::Write;

use jsonfmt_core::{DomainError, ErrorCategory};

/// A failure, with enough context for a one-line diagnostic.
#[derive(Debug)]
pub(crate) enum Failure {
    /// An error from the shared core. `source` names the input
    /// (`<stdin>` or a path) when the error relates to one.
    Domain {
        source: Option<String>,
        error: DomainError,
    },
    /// Invalid combination of arguments detected by the CLI itself.
    Usage(String),
    /// `jsonfmt update` could not reach or read the release list.
    Update(String),
}

impl Failure {
    pub(crate) fn domain(source: Option<String>, error: DomainError) -> Self {
        Failure::Domain { source, error }
    }

    /// Exit status, derived from the core's stable error categories.
    pub(crate) fn exit_code(&self) -> u8 {
        match self {
            Failure::Domain { error, .. } => error.category().exit_code(),
            Failure::Usage(_) => ErrorCategory::Usage.exit_code(),
            Failure::Update(_) => ErrorCategory::Io.exit_code(),
        }
    }

    /// Writes the diagnostic (and an optional hint) to stderr.
    pub(crate) fn report(&self, stderr: &mut dyn Write) {
        let line = match self {
            Failure::Domain {
                source: Some(s),
                error,
            } => format!("jsonfmt: error: {s}: {error}"),
            Failure::Domain {
                source: None,
                error,
            } => format!("jsonfmt: error: {error}"),
            Failure::Usage(msg) | Failure::Update(msg) => format!("jsonfmt: error: {msg}"),
        };
        // If stderr itself is gone there is nowhere left to report to.
        let _ = writeln!(stderr, "{line}");
        if let Failure::Domain {
            error: DomainError::OutputExists { .. },
            ..
        } = self
        {
            let _ = writeln!(stderr, "hint: pass --force to replace it");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reported(f: &Failure) -> String {
        let mut buf = Vec::new();
        f.report(&mut buf);
        String::from_utf8(buf).unwrap()
    }

    #[test]
    fn diagnostics_and_exit_codes() {
        let f = Failure::domain(Some("a.json".into()), DomainError::EmptyInput);
        assert_eq!(f.exit_code(), 1);
        assert_eq!(
            reported(&f),
            "jsonfmt: error: a.json: input is empty; expected a JSON value\n"
        );

        let f = Failure::Usage("bad".into());
        assert_eq!(
            (f.exit_code(), reported(&f)),
            (2, "jsonfmt: error: bad\n".to_string())
        );

        let f = Failure::domain(
            None,
            DomainError::OutputExists {
                path: "out.json".into(),
            },
        );
        assert_eq!(f.exit_code(), 3);
        assert!(reported(&f).ends_with("hint: pass --force to replace it\n"));

        let f = Failure::Update("the update check timed out; try again later".into());
        assert_eq!(f.exit_code(), 3);
        assert_eq!(
            reported(&f),
            "jsonfmt: error: the update check timed out; try again later\n"
        );
    }
}
