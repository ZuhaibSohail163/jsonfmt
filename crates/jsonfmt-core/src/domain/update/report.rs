//! The complete result of one update check, as both front ends present it.

use super::install::releases_page;
use super::{
    Download, Installation, Platform, Release, ReleaseChannel, TerminalUpdate, UpdateStatus,
    Version, choose_download, evaluate, instructions, newest, terminal_update,
};
use crate::domain::{JsonValue, human_bytes};

/// Everything the user needs to decide about an update. Building it is pure;
/// the release list comes from the release source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateReport {
    /// The running version.
    pub current: Version,
    /// The channel that was checked.
    pub channel: ReleaseChannel,
    /// Available / up to date / no releases.
    pub status: UpdateStatus,
    /// The newest release on the channel, also when it is not newer.
    pub latest: Option<Release>,
    /// How the running copy was installed.
    pub installation: Installation,
    /// The platform of the running build, if jsonfmt has release builds for
    /// its OS and CPU family at all.
    pub platform: Option<Platform>,
    /// What to download; only when an update is available.
    pub download: Option<Download>,
    /// Manual update steps; empty unless an update is available.
    pub steps: Vec<String>,
}

impl UpdateReport {
    /// Compares `current` with `releases` and plans the manual update.
    pub fn build(
        current: Version,
        channel: ReleaseChannel,
        releases: &[Release],
        installation: Installation,
        platform: Option<Platform>,
    ) -> Self {
        let status = evaluate(&current, channel, releases);
        let latest = newest(channel, releases).cloned();
        let (download, steps) = match &status {
            UpdateStatus::Available(release) => {
                let d = choose_download(release, platform, installation.method);
                let s = instructions(release, &installation, &d);
                (Some(d), s)
            }
            _ => (None, Vec::new()),
        };
        Self {
            current,
            channel,
            status,
            latest,
            installation,
            platform,
            download,
            steps,
        }
    }

    /// True when a newer release exists on the channel.
    pub fn update_available(&self) -> bool {
        matches!(self.status, UpdateStatus::Available(_))
    }

    /// The release the user should update to, if any.
    pub fn available(&self) -> Option<&Release> {
        match &self.status {
            UpdateStatus::Available(r) => Some(r),
            _ => None,
        }
    }

    /// One-sentence result.
    pub fn headline(&self) -> String {
        let channel = match self.channel {
            ReleaseChannel::Stable => "",
            ReleaseChannel::Prerelease => " (including pre-releases)",
        };
        match &self.status {
            UpdateStatus::Available(r) => format!(
                "Version {} is available{channel}; you have {}.",
                r.version, self.current
            ),
            UpdateStatus::UpToDate => {
                format!("SyntaxDesk {} is up to date{channel}.", self.current)
            }
            UpdateStatus::NoReleases => format!(
                "No release has been published yet{channel}. See {}",
                releases_page()
            ),
        }
    }

    /// The download line: file name and size, or what to do instead.
    pub fn download_summary(&self) -> Option<String> {
        Some(match self.download.as_ref()? {
            Download::Asset(a) => format!("{} ({})", a.name, human_bytes(a.size)),
            Download::NotPublished { expected: Some(n) } => {
                format!("{n} is not part of this release")
            }
            Download::NotPublished { expected: None } => {
                "no release build for this system".to_string()
            }
            Download::PackageManager { command } => format!("use the package manager: {command}"),
            Download::ReleasePage => "see the release page".to_string(),
        })
    }

    /// How to update from a terminal; only when an update is available. Not part of
    /// [`Self::to_json`] (the CLI's output contract is unchanged).
    pub fn terminal_update(&self) -> Option<TerminalUpdate> {
        Some(terminal_update(
            self.available()?,
            &self.installation,
            self.download.as_ref()?,
        ))
    }

    /// Machine-readable form for `jsonfmt update --json` (documented in
    /// docs/CLI.md; field names are a contract).
    pub fn to_json(&self) -> String {
        let release = |r: &Release| {
            serde_json::json!({
                "version": r.version.to_string(),
                "prerelease": r.prerelease,
                "published": r.published,
                "url": r.url,
                "notes": r.notes,
            })
        };
        let download = self.download.as_ref().map(|d| match d {
            Download::Asset(a) => serde_json::json!({
                "kind": "asset",
                "name": a.name,
                "url": a.url,
                "size": a.size,
                "sha256": a.sha256,
            }),
            Download::NotPublished { expected } => {
                serde_json::json!({"kind": "missing", "expected": expected})
            }
            Download::PackageManager { command } => {
                serde_json::json!({"kind": "package-manager", "command": command})
            }
            Download::ReleasePage => {
                serde_json::json!({"kind": "release-page", "url": self.available().map(|r| r.url.clone())})
            }
        });
        let status = match self.status {
            UpdateStatus::Available(_) => "update-available",
            UpdateStatus::UpToDate => "up-to-date",
            UpdateStatus::NoReleases => "no-releases",
        };
        let value: JsonValue = serde_json::json!({
            "current": self.current.to_string(),
            "channel": self.channel.as_str(),
            "status": status,
            "update_available": self.update_available(),
            "latest": self.latest.as_ref().map(release),
            "installation": {
                "method": self.installation.method.id(),
                "path": self.installation.exe,
                "target": self.platform.map(Platform::target_triple),
            },
            "download": download,
            "steps": self.steps,
        });
        serde_json::to_string_pretty(&value).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::update::{
        InstallMethod, RELEASE_DOWNLOAD_PREFIX, RELEASE_PAGE_PREFIX, ReleaseAsset,
    };

    fn v(s: &str) -> Version {
        s.parse().unwrap()
    }

    fn release(tag: &str, pre: bool) -> Release {
        let mut r = Release::new(v(tag), format!("{RELEASE_PAGE_PREFIX}tag/v{tag}"), pre);
        r.notes = format!("Notes for {tag}");
        r.assets = vec![ReleaseAsset {
            name: format!("jsonfmt-cli-{tag}-linux-x64.tar.gz"),
            size: 2048,
            url: format!("{RELEASE_DOWNLOAD_PREFIX}v{tag}/jsonfmt-cli-{tag}-linux-x64.tar.gz"),
            sha256: None,
        }];
        r
    }

    fn cli() -> Installation {
        Installation {
            method: InstallMethod::CliArchive,
            exe: "/home/a/bin/jsonfmt".into(),
        }
    }

    #[test]
    fn available_update_has_a_download_and_steps() {
        let r = UpdateReport::build(
            v("0.2.0"),
            ReleaseChannel::Stable,
            &[release("0.2.0", false), release("0.3.0", false)],
            cli(),
            Platform::from_consts("linux", "x86_64"),
        );
        assert!(r.update_available());
        assert_eq!(r.available().unwrap().version, v("0.3.0"));
        assert_eq!(r.headline(), "Version 0.3.0 is available; you have 0.2.0.");
        assert_eq!(
            r.download_summary().as_deref(),
            Some("jsonfmt-cli-0.3.0-linux-x64.tar.gz (2.0 KiB)")
        );
        assert!(!r.steps.is_empty());
        let json: JsonValue = serde_json::from_str(&r.to_json()).unwrap();
        assert_eq!(json["status"], "update-available");
        assert_eq!(json["update_available"], true);
        assert_eq!(json["latest"]["version"], "0.3.0");
        assert_eq!(json["latest"]["notes"], "Notes for 0.3.0");
        assert_eq!(json["installation"]["method"], "cli-archive");
        assert_eq!(json["installation"]["target"], "x86_64-unknown-linux-gnu");
        assert_eq!(json["download"]["kind"], "asset");
        assert_eq!(json["download"]["size"], 2048);
    }

    #[test]
    fn up_to_date_and_no_releases_have_no_download() {
        let up = UpdateReport::build(
            v("0.3.0"),
            ReleaseChannel::Stable,
            &[release("0.3.0", false), release("0.4.0-rc.1", true)],
            cli(),
            None,
        );
        assert!(!up.update_available() && up.download.is_none() && up.steps.is_empty());
        assert_eq!(up.headline(), "SyntaxDesk 0.3.0 is up to date.");
        assert_eq!(up.latest.as_ref().unwrap().version, v("0.3.0"));
        let json: JsonValue = serde_json::from_str(&up.to_json()).unwrap();
        assert_eq!(json["status"], "up-to-date");
        assert_eq!(json["download"], JsonValue::Null);

        let pre = UpdateReport::build(
            v("0.3.0"),
            ReleaseChannel::Prerelease,
            &[release("0.4.0-rc.1", true)],
            cli(),
            None,
        );
        assert!(pre.headline().contains("including pre-releases"));
        assert_eq!(
            pre.download_summary().as_deref(),
            Some("no release build for this system")
        );

        let none = UpdateReport::build(v("0.2.0"), ReleaseChannel::Stable, &[], cli(), None);
        assert!(
            none.headline()
                .starts_with("No release has been published yet.")
        );
        let json: JsonValue = serde_json::from_str(&none.to_json()).unwrap();
        assert_eq!(json["status"], "no-releases");
        assert_eq!(json["latest"], JsonValue::Null);
        assert_eq!(json["channel"], "stable");
    }
}
