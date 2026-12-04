//! Update-check adapters (Task 1063, ADR 0012): the HTTPS release source and
//! installation detection. This is the **only** module that may use the HTTP
//! client (`ureq`), enforced by `tests/architecture.rs`.
//!
//! [`GithubReleaseSource`] sends one `GET` to the GitHub REST API "list
//! releases" endpoint of this repository: HTTPS only (redirects included),
//! fixed headers, no cookies, no document content, no identifiers beyond the
//! `User-Agent: jsonfmt/<version>` GitHub requires. Proxy settings come from
//! the usual environment variables (`HTTPS_PROXY`, `ALL_PROXY`, `NO_PROXY`).
//! Certificates are checked against the Mozilla root store bundled with the
//! program (`webpki-roots`), not the system store.

use std::io::ErrorKind;
use std::path::Path;
use std::time::Duration;

use crate::application::update::ReleaseSource;
use crate::domain::update::{
    InstallFacts, Installation, MAX_RESPONSE_BYTES, Os, Platform, RELEASES_API_URL,
    UpdateCheckError, classify_installation,
};

/// The production [`ReleaseSource`]: the project's GitHub releases.
#[derive(Debug, Clone)]
pub struct GithubReleaseSource {
    url: String,
    allow_loopback_http: bool,
}

impl GithubReleaseSource {
    /// The official endpoint, [`RELEASES_API_URL`].
    pub fn official() -> Self {
        Self {
            url: RELEASES_API_URL.to_string(),
            allow_loopback_http: false,
        }
    }

    /// Another endpoint. Plain `http://` is accepted only for a loopback
    /// test server, and only when `allow_loopback_http` is set (debug builds
    /// and tests; see `composition::update_checker`). Compiled out of release
    /// builds, which only ever use [`Self::official`].
    #[cfg(any(test, debug_assertions))]
    pub(crate) fn with_endpoint(url: &str, allow_loopback_http: bool) -> Self {
        Self {
            url: url.to_string(),
            allow_loopback_http,
        }
    }

    fn check_url(&self) -> Result<(), UpdateCheckError> {
        let loopback =
            self.url.starts_with("http://127.0.0.1:") || self.url.starts_with("http://localhost:");
        if self.url.starts_with("https://") || (self.allow_loopback_http && loopback) {
            Ok(())
        } else {
            Err(UpdateCheckError::Network(
                "refusing to use a non-HTTPS update address".into(),
            ))
        }
    }
}

impl ReleaseSource for GithubReleaseSource {
    fn fetch(&self, timeout: Duration) -> Result<String, UpdateCheckError> {
        self.check_url()?;
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(timeout))
            .https_only(!self.allow_loopback_http)
            .http_status_as_error(false)
            .max_redirects(3)
            .user_agent(format!("jsonfmt/{}", env!("CARGO_PKG_VERSION")))
            .build();
        let agent = ureq::Agent::new_with_config(config);
        let mut response = agent
            .get(&self.url)
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(map_error)?;

        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string()
        };
        match response.status().as_u16() {
            200 => {}
            429 => return Err(UpdateCheckError::RateLimited),
            403 if header("x-ratelimit-remaining") == "0" => {
                return Err(UpdateCheckError::RateLimited);
            }
            404 => {
                return Err(UpdateCheckError::Network(
                    "the release list was not found (HTTP 404); the repository may be private or have moved"
                        .into(),
                ));
            }
            code => {
                return Err(UpdateCheckError::Network(format!(
                    "the server answered with HTTP status {code}"
                )));
            }
        }
        let content_type = header("content-type").to_ascii_lowercase();
        if !content_type.starts_with("application/json") {
            return Err(UpdateCheckError::BadResponse(format!(
                "expected JSON, got content type \"{}\"",
                content_type.chars().take(60).collect::<String>()
            )));
        }
        response
            .body_mut()
            .with_config()
            .limit(MAX_RESPONSE_BYTES as u64)
            .read_to_string()
            .map_err(map_error)
    }
}

fn map_error(e: ureq::Error) -> UpdateCheckError {
    use UpdateCheckError::{BadResponse, Network, Offline, Timeout};
    match e {
        ureq::Error::Timeout(_) => Timeout,
        ureq::Error::HostNotFound => Offline("the server name could not be resolved".into()),
        ureq::Error::ConnectionFailed => Offline("the connection failed".into()),
        ureq::Error::Io(io) => match io.kind() {
            ErrorKind::TimedOut | ErrorKind::WouldBlock => Timeout,
            ErrorKind::ConnectionRefused
            | ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::NotConnected
            | ErrorKind::AddrNotAvailable
            | ErrorKind::NetworkUnreachable
            | ErrorKind::HostUnreachable
            | ErrorKind::NetworkDown => Offline(io.to_string()),
            _ => Network(io.to_string()),
        },
        ureq::Error::BodyExceedsLimit(_) => BadResponse("the response is too large".into()),
        ureq::Error::RequireHttpsOnly(_) => {
            Network("the server redirected to a non-HTTPS address".into())
        }
        ureq::Error::Tls(m) => Network(format!("secure connection failed: {m}")),
        ureq::Error::Rustls(e) => Network(format!("secure connection failed: {e}")),
        ureq::Error::TooManyRedirects | ureq::Error::RedirectFailed => {
            Network("too many or invalid redirects".into())
        }
        other => Network(other.to_string()),
    }
}

/// The platform of the running build, `None` for one without release builds.
pub fn current_platform() -> Option<Platform> {
    Platform::from_consts(std::env::consts::OS, std::env::consts::ARCH)
}

/// Detects how the running executable was installed. Reads only file
/// metadata and, on Linux, dpkg's file lists of packages named like jsonfmt.
/// Never fails: anything unclear becomes `InstallMethod::Unknown`.
pub fn detect_installation() -> Installation {
    let os = current_platform().map(|p| p.os);
    let facts = match std::env::current_exe() {
        Ok(exe) => facts_for(&exe.canonicalize().unwrap_or(exe), os),
        Err(_) => InstallFacts::default(),
    };
    Installation {
        method: os.map_or(crate::domain::update::InstallMethod::Unknown, |os| {
            classify_installation(os, &facts)
        }),
        exe: facts.exe,
    }
}

fn facts_for(exe: &Path, os: Option<Os>) -> InstallFacts {
    let shown = exe.to_string_lossy();
    // Windows canonical paths start with the verbatim prefix \\?\.
    let shown = shown.strip_prefix(r"\\?\").unwrap_or(&shown).to_string();
    let suffix = std::env::consts::EXE_SUFFIX;
    let dir = exe.parent().unwrap_or(Path::new(""));
    let stem = exe.file_stem().map(|s| s.to_string_lossy().into_owned());
    InstallFacts {
        is_gui: stem.as_deref() == Some("jsonfmt-gui"),
        has_gui_sibling: dir.join(format!("jsonfmt-gui{suffix}")).is_file(),
        has_uninstaller: os == Some(Os::Windows) && dir.join("uninstall.exe").is_file(),
        cargo_build_dir: is_cargo_output_dir(dir),
        dpkg_owned: os == Some(Os::Linux)
            && dpkg_lists_contain(Path::new("/var/lib/dpkg/info"), &shown),
        brew_cask: os == Some(Os::MacOs)
            && [
                "/opt/homebrew/Caskroom/jsonfmt-gui",
                "/usr/local/Caskroom/jsonfmt-gui",
            ]
            .iter()
            .any(|p| Path::new(p).is_dir()),
        exe: shown,
    }
}

/// True if `dir` is a Cargo output directory, wherever the target directory
/// is (`CARGO_TARGET_DIR`, `--target-dir`, `--target <triple>`,
/// cargo-llvm-cov). Only these fixed shapes are accepted, each anchored at a
/// profile directory (`debug`, `release`, ...) that holds Cargo's lock files
/// or fingerprints, which release packages never contain:
///
/// - `<profile>/`: final binaries;
/// - `<profile>/deps/`: test binaries (classic layout);
/// - `<profile>/build/<package>/<hex hash>/out/`: test binaries (newer
///   Cargo's build-directory layout).
///
/// No other ancestor is examined.
fn is_cargo_output_dir(dir: &Path) -> bool {
    let marked = |d: &Path| {
        [".cargo-lock", ".cargo-artifact-lock", ".cargo-build-lock"]
            .iter()
            .any(|f| d.join(f).is_file())
            || d.join(".fingerprint").is_dir()
    };
    let named = |d: &Path, name: &str| d.file_name().is_some_and(|n| n == name);
    let is_hash = |d: &Path| {
        d.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    if marked(dir) {
        return true;
    }
    if named(dir, "deps") {
        return dir.parent().is_some_and(marked);
    }
    if named(dir, "out") {
        // out -> <hex hash> -> <package> -> build -> <profile>
        let hash = dir.parent().filter(|d| is_hash(d));
        let build = hash.and_then(Path::parent).and_then(Path::parent);
        return build
            .filter(|d| named(d, "build"))
            .and_then(Path::parent)
            .is_some_and(marked);
    }
    false
}

/// True if a dpkg file list (`<package>.list` in `info_dir`) of a package
/// whose name mentions json contains `exe`.
fn dpkg_lists_contain(info_dir: &Path, exe: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(info_dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        name.contains("json")
            && name.ends_with(".list")
            && entry.metadata().is_ok_and(|m| m.len() < 1024 * 1024)
            && std::fs::read_to_string(entry.path())
                .is_ok_and(|list| list.lines().any(|line| line == exe))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::update::InstallMethod;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc;
    use std::thread;

    /// A one-shot HTTP server on 127.0.0.1. Returns its URL and a channel
    /// that yields the raw request it received.
    fn serve(response: Vec<u8>, delay: Duration) -> (String, mpsc::Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/releases", listener.local_addr().unwrap());
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut request = Vec::new();
                let mut buf = [0u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => request.extend_from_slice(&buf[..n]),
                    }
                }
                let _ = tx.send(String::from_utf8_lossy(&request).into_owned());
                thread::sleep(delay);
                let _ = stream.write_all(&response);
            }
        });
        (url, rx)
    }

    fn http(status: &str, headers: &[&str], body: &str) -> Vec<u8> {
        let mut r = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n", body.len());
        for h in headers {
            r.push_str(h);
            r.push_str("\r\n");
        }
        r.push_str("Connection: close\r\n\r\n");
        r.push_str(body);
        r.into_bytes()
    }

    fn fetch(url: &str, timeout: Duration) -> Result<String, UpdateCheckError> {
        GithubReleaseSource::with_endpoint(url, true).fetch(timeout)
    }

    const JSON: &str = "Content-Type: application/json; charset=utf-8";
    const SECOND: Duration = Duration::from_secs(5);

    #[test]
    fn a_good_response_is_returned_and_the_request_carries_no_user_data() {
        let (url, request) = serve(http("200 OK", &[JSON], "[]"), Duration::ZERO);
        assert_eq!(fetch(&url, SECOND).unwrap(), "[]");
        let request = request.recv().unwrap().to_ascii_lowercase();
        assert!(
            request.starts_with("get /releases http/1.1\r\n"),
            "{request}"
        );
        assert!(request.contains(&format!(
            "user-agent: jsonfmt/{}",
            env!("CARGO_PKG_VERSION")
        )));
        assert!(request.contains("accept: application/vnd.github+json"));
        assert!(!request.contains("cookie") && !request.contains("authorization"));
        assert!(request.ends_with("\r\n\r\n"), "no request body");
    }

    #[test]
    fn http_errors_and_rate_limits_are_reported() {
        let (url, _r) = serve(http("404 Not Found", &[JSON], "{}"), Duration::ZERO);
        assert!(
            matches!(fetch(&url, SECOND), Err(UpdateCheckError::Network(m)) if m.contains("404"))
        );
        let (url, _r) = serve(
            http("403 Forbidden", &[JSON, "X-RateLimit-Remaining: 0"], "{}"),
            Duration::ZERO,
        );
        assert_eq!(fetch(&url, SECOND), Err(UpdateCheckError::RateLimited));
        let (url, _r) = serve(http("429 Too Many Requests", &[], ""), Duration::ZERO);
        assert_eq!(fetch(&url, SECOND), Err(UpdateCheckError::RateLimited));
        let (url, _r) = serve(http("500 Internal Server Error", &[], ""), Duration::ZERO);
        assert!(
            matches!(fetch(&url, SECOND), Err(UpdateCheckError::Network(m)) if m.contains("500"))
        );
    }

    #[test]
    fn unexpected_content_and_oversized_bodies_are_rejected() {
        let (url, _r) = serve(
            http("200 OK", &["Content-Type: text/html"], "<html>login</html>"),
            Duration::ZERO,
        );
        assert!(
            matches!(fetch(&url, SECOND), Err(UpdateCheckError::BadResponse(m)) if m.contains("text/html"))
        );
        let big = "x".repeat(MAX_RESPONSE_BYTES + 10);
        let (url, _r) = serve(http("200 OK", &[JSON], &big), Duration::ZERO);
        assert_eq!(
            fetch(&url, SECOND),
            Err(UpdateCheckError::BadResponse(
                "the response is too large".into()
            ))
        );
    }

    #[test]
    fn a_silent_server_times_out() {
        let (url, _r) = serve(http("200 OK", &[JSON], "[]"), Duration::from_secs(3));
        let started = std::time::Instant::now();
        assert_eq!(
            fetch(&url, Duration::from_millis(300)),
            Err(UpdateCheckError::Timeout)
        );
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn no_server_means_offline() {
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        // The listener is dropped: the port refuses connections.
        let result = fetch(&format!("http://127.0.0.1:{port}/releases"), SECOND);
        assert!(
            matches!(result, Err(UpdateCheckError::Offline(_))),
            "{result:?}"
        );
    }

    #[test]
    fn only_https_is_accepted_outside_tests() {
        for url in [
            "http://api.github.com/repos/x/y/releases",
            "ftp://example.com/x",
            "http://127.0.0.1:9/releases",
        ] {
            let r = GithubReleaseSource::with_endpoint(url, false).fetch(SECOND);
            assert!(
                matches!(r, Err(UpdateCheckError::Network(m)) if m.contains("non-HTTPS")),
                "{url}"
            );
        }
        assert!(
            GithubReleaseSource::with_endpoint("http://example.com:80/x", true)
                .fetch(SECOND)
                .is_err(),
            "loopback only"
        );
        assert_eq!(GithubReleaseSource::official().url, RELEASES_API_URL);
    }

    #[test]
    fn dpkg_lists_are_searched_only_for_json_packages() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("jsonfmt-gui.list"),
            "/.\n/usr\n/usr/bin/jsonfmt\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("coreutils.list"), "/usr/bin/other\n").unwrap();
        assert!(dpkg_lists_contain(dir.path(), "/usr/bin/jsonfmt"));
        assert!(
            !dpkg_lists_contain(dir.path(), "/usr/bin/other"),
            "not a json package"
        );
        assert!(!dpkg_lists_contain(dir.path(), "/usr/bin/jsonfmt-gui"));
        assert!(!dpkg_lists_contain(
            &dir.path().join("missing"),
            "/usr/bin/jsonfmt"
        ));
    }

    #[test]
    fn layout_facts_are_read_from_the_file_system() {
        let dir = tempfile::tempdir().unwrap();
        let suffix = std::env::consts::EXE_SUFFIX;
        let cli = dir.path().join(format!("jsonfmt{suffix}"));
        std::fs::write(&cli, "").unwrap();
        let f = facts_for(&cli, Some(Os::Windows));
        assert!(!f.is_gui && !f.has_gui_sibling && !f.has_uninstaller);
        std::fs::write(dir.path().join(format!("jsonfmt-gui{suffix}")), "").unwrap();
        std::fs::write(dir.path().join("uninstall.exe"), "").unwrap();
        let f = facts_for(&cli, Some(Os::Windows));
        assert!(f.has_gui_sibling && f.has_uninstaller);
        assert_eq!(
            classify_installation(Os::Windows, &f),
            InstallMethod::WindowsInstaller
        );
        let f = facts_for(
            &dir.path().join(format!("jsonfmt-gui{suffix}")),
            Some(Os::Linux),
        );
        assert!(
            f.is_gui && !f.has_uninstaller,
            "uninstall.exe only counts on Windows"
        );
    }

    #[test]
    fn cargo_output_dirs_are_recognized_anywhere() {
        // Regression: cargo-llvm-cov builds into target/llvm-cov-target/debug,
        // which the old path-only rule classified as a CLI archive.
        let root = tempfile::tempdir().unwrap();
        let profile = root.path().join("llvm-cov-target").join("debug");
        let deps = profile.join("deps");
        std::fs::create_dir_all(&deps).unwrap();
        let exe = profile.join(format!("jsonfmt{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&exe, "").unwrap();
        assert!(!is_cargo_output_dir(&profile), "no Cargo markers yet");
        assert!(!is_cargo_output_dir(&deps));
        assert_eq!(
            classify_installation(Os::Linux, &facts_for(&exe, Some(Os::Linux))),
            InstallMethod::CliArchive,
            "a plain directory is still an extracted archive"
        );

        std::fs::write(profile.join(".cargo-lock"), "").unwrap();
        assert!(is_cargo_output_dir(&profile));
        assert!(is_cargo_output_dir(&deps), "test binaries live in deps/");
        for os in [Os::Windows, Os::Linux, Os::MacOs] {
            let f = facts_for(&exe, Some(os));
            assert!(f.cargo_build_dir);
            assert_eq!(classify_installation(os, &f), InstallMethod::Development);
        }

        let other = tempfile::tempdir().unwrap();
        std::fs::create_dir(other.path().join(".fingerprint")).unwrap();
        assert!(is_cargo_output_dir(other.path()), "fingerprints alone");
    }

    /// `<profile>/build/<package>/<hash>/out`, the layout of the Linux coverage
    /// job: target/llvm-cov-target/debug/build/jsonfmt-core/<hash>/out/.
    fn nested_out_dir(profile: &Path, package: &str, hash: &str) -> std::path::PathBuf {
        let out = profile.join("build").join(package).join(hash).join("out");
        std::fs::create_dir_all(&out).unwrap();
        out
    }

    #[test]
    fn test_binaries_in_the_build_dir_layout_are_development_builds() {
        // Regression: the coverage job's unit-test binary lived in
        // .../debug/build/jsonfmt-core/7b24784134c194f3/out/ and was
        // classified as a CLI archive.
        let root = tempfile::tempdir().unwrap();
        let profile = root.path().join("llvm-cov-target").join("debug");
        let out = nested_out_dir(&profile, "jsonfmt-core", "7b24784134c194f3");
        let exe = out.join(format!(
            "jsonfmt_core-7b24784134c194f3{}",
            std::env::consts::EXE_SUFFIX
        ));
        std::fs::write(&exe, "").unwrap();
        assert!(!is_cargo_output_dir(&out), "no Cargo markers yet");

        for marker in [".cargo-lock", ".cargo-artifact-lock", ".cargo-build-lock"] {
            std::fs::write(profile.join(marker), "").unwrap();
            assert!(is_cargo_output_dir(&out), "{marker}");
            for os in [Os::Windows, Os::Linux, Os::MacOs] {
                let f = facts_for(&exe, Some(os));
                assert_eq!(classify_installation(os, &f), InstallMethod::Development);
            }
            std::fs::remove_file(profile.join(marker)).unwrap();
        }
        std::fs::create_dir(profile.join(".fingerprint")).unwrap();
        assert!(is_cargo_output_dir(&out), ".fingerprint");

        // Any package name, any hex hash, any target directory or triple.
        let cross = root
            .path()
            .join("t")
            .join("x86_64-unknown-linux-gnu")
            .join("release");
        std::fs::create_dir_all(&cross).unwrap();
        std::fs::write(cross.join(".cargo-lock"), "").unwrap();
        assert!(is_cargo_output_dir(&nested_out_dir(
            &cross, "other", "0aF9"
        )));
    }

    #[test]
    fn look_alike_directories_are_not_development_builds() {
        let root = tempfile::tempdir().unwrap();
        let profile = root.path().join("debug");
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(profile.join(".cargo-lock"), "").unwrap();
        let not = |d: &Path, why: &str| assert!(!is_cargo_output_dir(d), "{why}: {}", d.display());

        // The right shape, but the hash is not hexadecimal.
        not(
            &nested_out_dir(&profile, "pkg", "not-a-hash"),
            "non-hex hash",
        );
        not(
            &nested_out_dir(&profile, "pkg", "7b24784134c194fz"),
            "non-hex hash",
        );
        // One level too shallow or too deep.
        let shallow = profile.join("build").join("0abc").join("out");
        std::fs::create_dir_all(&shallow).unwrap();
        not(&shallow, "missing package level");
        let deep = profile
            .join("build")
            .join("a")
            .join("pkg")
            .join("0abc")
            .join("out");
        std::fs::create_dir_all(&deep).unwrap();
        not(&deep, "extra level");
        // The right shape, but the level that must be `build` is not.
        let renamed = profile.join("bin").join("pkg").join("0abc").join("out");
        std::fs::create_dir_all(&renamed).unwrap();
        not(&renamed, "not under build/");
        // Intermediate directories of the layout are not output directories.
        not(&profile.join("build").join("pkg").join("0abc"), "hash dir");
        not(&profile.join("build"), "build dir");

        // The exact shape anywhere without Cargo's markers, e.g. a CLI archive
        // a user extracted into ~/build/tools/0123/out/.
        let plain = tempfile::tempdir().unwrap();
        let out = nested_out_dir(plain.path(), "tools", "0123");
        not(&out, "no markers");
        not(&plain.path().join("build"), "no markers");
        let deps = plain.path().join("deps");
        std::fs::create_dir(&deps).unwrap();
        not(&deps, "deps without a marked parent");
        let exe = out.join(format!("jsonfmt{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&exe, "").unwrap();
        assert_eq!(
            classify_installation(Os::Linux, &facts_for(&exe, Some(Os::Linux))),
            InstallMethod::CliArchive
        );

        // Markers above the profile directory do not count.
        let above = tempfile::tempdir().unwrap();
        std::fs::write(above.path().join(".cargo-lock"), "").unwrap();
        not(
            &nested_out_dir(&above.path().join("debug"), "pkg", "0abc"),
            "marker too high",
        );
    }

    #[test]
    fn the_test_binary_is_a_development_build() {
        let inst = detect_installation();
        assert_eq!(inst.method, InstallMethod::Development, "{}", inst.exe);
        assert!(!inst.exe.starts_with(r"\\?\"));
        assert!(current_platform().is_some());
    }
}
