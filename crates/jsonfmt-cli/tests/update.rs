//! Black-box tests of `jsonfmt update` (Task 1063) against a local HTTP
//! server that plays the GitHub releases API. No test reaches the internet:
//! debug builds of `jsonfmt` read `JSONFMT_UPDATE_URL` (loopback only; see
//! `jsonfmt_core::update_checker`). Release builds ignore it, so these tests
//! skip themselves under `cargo test --release`.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::{Command, Output};
use std::thread;
use std::time::Duration;

const BIN: &str = env!("CARGO_BIN_EXE_jsonfmt");
const PAGE: &str = "https://github.com/ZuhaibSohail163/jsonfmt/releases/";
const DOWNLOAD: &str = "https://github.com/ZuhaibSohail163/jsonfmt/releases/download/";

/// True when the binary honours the test endpoint (debug build).
fn endpoint_override_available() -> bool {
    if cfg!(debug_assertions) {
        true
    } else {
        eprintln!("skipped: JSONFMT_UPDATE_URL exists only in debug builds");
        false
    }
}

/// Serves one HTTP response on 127.0.0.1 after `delay`; returns the URL.
fn serve(status: &str, content_type: &str, body: String, delay: Duration) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/releases", listener.local_addr().unwrap());
    let status = status.to_string();
    let content_type = content_type.to_string();
    thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            thread::sleep(delay);
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    url
}

fn release(tag: &str, prerelease: bool, draft: bool) -> String {
    let v = tag.trim_start_matches('v');
    let v = v.split('-').next().unwrap();
    let assets: Vec<String> = [
        format!("jsonfmt-cli-{v}-x86_64-unknown-linux-gnu.tar.gz"),
        format!("jsonfmt-cli-{v}-x86_64-pc-windows-msvc.zip"),
        format!("jsonfmt-gui-{v}-x86_64-pc-windows-msvc-setup.exe"),
    ]
    .iter()
    .map(|n| {
        format!(
            r#"{{"name":"{n}","size":1048576,"browser_download_url":"{DOWNLOAD}{tag}/{n}","digest":"sha256:{}"}}"#,
            "ab".repeat(32)
        )
    })
    .collect();
    format!(
        r#"{{"tag_name":"{tag}","html_url":"{PAGE}tag/{tag}","draft":{draft},"prerelease":{prerelease},
            "published_at":"2027-01-15T10:00:00Z","body":"Release notes for {tag}","assets":[{}]}}"#,
        assets.join(",")
    )
}

fn releases(items: &[String]) -> String {
    format!("[{}]", items.join(","))
}

fn run(args: &[&str], url: &str, timeout_ms: Option<u64>) -> Output {
    let mut cmd = Command::new(BIN);
    cmd.args(args).env("JSONFMT_UPDATE_URL", url);
    if let Some(ms) = timeout_ms {
        cmd.env("JSONFMT_UPDATE_TIMEOUT_MS", ms.to_string());
    }
    cmd.output().unwrap()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

const JSON: &str = "application/json; charset=utf-8";
const NOW: Duration = Duration::ZERO;
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[test]
fn check_reports_a_newer_version() {
    if !endpoint_override_available() {
        return;
    }
    let url = serve(
        "200 OK",
        JSON,
        releases(&[release("v9.0.0", false, false)]),
        NOW,
    );
    let out = run(&["update", "--check"], &url, None);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(out.stderr.is_empty());
    assert!(stdout.contains(&format!("Version 9.0.0 is available; you have {CURRENT}.")));
    assert!(stdout.contains("Latest:    9.0.0, published 2027-01-15"));
    assert!(stdout.contains("Installed: "));
    assert!(!stdout.contains("Release notes"), "--check prints no notes");
}

#[test]
fn update_prints_notes_and_steps_but_installs_nothing() {
    if !endpoint_override_available() {
        return;
    }
    let url = serve(
        "200 OK",
        JSON,
        releases(&[release("v9.0.0", false, false)]),
        NOW,
    );
    let out = run(&["update"], &url, None);
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    assert!(
        stdout.contains("Release notes:\n  Release notes for v9.0.0"),
        "{stdout}"
    );
    assert!(stdout.contains("How to update:\n  1. "));
    // The test binary lives in target/debug: a development build.
    assert!(stdout.contains("development build"), "{stdout}");
    assert!(stdout.ends_with("Nothing was downloaded or installed.\n"));
}

#[test]
fn up_to_date_drafts_and_prereleases() {
    if !endpoint_override_available() {
        return;
    }
    let body = releases(&[
        release(&format!("v{CURRENT}"), false, false),
        release("v9.9.9", false, true),
        release("v9.0.0-rc.1", true, false),
    ]);
    let url = serve("200 OK", JSON, body.clone(), NOW);
    let out = run(&["update", "--check"], &url, None);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        text(&out.stdout).contains(&format!("JSON Formatter {CURRENT} is up to date.")),
        "drafts and pre-releases are not stable updates: {}",
        text(&out.stdout)
    );

    let url = serve("200 OK", JSON, body, NOW);
    let out = run(&["update", "--check", "--pre"], &url, None);
    assert!(
        text(&out.stdout).contains("Version 9.0.0-rc.1 is available"),
        "{}",
        text(&out.stdout)
    );

    let url = serve("200 OK", JSON, "[]".into(), NOW);
    let out = run(&["update", "--check"], &url, None);
    assert_eq!(out.status.code(), Some(0));
    assert!(text(&out.stdout).contains("No release has been published yet."));
}

#[test]
fn json_output_for_scripts() {
    if !endpoint_override_available() {
        return;
    }
    let url = serve(
        "200 OK",
        JSON,
        releases(&[release("v9.0.0", false, false)]),
        NOW,
    );
    let out = run(&["update", "--check", "--json"], &url, None);
    assert_eq!(out.status.code(), Some(0));
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(v["current"], CURRENT);
    assert_eq!(v["channel"], "stable");
    assert_eq!(v["status"], "update-available");
    assert_eq!(v["update_available"], true);
    assert_eq!(v["latest"]["version"], "9.0.0");
    assert_eq!(v["installation"]["method"], "development");
    assert_eq!(v["download"]["kind"], "release-page");
    assert!(v["steps"].as_array().is_some_and(|s| !s.is_empty()));
}

#[test]
fn failures_go_to_stderr_with_exit_status_3() {
    if !endpoint_override_available() {
        return;
    }
    // Nothing listens on this port: offline.
    let closed = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    // (start a server or name an address, timeout, expected message)
    type Case = (Box<dyn Fn() -> String>, Option<u64>, &'static str);
    let cases: Vec<Case> = vec![
        (
            Box::new(move || format!("http://127.0.0.1:{closed}/releases")),
            None,
            "could not connect to the update server",
        ),
        (
            Box::new(|| serve("200 OK", JSON, "[]".into(), Duration::from_secs(3))),
            Some(300),
            "timed out",
        ),
        (
            Box::new(|| serve("200 OK", "text/html", "<html></html>".into(), NOW)),
            None,
            "could not be read",
        ),
        (
            Box::new(|| serve("200 OK", JSON, "{\"message\":\"Not Found\"}".into(), NOW)),
            None,
            "expected a list of releases",
        ),
        (
            Box::new(|| serve("503 Service Unavailable", JSON, "{}".into(), NOW)),
            None,
            "HTTP status 503",
        ),
        (
            Box::new(|| serve("403 Forbidden", JSON, "{}".into(), NOW)),
            None,
            "HTTP status 403",
        ),
    ];
    for (address, timeout, message) in &cases {
        for args in [
            &["update", "--check"][..],
            &["update", "--json"][..],
            &["update"][..],
        ] {
            let out = run(args, &address(), *timeout);
            let stderr = text(&out.stderr);
            assert_eq!(out.status.code(), Some(3), "{args:?} {message}: {stderr}");
            assert!(out.stdout.is_empty(), "{args:?}: stdout must stay empty");
            assert!(stderr.starts_with("jsonfmt: error: "), "{stderr}");
            assert!(stderr.contains(message), "{message} in {stderr}");
        }
    }
}

#[test]
fn other_commands_never_contact_the_network() {
    if !endpoint_override_available() {
        return;
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("http://{}/releases", listener.local_addr().unwrap());
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("a.json");
    std::fs::write(&file, "{\"a\":[1,2]}").unwrap();
    let f = file.to_str().unwrap();
    for args in [
        vec!["format", f],
        vec!["minify", f],
        vec!["validate", f],
        vec!["convert", "--to", "yaml", f],
        vec!["query", "$.a[0]", f],
        vec!["diff", f, f],
        vec!["--help"],
        vec!["update", "--help"],
        vec!["--version"],
    ] {
        let out = run(&args, &url, None);
        assert!(
            matches!(out.status.code(), Some(0)),
            "{args:?}: {}",
            text(&out.stderr)
        );
        assert!(
            matches!(listener.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock),
            "`jsonfmt {}` connected to the update server",
            args.join(" ")
        );
    }
}

#[test]
fn usage_errors_are_exit_status_2() {
    let out = Command::new(BIN)
        .args(["update", "--check", "extra"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let help = Command::new(BIN)
        .args(["update", "--help"])
        .output()
        .unwrap();
    let help = text(&help.stdout);
    assert!(help.contains("never installs anything"), "{help}");
    assert!(help.contains("--pre") && help.contains("--json") && help.contains("--check"));
}
