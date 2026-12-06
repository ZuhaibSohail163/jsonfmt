//! The update checker and the release pipeline must agree on asset names
//! (Task 1063, ADR 0012). Checks the domain rules against
//! `fixtures/update/github-releases.json` (a response in the exact shape of
//! the GitHub REST API "list releases", with a draft, a pre-release and a
//! stable v0.2.0 carrying its real 12-file asset set; the newer ones use the
//! names introduced in 0.2.1) and against the asset
//! table in BUILD.md "Release assets", which `release.yml` and
//! `scripts/verify-release-assets.sh` implement.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::collections::BTreeSet;
use std::path::PathBuf;

use jsonfmt_core::domain::update::{
    AssetKind, Download, InstallMethod, Installation, Platform, ReleaseChannel, UpdateReport,
    UpdateStatus, Version, asset_name, choose_download, parse_github_releases,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The four supported targets (decision D3).
fn release_platforms() -> Vec<Platform> {
    [
        ("windows", "x86_64"),
        ("linux", "x86_64"),
        ("macos", "aarch64"),
        ("macos", "x86_64"),
    ]
    .iter()
    .map(|(os, arch)| Platform::from_consts(os, arch).unwrap())
    .collect()
}

/// Installation methods that update from a release file, per platform.
fn methods_for(p: Platform) -> Vec<InstallMethod> {
    use InstallMethod::*;
    match p.target_triple() {
        t if t.contains("windows") => vec![WindowsInstaller, WindowsPortable, CliArchive],
        t if t.contains("linux") => vec![LinuxDeb, LinuxPortable, CliArchive],
        _ => vec![MacApp, CliArchive],
    }
}

fn fixture() -> String {
    std::fs::read_to_string(root().join("fixtures/update/github-releases.json")).unwrap()
}

#[test]
fn a_real_shaped_api_response_is_understood() {
    let releases = parse_github_releases(&fixture()).unwrap();
    let tags: Vec<String> = releases.iter().map(|r| r.version.to_string()).collect();
    assert_eq!(
        tags,
        ["0.3.0-rc.1", "0.2.0"],
        "the draft v0.4.0 is never offered"
    );
    for r in &releases {
        assert_eq!(r.assets.len(), 12, "all 12 files of {} kept", r.version);
        assert!(r.assets.iter().all(|a| a.sha256.is_some() && a.size > 0));
        assert!(r.notes.starts_with("First public release.\n\n### Added"));
        assert_eq!(r.published.as_deref(), Some("2026-12-20"));
    }
    let v010: Version = "0.1.0".parse().unwrap();
    let dev = Installation {
        method: InstallMethod::Development,
        exe: String::new(),
    };
    let stable = UpdateReport::build(
        v010.clone(),
        ReleaseChannel::Stable,
        &releases,
        dev.clone(),
        None,
    );
    assert!(
        matches!(&stable.status, UpdateStatus::Available(r) if r.version.to_string() == "0.2.0")
    );
    let pre = UpdateReport::build(v010, ReleaseChannel::Prerelease, &releases, dev, None);
    assert!(
        matches!(&pre.status, UpdateStatus::Available(r) if r.version.to_string() == "0.3.0-rc.1")
    );
}

#[test]
fn every_supported_installation_finds_its_file_in_a_release() {
    let releases = parse_github_releases(&fixture()).unwrap();
    for release in &releases {
        for p in release_platforms() {
            for method in methods_for(p) {
                match choose_download(release, Some(p), method) {
                    Download::Asset(a) => {
                        let platform = if release.version.to_string() == "0.2.0" {
                            p.target_triple()
                        } else {
                            p.platform_id()
                        };
                        assert!(a.name.contains(platform), "{a:?}");
                        let gui = method != InstallMethod::CliArchive;
                        assert_eq!(
                            !a.name.starts_with("jsonfmt-cli-"),
                            gui,
                            "{method:?} on {} got {}",
                            p.target_triple(),
                            a.name
                        );
                    }
                    other => panic!("{method:?} on {}: {other:?}", p.target_triple()),
                }
            }
        }
    }
}

/// Every name the checker can ask for is in BUILD.md's asset table, and every
/// package or archive in the table is one the checker can ask for.
#[test]
fn asset_names_match_the_release_contract_in_build_md() {
    let build = std::fs::read_to_string(root().join("BUILD.md")).unwrap();
    let section = build
        .split("## Release assets")
        .nth(1)
        .and_then(|s| s.split("\n## ").next())
        .expect("BUILD.md has a \"Release assets\" section");
    let documented: BTreeSet<String> = section
        .split('`')
        .filter(|s| s.starts_with("jsonfmt-cli-<v>-") || s.starts_with("jsonfmt-<v>-"))
        .map(|s| s.replace("<v>", "0.2.1"))
        .collect();
    let v: Version = "0.2.1".parse().unwrap();
    let mut produced = BTreeSet::new();
    for p in release_platforms() {
        for kind in [
            AssetKind::Installer,
            AssetKind::Portable,
            AssetKind::Deb,
            AssetKind::DiskImage,
            AssetKind::CliArchive,
        ] {
            if let Some(name) = asset_name(&v, p, kind) {
                produced.insert(name);
            }
        }
    }
    assert_eq!(produced.len(), 10);
    assert_eq!(documented, produced);

    // The verifier script uses the same naming scheme.
    let verifier =
        std::fs::read_to_string(root().join("scripts/verify-release-assets.sh")).unwrap();
    for pattern in [
        "jsonfmt-cli-$v-$p.$(archive_ext \"$t\")",
        "jsonfmt-$v-$p-portable.zip",
        "jsonfmt-$v-$p-setup.exe",
        "jsonfmt-$v-$p-portable.tar.gz",
        "jsonfmt-$v-$p.deb",
        "jsonfmt-$v-$p.dmg",
    ] {
        assert!(
            verifier.contains(pattern),
            "verify-release-assets.sh lost {pattern}"
        );
    }
    // $p comes from platform_id in scripts/archive-lib.sh, which must match Platform::platform_id.
    let lib = std::fs::read_to_string(root().join("scripts/archive-lib.sh")).unwrap();
    for p in release_platforms() {
        let line = format!("{}) echo {} ;;", p.target_triple(), p.platform_id());
        assert!(lib.contains(&line), "archive-lib.sh lacks `{line}`");
    }
}
