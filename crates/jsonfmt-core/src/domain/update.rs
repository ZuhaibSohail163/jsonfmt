//! Update-check rules (Task 1063): Semantic Versioning precedence, release
//! channels, and reading the GitHub releases list. Rules are specified in
//! docs/SPEC.md §10.
//!
//! This module is pure: it never performs network access. Fetching the list
//! is an application port (`application::update::ReleaseSource`) with no
//! production implementation. Update checking is deferred to v0.3.0 (decision
//! D18); this module is groundwork that v0.2.0 does not use.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use super::JsonValue;

/// The official release source: the project's GitHub releases.
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/ZuhaibSohail163/jsonfmt/releases?per_page=20";
/// Only release pages under this prefix are shown to users.
pub const RELEASE_PAGE_PREFIX: &str = "https://github.com/ZuhaibSohail163/jsonfmt/releases/";
/// Responses larger than this are rejected without parsing.
pub const MAX_RESPONSE_BYTES: usize = 1024 * 1024;

/// A Semantic Versioning 2.0.0 version (`1.2.3`, `1.2.3-rc.1`; a leading `v`
/// is accepted; build metadata after `+` is ignored, as SemVer requires).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// Major version.
    pub major: u64,
    /// Minor version.
    pub minor: u64,
    /// Patch version.
    pub patch: u64,
    pre: Vec<Identifier>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Identifier {
    Numeric(u64),
    Alphanumeric(String),
}

impl Version {
    /// A release version `major.minor.patch`.
    pub const fn from_parts(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
            pre: Vec::new(),
        }
    }

    /// True for pre-release versions (`1.0.0-rc.1`).
    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl FromStr for Version {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, String> {
        let text = s.trim().strip_prefix('v').unwrap_or(s.trim());
        let text = text.split_once('+').map_or(text, |(v, _build)| v);
        let (core, pre) = match text.split_once('-') {
            Some((c, p)) => (c, Some(p)),
            None => (text, None),
        };
        let numbers: Vec<&str> = core.split('.').collect();
        let [major, minor, patch] = numbers.as_slice() else {
            return Err(format!("\"{s}\" is not MAJOR.MINOR.PATCH"));
        };
        let number = |part: &str| -> Result<u64, String> {
            if part.is_empty() || (part.len() > 1 && part.starts_with('0')) {
                return Err(format!("invalid version number \"{part}\" in \"{s}\""));
            }
            part.parse::<u64>()
                .map_err(|_| format!("invalid version number \"{part}\" in \"{s}\""))
        };
        let pre = match pre {
            None => Vec::new(),
            Some(p) => p
                .split('.')
                .map(|id| {
                    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                        Err(format!(
                            "invalid pre-release identifier \"{id}\" in \"{s}\""
                        ))
                    } else if id.chars().all(|c| c.is_ascii_digit()) {
                        number(id).map(Identifier::Numeric)
                    } else {
                        Ok(Identifier::Alphanumeric(id.to_string()))
                    }
                })
                .collect::<Result<_, _>>()?,
        };
        Ok(Self {
            major: number(major)?,
            minor: number(minor)?,
            patch: number(patch)?,
            pre,
        })
    }
}

impl Ord for Version {
    /// SemVer 2.0.0 §11 precedence.
    fn cmp(&self, other: &Self) -> Ordering {
        (self.major, self.minor, self.patch)
            .cmp(&(other.major, other.minor, other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => {
                    for (a, b) in self.pre.iter().zip(&other.pre) {
                        let ord = match (a, b) {
                            (Identifier::Numeric(x), Identifier::Numeric(y)) => x.cmp(y),
                            (Identifier::Numeric(_), Identifier::Alphanumeric(_)) => Ordering::Less,
                            (Identifier::Alphanumeric(_), Identifier::Numeric(_)) => {
                                Ordering::Greater
                            }
                            (Identifier::Alphanumeric(x), Identifier::Alphanumeric(y)) => x.cmp(y),
                        };
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                    self.pre.len().cmp(&other.pre.len())
                }
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        for (i, id) in self.pre.iter().enumerate() {
            f.write_str(if i == 0 { "-" } else { "." })?;
            match id {
                Identifier::Numeric(n) => write!(f, "{n}")?,
                Identifier::Alphanumeric(s) => f.write_str(s)?,
            }
        }
        Ok(())
    }
}

/// Which releases count as updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ReleaseChannel {
    /// Only final releases (not marked pre-release, no `-` suffix). Default.
    #[default]
    Stable,
    /// Final releases and pre-releases (`-rc.1`, `-beta.2`, …).
    Prerelease,
}

/// One published release from the release source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    /// Parsed from the tag (`v0.2.0` → `0.2.0`).
    pub version: Version,
    /// The release page, always under [`RELEASE_PAGE_PREFIX`].
    pub url: String,
    /// Marked as a pre-release by the source, or a pre-release version.
    pub prerelease: bool,
}

/// Result of comparing the running version with the published releases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    /// A newer release exists on the selected channel.
    Available(Release),
    /// The running version is the newest on the channel.
    UpToDate,
    /// The source lists no release on the channel (for example, before the
    /// first public release).
    NoReleases,
}

/// Why an update check could not complete. Never fatal: the GUI reports it
/// quietly and the next check may succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckError {
    /// The request did not complete within the time limit.
    Timeout,
    /// No connection, DNS failure, TLS failure, HTTP error status.
    Network(String),
    /// The response was not the expected releases list.
    BadResponse(String),
    /// No release source is configured in this build.
    Unavailable,
}

impl fmt::Display for UpdateCheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timeout => f.write_str("the update check timed out"),
            Self::Network(m) => write!(f, "the update check failed: {m}"),
            Self::BadResponse(m) => write!(f, "the release list could not be read: {m}"),
            Self::Unavailable => f.write_str("update checking is not available in this build"),
        }
    }
}

/// Reads a GitHub "list releases" response. Drafts, tags that are not SemVer
/// versions, and entries whose page is not under [`RELEASE_PAGE_PREFIX`] are
/// skipped rather than trusted.
///
/// # Errors
///
/// [`UpdateCheckError::BadResponse`] when the body is too large, not JSON, or
/// not an array.
pub fn parse_github_releases(body: &str) -> Result<Vec<Release>, UpdateCheckError> {
    if body.len() > MAX_RESPONSE_BYTES {
        return Err(UpdateCheckError::BadResponse(
            "the response is too large".into(),
        ));
    }
    let value: JsonValue = serde_json::from_str(body)
        .map_err(|_| UpdateCheckError::BadResponse("the response is not JSON".into()))?;
    let items = value
        .as_array()
        .ok_or_else(|| UpdateCheckError::BadResponse("expected a list of releases".into()))?;
    Ok(items
        .iter()
        .filter(|r| r["draft"] != JsonValue::Bool(true))
        .filter_map(|r| {
            let version: Version = r["tag_name"].as_str()?.parse().ok()?;
            let url = r["html_url"].as_str()?;
            if !url.starts_with(RELEASE_PAGE_PREFIX) || url.chars().any(char::is_control) {
                return None;
            }
            Some(Release {
                prerelease: r["prerelease"] == JsonValue::Bool(true) || version.is_prerelease(),
                version,
                url: url.to_string(),
            })
        })
        .collect())
}

/// The newest release on `channel`, compared with `current`.
pub fn evaluate(current: &Version, channel: ReleaseChannel, releases: &[Release]) -> UpdateStatus {
    let newest = releases
        .iter()
        .filter(|r| channel == ReleaseChannel::Prerelease || !r.prerelease)
        .max_by(|a, b| a.version.cmp(&b.version));
    match newest {
        None => UpdateStatus::NoReleases,
        Some(r) if r.version > *current => UpdateStatus::Available(r.clone()),
        Some(_) => UpdateStatus::UpToDate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &str) -> Version {
        s.parse().unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn semver_precedence_follows_the_specification() {
        // The example chain of SemVer 2.0.0 §11.
        let chain = [
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
            "1.0.1",
            "1.1.0",
            "2.0.0",
        ];
        for pair in chain.windows(2) {
            assert!(v(pair[0]) < v(pair[1]), "{} < {}", pair[0], pair[1]);
        }
        assert_eq!(v("v0.2.0"), v("0.2.0"));
        assert_eq!(v("1.0.0+build.5").cmp(&v("1.0.0")), Ordering::Equal);
        assert_eq!(
            v("0.10.0").cmp(&v("0.9.9")),
            Ordering::Greater,
            "numeric, not text"
        );
        assert_eq!(v("1.2.3-rc.1").to_string(), "1.2.3-rc.1");
        assert!(v("1.0.0-0").is_prerelease() && !v("1.0.0").is_prerelease());
    }

    #[test]
    fn invalid_versions_are_rejected() {
        for bad in [
            "",
            "1",
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.2.x",
            "1.2.3-",
            "1.2.3-a..b",
            "1.2.3-01",
            "nightly",
        ] {
            assert!(bad.parse::<Version>().is_err(), "{bad:?}");
        }
    }

    fn release(tag: &str, prerelease: bool) -> Release {
        Release {
            version: v(tag),
            url: format!("{RELEASE_PAGE_PREFIX}tag/{tag}"),
            prerelease: prerelease || v(tag).is_prerelease(),
        }
    }

    #[test]
    fn channels_decide_which_releases_count() {
        let current = v("0.2.0");
        let releases = [
            release("0.1.0", false),
            release("0.2.0", false),
            release("0.3.0-rc.1", true),
        ];
        assert_eq!(
            evaluate(&current, ReleaseChannel::Stable, &releases),
            UpdateStatus::UpToDate
        );
        assert_eq!(
            evaluate(&current, ReleaseChannel::Prerelease, &releases),
            UpdateStatus::Available(release("0.3.0-rc.1", true))
        );
        assert_eq!(
            evaluate(&current, ReleaseChannel::Stable, &[]),
            UpdateStatus::NoReleases
        );
        assert_eq!(
            evaluate(
                &current,
                ReleaseChannel::Stable,
                &[release("0.3.0-rc.1", true)]
            ),
            UpdateStatus::NoReleases
        );
        // A pre-release user moves to the final release once it exists.
        let rc = v("0.3.0-rc.1");
        assert_eq!(
            evaluate(&rc, ReleaseChannel::Stable, &[release("0.3.0", false)]),
            UpdateStatus::Available(release("0.3.0", false))
        );
        // Releases flagged pre-release by the source count as pre-releases
        // even with a plain version number.
        assert_eq!(
            evaluate(&current, ReleaseChannel::Stable, &[release("0.4.0", true)]),
            UpdateStatus::NoReleases
        );
    }

    #[test]
    fn github_responses_are_read_defensively() {
        let body = format!(
            r#"[
              {{"tag_name":"v0.3.0","html_url":"{p}tag/v0.3.0","prerelease":false,"draft":false}},
              {{"tag_name":"v0.4.0-beta.1","html_url":"{p}tag/v0.4.0-beta.1","prerelease":true,"draft":false}},
              {{"tag_name":"v9.9.9","html_url":"{p}tag/v9.9.9","prerelease":false,"draft":true}},
              {{"tag_name":"nightly","html_url":"{p}tag/nightly","prerelease":false}},
              {{"tag_name":"v5.0.0","html_url":"https://evil.example/releases/v5","prerelease":false}},
              {{"tag_name":"v6.0.0"}}
            ]"#,
            p = RELEASE_PAGE_PREFIX
        );
        let releases = parse_github_releases(&body).unwrap();
        let tags: Vec<String> = releases.iter().map(|r| r.version.to_string()).collect();
        assert_eq!(
            tags,
            ["0.3.0", "0.4.0-beta.1"],
            "drafts, bad tags and foreign URLs skipped"
        );
        assert!(releases[1].prerelease);
        assert_eq!(parse_github_releases("[]").unwrap(), Vec::new());
        for bad in ["", "{\"message\":\"Not Found\"}", "<html>"] {
            assert!(
                matches!(
                    parse_github_releases(bad),
                    Err(UpdateCheckError::BadResponse(_))
                ),
                "{bad}"
            );
        }
        let huge = format!("[{}]", "0,".repeat(MAX_RESPONSE_BYTES));
        assert!(matches!(
            parse_github_releases(&huge),
            Err(UpdateCheckError::BadResponse(_))
        ));
    }

    #[test]
    fn errors_have_messages() {
        assert_eq!(
            UpdateCheckError::Timeout.to_string(),
            "the update check timed out"
        );
        assert!(
            UpdateCheckError::Network("offline".into())
                .to_string()
                .ends_with("offline")
        );
        assert!(
            UpdateCheckError::Unavailable
                .to_string()
                .contains("not available")
        );
        assert!(
            UpdateCheckError::BadResponse("x".into())
                .to_string()
                .contains("could not be read")
        );
        assert!(
            RELEASES_API_URL.starts_with("https://api.github.com/repos/ZuhaibSohail163/jsonfmt/")
        );
    }
}
