//! Update checking use case (Task 1063, docs/SPEC.md §10).
//!
//! [`ReleaseSource`] is the port to the network. It receives no document
//! content and no user data: only the time limit. [`UpdateChecker`] combines a
//! source with the pure rules in `domain::update`. This build has **no
//! production `ReleaseSource`**, so the shipped applications never contact
//! the network. Update checking is deferred to v0.3.0 (decision D18); neither
//! application uses this module in v0.2.0.

use std::time::Duration;

use crate::domain::update::{
    ReleaseChannel, UpdateCheckError, UpdateStatus, Version, evaluate, parse_github_releases,
};

/// Time limit for one check, connection included.
pub const UPDATE_CHECK_TIMEOUT: Duration = Duration::from_secs(10);

/// Fetches the official releases list (the body of a GitHub "list releases"
/// response). Implementations must enforce `timeout`, send no document
/// content or identifying data, and never panic.
pub trait ReleaseSource: Send + Sync {
    /// The raw response body.
    ///
    /// # Errors
    ///
    /// [`UpdateCheckError::Timeout`] or [`UpdateCheckError::Network`].
    fn fetch(&self, timeout: Duration) -> Result<String, UpdateCheckError>;
}

/// Compares the running version with the releases from a [`ReleaseSource`].
pub struct UpdateChecker {
    source: Box<dyn ReleaseSource>,
    current: Version,
    channel: ReleaseChannel,
}

impl std::fmt::Debug for UpdateChecker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateChecker")
            .field("current", &self.current)
            .field("channel", &self.channel)
            .finish_non_exhaustive()
    }
}

impl UpdateChecker {
    /// A checker for the running `current` version on `channel`.
    pub fn new(source: Box<dyn ReleaseSource>, current: Version, channel: ReleaseChannel) -> Self {
        Self {
            source,
            current,
            channel,
        }
    }

    /// Runs one check. Blocking: call it from a worker thread.
    ///
    /// # Errors
    ///
    /// The source's error, or [`UpdateCheckError::BadResponse`].
    pub fn check(&self) -> Result<UpdateStatus, UpdateCheckError> {
        let body = self.source.fetch(UPDATE_CHECK_TIMEOUT)?;
        let releases = parse_github_releases(&body)?;
        Ok(evaluate(&self.current, self.channel, &releases))
    }
}

/// The version of this build (`CARGO_PKG_VERSION` of jsonfmt-core, which
/// the workspace shares with both applications).
pub fn running_version() -> Version {
    env!("CARGO_PKG_VERSION")
        .parse()
        .unwrap_or_else(|_| Version::from_parts(0, 0, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// Records the timeout it was given and returns a canned answer.
    struct FakeSource {
        answer: Result<String, UpdateCheckError>,
        seen: Mutex<Option<Duration>>,
    }

    impl ReleaseSource for FakeSource {
        fn fetch(&self, timeout: Duration) -> Result<String, UpdateCheckError> {
            *self.seen.lock().unwrap() = Some(timeout);
            self.answer.clone()
        }
    }

    fn checker(
        answer: Result<String, UpdateCheckError>,
        current: &str,
        channel: ReleaseChannel,
    ) -> UpdateChecker {
        UpdateChecker::new(
            Box::new(FakeSource {
                answer,
                seen: Mutex::new(None),
            }),
            current.parse().unwrap(),
            channel,
        )
    }

    fn body(tags: &[(&str, bool)]) -> String {
        let items: Vec<String> = tags
            .iter()
            .map(|(t, pre)| {
                format!(
                    r#"{{"tag_name":"{t}","html_url":"{}tag/{t}","prerelease":{pre},"draft":false}}"#,
                    crate::domain::update::RELEASE_PAGE_PREFIX
                )
            })
            .collect();
        format!("[{}]", items.join(","))
    }

    #[test]
    fn reports_available_up_to_date_and_no_releases() {
        let newer = checker(
            Ok(body(&[("v0.3.0", false)])),
            "0.2.0",
            ReleaseChannel::Stable,
        );
        match newer.check().unwrap() {
            UpdateStatus::Available(r) => assert_eq!(r.version.to_string(), "0.3.0"),
            other => panic!("{other:?}"),
        }
        let same = checker(
            Ok(body(&[("v0.2.0", false)])),
            "0.2.0",
            ReleaseChannel::Stable,
        );
        assert_eq!(same.check().unwrap(), UpdateStatus::UpToDate);
        let none = checker(Ok("[]".into()), "0.2.0", ReleaseChannel::Stable);
        assert_eq!(none.check().unwrap(), UpdateStatus::NoReleases);
    }

    #[test]
    fn failures_are_errors_never_panics_and_the_timeout_is_enforced_by_contract() {
        for err in [
            UpdateCheckError::Timeout,
            UpdateCheckError::Network("dns".into()),
            UpdateCheckError::Unavailable,
        ] {
            assert_eq!(
                checker(Err(err.clone()), "0.2.0", ReleaseChannel::Stable).check(),
                Err(err)
            );
        }
        let bad = checker(
            Ok("<html>rate limited</html>".into()),
            "0.2.0",
            ReleaseChannel::Stable,
        );
        assert!(matches!(bad.check(), Err(UpdateCheckError::BadResponse(_))));

        let source = FakeSource {
            answer: Ok("[]".into()),
            seen: Mutex::new(None),
        };
        source.fetch(UPDATE_CHECK_TIMEOUT).unwrap();
        assert_eq!(*source.seen.lock().unwrap(), Some(Duration::from_secs(10)));
    }

    #[test]
    fn running_version_is_the_workspace_version() {
        assert_eq!(running_version().to_string(), env!("CARGO_PKG_VERSION"));
    }
}
