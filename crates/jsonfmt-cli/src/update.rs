//! `jsonfmt update` (Task 1063, docs/CLI.md §2.7): the only command that
//! uses the network. It asks GitHub for the release list, compares versions
//! and prints what to download and how to install it. It never downloads,
//! replaces or runs anything (ADR 0012).

use jsonfmt_core::domain::update::{ReleaseChannel, UpdateReport};
use jsonfmt_core::infrastructure::update::{current_platform, detect_installation};

use crate::args::UpdateArgs;
use crate::failure::Failure;
use crate::io::Streams;

/// Runs the update check and prints the result. Exit status 0 when the check
/// completed (whether or not an update exists), 3 when it failed.
pub(crate) fn run(args: &UpdateArgs, streams: &mut Streams<'_>) -> u8 {
    let channel = if args.pre {
        ReleaseChannel::Prerelease
    } else {
        ReleaseChannel::Stable
    };
    let checker = jsonfmt_core::update_checker(channel);
    match checker.report(detect_installation(), current_platform()) {
        Ok(report) => {
            let text = if args.json {
                report.to_json()
            } else {
                render(&report, args.check)
            };
            match writeln!(streams.stdout, "{text}") {
                Ok(()) => 0,
                Err(_) => 3,
            }
        }
        Err(e) => {
            let f = Failure::Update(e.to_string());
            f.report(streams.stderr);
            f.exit_code()
        }
    }
}

/// Human-readable report. `check_only` leaves out notes and steps.
fn render(report: &UpdateReport, check_only: bool) -> String {
    let mut out = Vec::new();
    let installed = &report.installation;
    let place = if installed.exe.is_empty() {
        String::new()
    } else {
        format!(", {}", installed.exe)
    };
    out.push(format!(
        "Installed: {} ({}{place})",
        report.current,
        installed.method.label()
    ));
    if let Some(latest) = &report.latest {
        let date = latest
            .published
            .as_deref()
            .map(|d| format!(", published {d}"))
            .unwrap_or_default();
        out.push(format!("Latest:    {}{date}", latest.version));
    }
    out.push(report.headline());
    let Some(release) = report.available() else {
        return out.join("\n");
    };
    out.push(format!("Release page: {}", release.url));
    if check_only {
        out.push("Run `jsonfmt update` for the release notes and update steps.".into());
        return out.join("\n");
    }
    if !release.notes.is_empty() {
        out.push(String::new());
        out.push("Release notes:".into());
        out.extend(release.notes.lines().map(|l| format!("  {l}")));
    }
    out.push(String::new());
    if let Some(download) = report.download_summary() {
        out.push(format!("Download: {download}"));
    }
    out.push("How to update:".into());
    out.extend(
        report
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| format!("  {}. {s}", i + 1)),
    );
    out.push(String::new());
    out.push("Nothing was downloaded or installed.".into());
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonfmt_core::domain::update::{
        InstallMethod, Installation, Platform, RELEASE_DOWNLOAD_PREFIX, RELEASE_PAGE_PREFIX,
        Release, ReleaseAsset,
    };

    fn report(current: &str, tags: &[&str]) -> UpdateReport {
        let releases: Vec<Release> = tags
            .iter()
            .map(|t| {
                let mut r = Release::new(
                    t.parse().unwrap(),
                    format!("{RELEASE_PAGE_PREFIX}tag/v{t}"),
                    false,
                );
                r.published = Some("2027-01-15".into());
                r.notes = "### Fixed\n- a bug".into();
                let name = format!("jsonfmt-cli-{t}-x86_64-unknown-linux-gnu.tar.gz");
                r.assets = vec![ReleaseAsset {
                    url: format!("{RELEASE_DOWNLOAD_PREFIX}v{t}/{name}"),
                    name,
                    size: 1_048_576,
                    sha256: None,
                }];
                r
            })
            .collect();
        UpdateReport::build(
            current.parse().unwrap(),
            ReleaseChannel::Stable,
            &releases,
            Installation {
                method: InstallMethod::CliArchive,
                exe: "/home/a/bin/jsonfmt".into(),
            },
            Platform::from_consts("linux", "x86_64"),
        )
    }

    #[test]
    fn check_only_reports_versions_without_notes_or_steps() {
        let text = render(&report("0.2.0", &["0.3.0"]), true);
        assert_eq!(
            text,
            "Installed: 0.2.0 (command-line archive, /home/a/bin/jsonfmt)\n\
             Latest:    0.3.0, published 2027-01-15\n\
             Version 0.3.0 is available; you have 0.2.0.\n\
             Release page: https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v0.3.0\n\
             Run `jsonfmt update` for the release notes and update steps."
        );
    }

    #[test]
    fn full_report_has_notes_download_and_numbered_steps() {
        let text = render(&report("0.2.0", &["0.3.0"]), false);
        assert!(
            text.contains("Release notes:\n  ### Fixed\n  - a bug"),
            "{text}"
        );
        assert!(
            text.contains("Download: jsonfmt-cli-0.3.0-x86_64-unknown-linux-gnu.tar.gz (1 MiB)")
        );
        assert!(text.contains("How to update:\n  1. Download jsonfmt-cli-0.3.0"));
        assert!(text.ends_with("Nothing was downloaded or installed."));
    }

    #[test]
    fn up_to_date_is_short() {
        let text = render(&report("0.3.0", &["0.3.0"]), false);
        assert!(
            text.ends_with("JSON Formatter 0.3.0 is up to date."),
            "{text}"
        );
        assert!(!text.contains("How to update"));
    }
}
