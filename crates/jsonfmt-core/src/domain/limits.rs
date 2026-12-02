//! Resource limits applied identically by the GUI and the CLI (Task 1070).

use super::errors::DomainError;

/// Bounds on the work a single command may perform. The defaults are used by
/// both front ends; see docs/SPEC.md §7 for the rationale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Maximum input size in bytes (after decoding, before parsing).
    pub max_input_bytes: u64,
    /// Maximum nesting depth of arrays and objects. Must not exceed
    /// [`Limits::MAX_SUPPORTED_DEPTH`].
    pub max_depth: usize,
}

impl Limits {
    /// 64 MiB. Comfortably above the 50 MB benchmark fixture (Task 1076).
    pub const DEFAULT_MAX_INPUT_BYTES: u64 = 64 * 1024 * 1024;
    /// Default nesting limit.
    pub const DEFAULT_MAX_DEPTH: usize = 100;
    /// serde_json's own recursion guard rejects the 128th nested level; staying
    /// below it guarantees our documented error is the one users see.
    pub const MAX_SUPPORTED_DEPTH: usize = 127;

    /// Validated custom limits.
    ///
    /// # Errors
    ///
    /// [`DomainError::InvalidOption`] when `max_input_bytes` is 0 or `max_depth` is
    /// outside `1..=MAX_SUPPORTED_DEPTH`.
    pub fn new(max_input_bytes: u64, max_depth: usize) -> Result<Self, DomainError> {
        if max_input_bytes == 0 {
            return Err(DomainError::InvalidOption {
                option: "max-input-bytes".into(),
                value: "0".into(),
                reason: "must be at least 1".into(),
            });
        }
        if max_depth == 0 || max_depth > Self::MAX_SUPPORTED_DEPTH {
            return Err(DomainError::InvalidOption {
                option: "max-depth".into(),
                value: max_depth.to_string(),
                reason: format!("must be between 1 and {}", Self::MAX_SUPPORTED_DEPTH),
            });
        }
        Ok(Self {
            max_input_bytes,
            max_depth,
        })
    }

    /// Returns an error when `size` bytes exceeds the input limit.
    pub fn check_size(&self, size: u64) -> Result<(), DomainError> {
        if size > self.max_input_bytes {
            Err(DomainError::InputTooLarge {
                size: Some(size),
                max: self.max_input_bytes,
            })
        } else {
            Ok(())
        }
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_input_bytes: Self::DEFAULT_MAX_INPUT_BYTES,
            max_depth: Self::DEFAULT_MAX_DEPTH,
        }
    }
}
