//! Filesystem and stream adapter: bounded input reading and safe (atomic)
//! output writing, shared by the CLI and the GUI (Tasks 1036, 1070, 1074,
//! 1081). Policy: docs/SPEC.md §6-7.

use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

use crate::domain::{DomainError, IoOperation, Limits};

/// Decodes raw input bytes as UTF-8 text.
///
/// * A UTF-8 byte order mark is removed.
/// * UTF-16/UTF-32 (detected by BOM or NUL bytes) and invalid UTF-8 are
///   rejected with [`DomainError::InvalidEncoding`].
pub fn decode_input(mut bytes: Vec<u8>) -> Result<String, DomainError> {
    if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
        return Err(DomainError::InvalidEncoding {
            message: "input looks like UTF-16 (byte order mark found); save it as UTF-8".into(),
        });
    }
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes.drain(..3);
    }
    if let Some(pos) = bytes.iter().position(|&b| b == 0) {
        return Err(DomainError::InvalidEncoding {
            message: format!(
                "NUL byte at offset {pos}; UTF-16, UTF-32 and binary input are not supported"
            ),
        });
    }
    String::from_utf8(bytes).map_err(|e| DomainError::InvalidEncoding {
        message: format!(
            "invalid UTF-8 at byte offset {}",
            e.utf8_error().valid_up_to()
        ),
    })
}

/// Reads at most `limits.max_input_bytes` from `reader` and decodes it.
/// Memory use is bounded by the limit even for endless streams.
pub fn read_input_stream<R: Read>(reader: R, limits: &Limits) -> Result<String, DomainError> {
    let mut buf = Vec::new();
    reader
        .take(limits.max_input_bytes.saturating_add(1))
        .read_to_end(&mut buf)
        .map_err(|e| DomainError::io(IoOperation::Read, None, &e))?;
    if buf.len() as u64 > limits.max_input_bytes {
        return Err(DomainError::InputTooLarge {
            size: None,
            max: limits.max_input_bytes,
        });
    }
    decode_input(buf)
}

/// Reads and decodes a file, failing fast (before reading) when its size
/// already exceeds the limit.
pub fn read_input_file(path: &Path, limits: &Limits) -> Result<String, DomainError> {
    let read_err = |e: &io::Error| DomainError::io(IoOperation::Read, Some(path.to_path_buf()), e);
    let meta = fs::metadata(path).map_err(|e| read_err(&e))?;
    if meta.is_dir() {
        return Err(read_err(&io::Error::from(io::ErrorKind::IsADirectory)));
    }
    if meta.is_file() {
        limits.check_size(meta.len())?;
    }
    let file = fs::File::open(path).map_err(|e| read_err(&e))?;
    match read_input_stream(file, limits) {
        Err(DomainError::Io {
            operation,
            kind,
            message,
            ..
        }) => Err(DomainError::Io {
            operation,
            path: Some(path.to_path_buf()),
            kind,
            message,
        }),
        other => other,
    }
}

/// Writes `contents` to `path` without ever leaving a partially written file
/// behind:
///
/// 1. data goes to a temporary file in the same directory and is flushed to disk;
/// 2. the temporary file is renamed over the destination in one step.
///
/// With `overwrite == false` an existing destination is never replaced
/// ([`DomainError::OutputExists`]), and the check is race-free. If any step
/// fails the previous destination contents are untouched and the temporary
/// file is removed.
///
/// Replacing a file swaps in a new inode: a symlink at `path` is replaced
/// rather than followed, and hard links to the old file keep the old data.
pub fn write_output_file(path: &Path, contents: &[u8], overwrite: bool) -> Result<(), DomainError> {
    let write_err =
        |e: &io::Error| DomainError::io(IoOperation::Write, Some(path.to_path_buf()), e);

    let existing = fs::metadata(path).ok();
    if let Some(meta) = &existing {
        if meta.is_dir() {
            return Err(write_err(&io::Error::from(io::ErrorKind::IsADirectory)));
        }
        if !overwrite {
            return Err(DomainError::OutputExists {
                path: path.to_path_buf(),
            });
        }
    }

    let dir = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    let mut builder = tempfile::Builder::new();
    builder.prefix(".jsonfmt-").suffix(".tmp");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Keep the destination's mode; new files get the usual 0666 & !umask
        // instead of tempfile's private 0600.
        let mode = existing
            .as_ref()
            .map_or(0o666, |m| m.permissions().mode() & 0o7777);
        builder.permissions(fs::Permissions::from_mode(mode));
    }
    let mut tmp = builder.tempfile_in(dir).map_err(|e| write_err(&e))?;
    tmp.write_all(contents).map_err(|e| write_err(&e))?;
    tmp.as_file().sync_all().map_err(|e| write_err(&e))?;

    let result = if overwrite {
        tmp.persist(path)
    } else {
        tmp.persist_noclobber(path)
    };
    match result {
        Ok(_) => Ok(()),
        Err(e) if e.error.kind() == io::ErrorKind::AlreadyExists && !overwrite => {
            Err(DomainError::OutputExists {
                path: path.to_path_buf(),
            })
        }
        Err(e) => Err(write_err(&e.error)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decoding_rules() {
        assert_eq!(decode_input(b"{}".to_vec()).unwrap(), "{}");
        assert_eq!(decode_input(b"\xEF\xBB\xBF[1]".to_vec()).unwrap(), "[1]");
        for bad in [
            &b"\xFF\xFE{\x00}\x00"[..],
            b"\xFE\xFF\x00{",
            b"{\x00}",
            b"[\"\xC3\x28\"]",
        ] {
            let err = decode_input(bad.to_vec()).unwrap_err();
            assert!(
                matches!(err, DomainError::InvalidEncoding { .. }),
                "{bad:?}"
            );
            assert_eq!(err.category().exit_code(), 1);
        }
    }

    #[test]
    fn stream_read_failures_are_io_errors() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::from(io::ErrorKind::PermissionDenied))
            }
        }
        let err = read_input_stream(Broken, &Limits::default()).unwrap_err();
        assert!(matches!(
            err,
            DomainError::Io {
                operation: IoOperation::Read,
                path: None,
                kind: io::ErrorKind::PermissionDenied,
                ..
            }
        ));
        assert_eq!(err.to_string(), "could not read: permission denied");
    }

    #[test]
    fn stream_reading_is_bounded() {
        let limits = Limits::new(4, 10).unwrap();
        assert_eq!(read_input_stream(&b"[1]"[..], &limits).unwrap(), "[1]");
        assert_eq!(read_input_stream(&b"1234"[..], &limits).unwrap(), "1234");
        let err = read_input_stream(io::repeat(b' '), &limits).unwrap_err();
        assert_eq!(err, DomainError::InputTooLarge { size: None, max: 4 });
    }

    #[test]
    fn file_reading_errors() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing.json");
        let err = read_input_file(&missing, &Limits::default()).unwrap_err();
        assert!(matches!(
            &err,
            DomainError::Io {
                kind: io::ErrorKind::NotFound,
                path: Some(_),
                ..
            }
        ));
        let err = read_input_file(dir.path(), &Limits::default()).unwrap_err();
        assert!(
            matches!(
                &err,
                DomainError::Io {
                    kind: io::ErrorKind::IsADirectory,
                    ..
                }
            ),
            "{err:?}"
        );

        let big = dir.path().join("big.json");
        fs::write(&big, "[1, 2, 3]").unwrap();
        let err = read_input_file(&big, &Limits::new(4, 10).unwrap()).unwrap_err();
        assert_eq!(
            err,
            DomainError::InputTooLarge {
                size: Some(9),
                max: 4
            }
        );
    }

    #[test]
    fn safe_write_creates_and_refuses_to_clobber() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.json");
        write_output_file(&out, b"first", false).unwrap();
        assert_eq!(fs::read(&out).unwrap(), b"first");

        let err = write_output_file(&out, b"second", false).unwrap_err();
        assert!(matches!(err, DomainError::OutputExists { .. }));
        assert_eq!(
            fs::read(&out).unwrap(),
            b"first",
            "existing data must be intact"
        );

        write_output_file(&out, b"second", true).unwrap();
        assert_eq!(fs::read(&out).unwrap(), b"second");

        // No temporary files are left behind.
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("out.json")]);
    }

    #[test]
    fn failed_write_leaves_previous_file_intact() {
        let dir = tempfile::tempdir().unwrap();
        let err =
            write_output_file(&dir.path().join("no/such/dir/out.json"), b"x", true).unwrap_err();
        assert!(matches!(err, DomainError::Io { .. }));
        let err = write_output_file(dir.path(), b"x", true).unwrap_err();
        assert!(matches!(
            err,
            DomainError::Io {
                kind: io::ErrorKind::IsADirectory,
                ..
            }
        ));
    }

    #[cfg(unix)]
    #[test]
    fn overwrite_keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.json");
        fs::write(&out, "old").unwrap();
        fs::set_permissions(&out, fs::Permissions::from_mode(0o640)).unwrap();
        write_output_file(&out, b"new", true).unwrap();
        assert_eq!(
            fs::metadata(&out).unwrap().permissions().mode() & 0o777,
            0o640
        );
    }
}
