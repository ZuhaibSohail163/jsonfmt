//! Update-check rules (Task 1063, docs/SPEC.md §10, ADR 0012): Semantic
//! Versioning precedence, release channels, reading the GitHub releases list,
//! choosing the right download for an installation, and the instructions
//! shown to the user.
//!
//! This module is pure: it never performs network or file access. Fetching
//! the list is the application port `application::update::ReleaseSource`,
//! implemented in `infrastructure::update`. Everything read from the response
//! is treated as untrusted: URLs must point at this repository's releases,
//! names are restricted to a safe alphabet, and free text loses its control
//! characters (no terminal escape sequences reach the user).
//!
//! Nothing here installs anything. v0.2.0 tells the user what to download and
//! how to install it; automatic installation is deferred (Task 1117).

mod install;
mod report;

pub use install::{
    Arch, AssetKind, Download, InstallFacts, InstallMethod, Installation, Os, Platform, asset_name,
    choose_download, classify_installation, instructions,
};
pub use report::UpdateReport;

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use super::JsonValue;

/// The repository releases come from (`owner/name`, from the Git remote).
pub const REPOSITORY: &str = "ZuhaibSohail163/jsonfmt";
/// The official release source: the GitHub REST API "list releases" endpoint
/// for [`REPOSITORY`]. Ten entries cover the newest stable release and any
/// pre-releases published after it.
pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/ZuhaibSohail163/jsonfmt/releases?per_page=10";
/// The public list of releases, shown when no specific download applies.
pub const RELEASES_PAGE: &str = "https://github.com/ZuhaibSohail163/jsonfmt/releases";
/// Only release pages under this prefix are shown to users.
pub const RELEASE_PAGE_PREFIX: &str = "https://github.com/ZuhaibSohail163/jsonfmt/releases/";
/// Only download links under this prefix are offered.
pub const RELEASE_DOWNLOAD_PREFIX: &str =
    "https://github.com/ZuhaibSohail163/jsonfmt/releases/download/";
/// Responses larger than this are rejected without parsing.
pub const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
/// Release notes longer than this are cut (the release page has the rest).
pub const MAX_NOTES_CHARS: usize = 20_000;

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

impl ReleaseChannel {
    /// `"stable"` or `"prerelease"` (machine-readable output).
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Stable => "stable",
            Self::Prerelease => "prerelease",
        }
    }
}

/// One downloadable file of a release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    /// File name, e.g. `jsonfmt-cli-0.2.0-x86_64-unknown-linux-gnu.tar.gz`.
    /// Only ASCII letters, digits, `.`, `_` and `-`.
    pub name: String,
    /// Size in bytes, as reported by the release source.
    pub size: u64,
    /// Download link, always `RELEASE_DOWNLOAD_PREFIX<tag>/<name>`.
    pub url: String,
    /// SHA-256 (64 lowercase hex digits) computed by GitHub when the file was
    /// uploaded, if the response carries it. It proves integrity of the
    /// download relative to what was uploaded, not who built it.
    pub sha256: Option<String>,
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
    /// Publication date `YYYY-MM-DD`, if given.
    pub published: Option<String>,
    /// Release notes (Markdown source), without control characters and at
    /// most [`MAX_NOTES_CHARS`] characters.
    pub notes: String,
    /// Valid assets; anything not under [`RELEASE_DOWNLOAD_PREFIX`] is dropped.
    pub assets: Vec<ReleaseAsset>,
}

impl Release {
    /// A release with only the fields the version comparison needs (tests,
    /// and sources that know no more).
    pub fn new(version: Version, url: String, prerelease: bool) -> Self {
        Self {
            version,
            url,
            prerelease,
            published: None,
            notes: String::new(),
            assets: Vec::new(),
        }
    }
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

/// Why an update check could not complete. Never fatal: nothing else in the
/// applications depends on it, and the next check may succeed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckError {
    /// The request did not complete within the time limit.
    Timeout,
    /// No connection could be made (offline, DNS failure, refused).
    Offline(String),
    /// The release source refused the request because of its rate limit.
    RateLimited,
    /// TLS failure, unexpected HTTP status, redirect problem.
    Network(String),
    /// The response was not the expected releases list.
    BadResponse(String),
}

impl UpdateCheckError {
    /// Stable machine-readable kind (`timeout`, `offline`, `rate-limited`,
    /// `network`, `bad-response`).
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Timeout => "timeout",
            Self::Offline(_) => "offline",
            Self::RateLimited => "rate-limited",
            Self::Network(_) => "network",
            Self::BadResponse(_) => "bad-response",
        }
    }
}

impl fmt::Display for UpdateCheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timeout => f.write_str("the update check timed out; try again later"),
            Self::Offline(m) => write!(
                f,
                "could not connect to the update server ({m}); check your internet connection"
            ),
            Self::RateLimited => f.write_str(
                "GitHub's request limit for this network was reached; try again in an hour",
            ),
            Self::Network(m) => write!(f, "the update check failed: {m}"),
            Self::BadResponse(m) => write!(f, "the release list could not be read: {m}"),
        }
    }
}

impl std::error::Error for UpdateCheckError {}

/// Removes control characters (keeping newlines and tabs), normalizes line
/// endings and cuts the text at `max` characters. Used for every piece of
/// free text from the release source, so a crafted release note cannot send
/// terminal escape sequences.
pub fn sanitize_text(text: &str, max: usize) -> String {
    let mut out = String::new();
    let mut truncated = false;
    for (count, c) in text
        .replace("\r\n", "\n")
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\n' | '\t'))
        .enumerate()
    {
        if count == max {
            truncated = true;
            break;
        }
        out.push(c);
    }
    if truncated {
        out.push_str("\n… (cut; the release page has the full notes)");
    }
    out.trim().to_string()
}

fn is_safe_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 200
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn parse_asset(a: &JsonValue, tag: &str) -> Option<ReleaseAsset> {
    let name = a["name"].as_str().filter(|n| is_safe_name(n))?;
    let url = a["browser_download_url"].as_str()?;
    if url != format!("{RELEASE_DOWNLOAD_PREFIX}{tag}/{name}") {
        return None;
    }
    let sha256 = a["digest"]
        .as_str()
        .and_then(|d| d.strip_prefix("sha256:"))
        .filter(|h| h.len() == 64 && h.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')))
        .map(str::to_string);
    Some(ReleaseAsset {
        name: name.to_string(),
        size: a["size"].as_u64()?,
        url: url.to_string(),
        sha256,
    })
}

/// Reads a GitHub "list releases" response. Drafts, entries that are not
/// objects, tags that are not SemVer versions, and entries whose page is not
/// under [`RELEASE_PAGE_PREFIX`] are skipped rather than trusted; so are
/// assets with unsafe names or links outside [`RELEASE_DOWNLOAD_PREFIX`].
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
        .filter(|r| r.is_object() && r["draft"] != JsonValue::Bool(true))
        .filter_map(|r| {
            let tag = r["tag_name"].as_str().filter(|t| is_safe_name(t))?;
            let version: Version = tag.parse().ok()?;
            let url = r["html_url"].as_str()?;
            if !url.starts_with(RELEASE_PAGE_PREFIX) || url.chars().any(char::is_control) {
                return None;
            }
            let published = r["published_at"]
                .as_str()
                .and_then(|d| d.get(..10))
                .filter(|d| {
                    d.char_indices().all(|(i, c)| {
                        if i == 4 || i == 7 {
                            c == '-'
                        } else {
                            c.is_ascii_digit()
                        }
                    })
                })
                .map(str::to_string);
            let assets = r["assets"]
                .as_array()
                .map(|list| list.iter().filter_map(|a| parse_asset(a, tag)).collect())
                .unwrap_or_default();
            Some(Release {
                prerelease: r["prerelease"] == JsonValue::Bool(true) || version.is_prerelease(),
                version,
                url: url.to_string(),
                published,
                notes: sanitize_text(r["body"].as_str().unwrap_or(""), MAX_NOTES_CHARS),
                assets,
            })
        })
        .collect())
}

/// The newest release on `channel`, if any.
pub fn newest(channel: ReleaseChannel, releases: &[Release]) -> Option<&Release> {
    releases
        .iter()
        .filter(|r| channel == ReleaseChannel::Prerelease || !r.prerelease)
        .max_by(|a, b| a.version.cmp(&b.version))
}

/// The newest release on `channel`, compared with `current`.
pub fn evaluate(current: &Version, channel: ReleaseChannel, releases: &[Release]) -> UpdateStatus {
    match newest(channel, releases) {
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
        Release::new(
            v(tag),
            format!("{RELEASE_PAGE_PREFIX}tag/{tag}"),
            prerelease || v(tag).is_prerelease(),
        )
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
    fn errors_have_messages_and_kinds() {
        assert_eq!(
            UpdateCheckError::Timeout.to_string(),
            "the update check timed out; try again later"
        );
        let offline = UpdateCheckError::Offline("connection refused".into());
        assert!(offline.to_string().contains("connection refused"));
        assert!(offline.to_string().contains("internet connection"));
        assert!(UpdateCheckError::RateLimited.to_string().contains("limit"));
        assert!(
            UpdateCheckError::BadResponse("x".into())
                .to_string()
                .contains("could not be read")
        );
        let kinds: Vec<&str> = [
            UpdateCheckError::Timeout,
            offline,
            UpdateCheckError::RateLimited,
            UpdateCheckError::Network("tls".into()),
            UpdateCheckError::BadResponse("x".into()),
        ]
        .iter()
        .map(UpdateCheckError::kind)
        .collect();
        assert_eq!(
            kinds,
            [
                "timeout",
                "offline",
                "rate-limited",
                "network",
                "bad-response"
            ]
        );
    }

    #[test]
    fn endpoints_belong_to_the_repository() {
        for url in [
            RELEASES_API_URL,
            RELEASES_PAGE,
            RELEASE_PAGE_PREFIX,
            RELEASE_DOWNLOAD_PREFIX,
        ] {
            assert!(url.starts_with("https://"), "{url}");
            assert!(url.contains(REPOSITORY), "{url}");
        }
        assert!(RELEASES_API_URL.starts_with("https://api.github.com/repos/"));
    }

    const SHA: &str = "8e6ce79731a34f5d492501d06c49c28de1ab58fb53526d8ca24bc3e5d6c973cb";

    #[test]
    fn notes_assets_and_dates_are_read_and_checked() {
        let d = RELEASE_DOWNLOAD_PREFIX;
        let body = format!(
            r#"[{{"tag_name":"v0.3.0","html_url":"{p}tag/v0.3.0","prerelease":false,"draft":false,
               "published_at":"2027-01-15T10:00:00Z",
               "body":"Fixes\r\n- \u001b[31mred\u001b[0m text\u0007",
               "assets":[
                 {{"name":"jsonfmt-cli-0.3.0-x86_64-unknown-linux-gnu.tar.gz","size":12,"digest":"sha256:{SHA}",
                   "browser_download_url":"{d}v0.3.0/jsonfmt-cli-0.3.0-x86_64-unknown-linux-gnu.tar.gz"}},
                 {{"name":"no-digest.zip","size":5,"digest":"md5:abc","browser_download_url":"{d}v0.3.0/no-digest.zip"}},
                 {{"name":"foreign.zip","size":5,"browser_download_url":"https://evil.example/foreign.zip"}},
                 {{"name":"other-tag.zip","size":5,"browser_download_url":"{d}v9.0.0/other-tag.zip"}},
                 {{"name":"../escape.zip","size":5,"browser_download_url":"{d}v0.3.0/../escape.zip"}},
                 {{"name":"nosize.zip","browser_download_url":"{d}v0.3.0/nosize.zip"}}
               ]}},
              "not an object", 7]"#,
            p = RELEASE_PAGE_PREFIX
        );
        let releases = parse_github_releases(&body).unwrap();
        assert_eq!(releases.len(), 1);
        let r = &releases[0];
        assert_eq!(r.published.as_deref(), Some("2027-01-15"));
        assert_eq!(
            r.notes, "Fixes\n- [31mred[0m text",
            "control characters removed"
        );
        let names: Vec<&str> = r.assets.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "jsonfmt-cli-0.3.0-x86_64-unknown-linux-gnu.tar.gz",
                "no-digest.zip"
            ]
        );
        assert_eq!(r.assets[0].sha256.as_deref(), Some(SHA));
        assert_eq!(r.assets[0].size, 12);
        assert_eq!(r.assets[1].sha256, None, "only sha256 digests are used");
    }

    #[test]
    fn long_notes_are_cut_and_bad_dates_ignored() {
        let long = "x".repeat(MAX_NOTES_CHARS + 50);
        let cut = sanitize_text(&long, MAX_NOTES_CHARS);
        assert!(cut.starts_with(&"x".repeat(MAX_NOTES_CHARS)));
        assert!(cut.ends_with("the release page has the full notes)"));
        assert_eq!(sanitize_text("  a\tb\n", 100), "a\tb");
        let body = format!(
            r#"[{{"tag_name":"v1.0.0","html_url":"{p}tag/v1.0.0","published_at":"tomorrow-ish"}},
               {{"tag_name":"v1.0.0\u001b","html_url":"{p}tag/x"}}]"#,
            p = RELEASE_PAGE_PREFIX
        );
        let releases = parse_github_releases(&body).unwrap();
        assert_eq!(releases.len(), 1, "unsafe tag skipped");
        assert_eq!(releases[0].published, None);
        assert!(releases[0].assets.is_empty() && releases[0].notes.is_empty());
    }
}
