//! Which download fits this installation, and how to install it by hand.
//!
//! The asset names are the release contract of BUILD.md "Release assets"
//! (checked by `tests/update_assets.rs`). An installation is classified from
//! facts gathered by `infrastructure::update` (executable path, neighbouring
//! files, package-manager records); the classification itself is pure.

use super::{RELEASES_PAGE, REPOSITORY, Release, ReleaseAsset, Version};

/// Operating system of a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Windows.
    Windows,
    /// Linux (glibc).
    Linux,
    /// macOS.
    MacOs,
}

/// CPU architecture of a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    /// x86-64 / AMD64.
    X86_64,
    /// 64-bit ARM.
    Aarch64,
}

/// The platform an executable was built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Platform {
    /// Operating system.
    pub os: Os,
    /// CPU architecture.
    pub arch: Arch,
}

impl Platform {
    /// From `std::env::consts::{OS, ARCH}`; `None` for anything jsonfmt is
    /// never built for.
    pub fn from_consts(os: &str, arch: &str) -> Option<Self> {
        let os = match os {
            "windows" => Os::Windows,
            "linux" => Os::Linux,
            "macos" => Os::MacOs,
            _ => return None,
        };
        let arch = match arch {
            "x86_64" => Arch::X86_64,
            "aarch64" => Arch::Aarch64,
            _ => return None,
        };
        Some(Self { os, arch })
    }

    /// The Rust target triple (used in release asset names up to 0.2.0).
    pub fn target_triple(self) -> &'static str {
        match (self.os, self.arch) {
            (Os::Windows, Arch::X86_64) => "x86_64-pc-windows-msvc",
            (Os::Windows, Arch::Aarch64) => "aarch64-pc-windows-msvc",
            (Os::Linux, Arch::X86_64) => "x86_64-unknown-linux-gnu",
            (Os::Linux, Arch::Aarch64) => "aarch64-unknown-linux-gnu",
            (Os::MacOs, Arch::X86_64) => "x86_64-apple-darwin",
            (Os::MacOs, Arch::Aarch64) => "aarch64-apple-darwin",
        }
    }

    /// The short platform name in release asset names from 0.2.1 on:
    /// `win-x64`, `linux-x64`, `osx-arm64`, `osx-x64` (the `arm64` variants of
    /// Windows and Linux are not built yet).
    pub fn platform_id(self) -> &'static str {
        match (self.os, self.arch) {
            (Os::Windows, Arch::X86_64) => "win-x64",
            (Os::Windows, Arch::Aarch64) => "win-arm64",
            (Os::Linux, Arch::X86_64) => "linux-x64",
            (Os::Linux, Arch::Aarch64) => "linux-arm64",
            (Os::MacOs, Arch::X86_64) => "osx-x64",
            (Os::MacOs, Arch::Aarch64) => "osx-arm64",
        }
    }
}

/// How the running copy of jsonfmt was installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallMethod {
    /// Per-user NSIS installer (`%LOCALAPPDATA%\SyntaxDesk`; `%LOCALAPPDATA%\JSON Formatter` up to
    /// v0.2.x), with `uninstall.exe` next to the executables.
    WindowsInstaller,
    /// Extracted Windows portable archive (GUI + CLI, no installer).
    WindowsPortable,
    /// Debian package (`/usr/bin`, recorded by dpkg).
    LinuxDeb,
    /// Extracted Linux portable archive (GUI + CLI).
    LinuxPortable,
    /// `SyntaxDesk.app` (`JSON Formatter.app` up to v0.2.x) from the macOS disk image.
    MacApp,
    /// Extracted CLI-only archive (only the `jsonfmt` command).
    CliArchive,
    /// Homebrew formula (`jsonfmt`).
    HomebrewFormula,
    /// Homebrew cask (`jsonfmt-gui`).
    HomebrewCask,
    /// WinGet package.
    WinGet,
    /// A build from source, run from a Cargo output directory.
    Development,
    /// Could not be determined.
    Unknown,
}

impl InstallMethod {
    /// Stable machine-readable name.
    pub fn id(self) -> &'static str {
        match self {
            Self::WindowsInstaller => "windows-installer",
            Self::WindowsPortable => "windows-portable",
            Self::LinuxDeb => "deb",
            Self::LinuxPortable => "linux-portable",
            Self::MacApp => "macos-app",
            Self::CliArchive => "cli-archive",
            Self::HomebrewFormula => "homebrew-formula",
            Self::HomebrewCask => "homebrew-cask",
            Self::WinGet => "winget",
            Self::Development => "development",
            Self::Unknown => "unknown",
        }
    }

    /// Human-readable description.
    pub fn label(self) -> &'static str {
        match self {
            Self::WindowsInstaller => "Windows installer",
            Self::WindowsPortable => "Windows portable archive",
            Self::LinuxDeb => "Debian package (.deb)",
            Self::LinuxPortable => "Linux portable archive",
            Self::MacApp => "macOS app (disk image)",
            Self::CliArchive => "command-line archive",
            Self::HomebrewFormula => "Homebrew formula",
            Self::HomebrewCask => "Homebrew cask",
            Self::WinGet => "WinGet",
            Self::Development => "development build",
            Self::Unknown => "unknown installation",
        }
    }
}

/// What `infrastructure::update` found out about the running executable.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InstallFacts {
    /// Absolute path of the running executable, symlinks resolved.
    pub exe: String,
    /// The running executable is the desktop app.
    pub is_gui: bool,
    /// `jsonfmt-gui` is next to the running executable.
    pub has_gui_sibling: bool,
    /// The NSIS uninstaller is next to the running executable.
    pub has_uninstaller: bool,
    /// dpkg lists the executable as part of an installed package.
    pub dpkg_owned: bool,
    /// A Homebrew cask `jsonfmt-gui` is installed.
    pub brew_cask: bool,
    /// The executable is in a Cargo output directory (any target directory).
    pub cargo_build_dir: bool,
}

/// The running installation: how it was installed and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    /// Installation method.
    pub method: InstallMethod,
    /// Path of the running executable (empty if unknown).
    pub exe: String,
}

/// Classifies an installation. Package managers win over file layout,
/// because their files must only be replaced through the package manager.
pub fn classify_installation(os: Os, facts: &InstallFacts) -> InstallMethod {
    let path = facts.exe.replace('\\', "/");
    let lower = path.to_ascii_lowercase();
    let has_gui = facts.is_gui || facts.has_gui_sibling;
    if lower.is_empty() {
        return InstallMethod::Unknown;
    }
    if facts.cargo_build_dir
        || lower.contains("/target/debug/")
        || lower.contains("/target/release/")
    {
        return InstallMethod::Development;
    }
    if lower.contains("/caskroom/") || (os == Os::MacOs && facts.brew_cask && has_gui) {
        return InstallMethod::HomebrewCask;
    }
    if lower.contains("/cellar/") || lower.contains("/linuxbrew/") {
        return InstallMethod::HomebrewFormula;
    }
    if lower.contains("/microsoft/winget/packages/") || lower.contains("/microsoft/winget/links/") {
        return InstallMethod::WinGet;
    }
    match os {
        Os::Windows if facts.has_uninstaller && has_gui => InstallMethod::WindowsInstaller,
        Os::Windows if has_gui => InstallMethod::WindowsPortable,
        Os::Linux if facts.dpkg_owned => InstallMethod::LinuxDeb,
        Os::Linux if has_gui => InstallMethod::LinuxPortable,
        Os::MacOs if path.contains(".app/Contents/MacOS/") => InstallMethod::MacApp,
        // A lone `jsonfmt-gui` outside any known layout: never offer the CLI
        // archive, which would not contain it.
        _ if has_gui => InstallMethod::Unknown,
        _ => InstallMethod::CliArchive,
    }
}

/// The kind of release file an installation is updated from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetKind {
    /// Windows NSIS installer (`-setup.exe`).
    Installer,
    /// Portable GUI + CLI archive (Windows `.zip`, Linux `.tar.gz`).
    Portable,
    /// Debian package.
    Deb,
    /// macOS disk image.
    DiskImage,
    /// CLI-only archive.
    CliArchive,
}

impl AssetKind {
    /// The asset kind an installation method updates from; `None` when a
    /// package manager or a source build owns the files.
    pub fn for_method(method: InstallMethod) -> Option<Self> {
        match method {
            InstallMethod::WindowsInstaller => Some(Self::Installer),
            InstallMethod::WindowsPortable | InstallMethod::LinuxPortable => Some(Self::Portable),
            InstallMethod::LinuxDeb => Some(Self::Deb),
            InstallMethod::MacApp => Some(Self::DiskImage),
            InstallMethod::CliArchive => Some(Self::CliArchive),
            InstallMethod::HomebrewFormula
            | InstallMethod::HomebrewCask
            | InstallMethod::WinGet
            | InstallMethod::Development
            | InstallMethod::Unknown => None,
        }
    }
}

/// The release file name for `version` (`X.Y.Z`; release candidates use the
/// same names), `platform` and `kind`, following BUILD.md "Release assets".
/// From 0.2.1 the names carry the short platform name and the desktop
/// packages start with `jsonfmt-` (`jsonfmt-0.2.1-win-x64-setup.exe`); up to
/// 0.2.0 they carried the target triple and started with `jsonfmt-gui-`.
/// `None` for combinations that are never built (a Linux installer, say).
pub fn asset_name(version: &Version, platform: Platform, kind: AssetKind) -> Option<String> {
    let v = format!("{}.{}.{}", version.major, version.minor, version.patch);
    if (version.major, version.minor, version.patch) <= (0, 2, 0) {
        return legacy_asset_name(&v, platform, kind);
    }
    let p = platform.platform_id();
    let archive = if platform.os == Os::Windows {
        "zip"
    } else {
        "tar.gz"
    };
    match (kind, platform.os) {
        (AssetKind::CliArchive, _) => Some(format!("jsonfmt-cli-{v}-{p}.{archive}")),
        (AssetKind::Installer, Os::Windows) => Some(format!("jsonfmt-{v}-{p}-setup.exe")),
        (AssetKind::Portable, Os::Windows | Os::Linux) => {
            Some(format!("jsonfmt-{v}-{p}-portable.{archive}"))
        }
        (AssetKind::Deb, Os::Linux) => Some(format!("jsonfmt-{v}-{p}.deb")),
        (AssetKind::DiskImage, Os::MacOs) => Some(format!("jsonfmt-{v}-{p}.dmg")),
        _ => None,
    }
}

/// Asset names of releases up to 0.2.0.
fn legacy_asset_name(v: &str, platform: Platform, kind: AssetKind) -> Option<String> {
    let t = platform.target_triple();
    let archive = if platform.os == Os::Windows {
        "zip"
    } else {
        "tar.gz"
    };
    match (kind, platform.os) {
        (AssetKind::CliArchive, _) => Some(format!("jsonfmt-cli-{v}-{t}.{archive}")),
        (AssetKind::Installer, Os::Windows) => Some(format!("jsonfmt-gui-{v}-{t}-setup.exe")),
        (AssetKind::Portable, Os::Windows | Os::Linux) => {
            Some(format!("jsonfmt-gui-{v}-{t}-portable.{archive}"))
        }
        (AssetKind::Deb, Os::Linux) => Some(format!("jsonfmt-gui-{v}-{t}.deb")),
        (AssetKind::DiskImage, Os::MacOs) => Some(format!("jsonfmt-gui-{v}-{t}.dmg")),
        _ => None,
    }
}

/// What the user should download, if anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Download {
    /// The release has the matching file.
    Asset(ReleaseAsset),
    /// The matching file is missing from the release (or this platform has
    /// no builds); the user is sent to the release page.
    NotPublished {
        /// The file name that would fit, if this platform has one.
        expected: Option<String>,
    },
    /// A package manager owns the installation; it must do the update.
    PackageManager {
        /// The command to run.
        command: String,
    },
    /// No specific file applies (development build, unknown installation).
    ReleasePage,
}

/// Chooses the download for `method` on `platform` from `release`. Never
/// offers a CLI-only archive to a desktop installation: the method decides
/// the kind of file.
pub fn choose_download(
    release: &Release,
    platform: Option<Platform>,
    method: InstallMethod,
) -> Download {
    match method {
        InstallMethod::HomebrewFormula => {
            return Download::PackageManager {
                command: "brew upgrade jsonfmt".into(),
            };
        }
        InstallMethod::HomebrewCask => {
            return Download::PackageManager {
                command: "brew upgrade --cask jsonfmt-gui".into(),
            };
        }
        InstallMethod::WinGet => {
            return Download::PackageManager {
                command: "winget upgrade --id ZuhaibSohail.JSONFormatter".into(),
            };
        }
        _ => {}
    }
    let Some(kind) = AssetKind::for_method(method) else {
        return Download::ReleasePage;
    };
    let expected = platform.and_then(|p| asset_name(&release.version, p, kind));
    match &expected {
        Some(name) => match release.assets.iter().find(|a| &a.name == name) {
            Some(asset) => Download::Asset(asset.clone()),
            None => Download::NotPublished { expected },
        },
        None => Download::NotPublished { expected: None },
    }
}

/// Step-by-step manual update instructions, one line per step.
pub fn instructions(
    release: &Release,
    installation: &Installation,
    download: &Download,
) -> Vec<String> {
    let mut steps = Vec::new();
    let file = match download {
        Download::PackageManager { command } => {
            steps.push(format!(
                "This copy is managed by {}. Update it with: {command}",
                installation.method.label()
            ));
            return steps;
        }
        Download::ReleasePage => {
            if installation.method == InstallMethod::Development {
                steps.push(
                    "This is a development build. Update the source (git pull) and rebuild with cargo build --release --locked."
                        .into(),
                );
            } else {
                steps.push(format!(
                    "Download the file for your system from {} and install it the way you installed this copy.",
                    release.url
                ));
            }
            return steps;
        }
        Download::NotPublished { expected } => {
            steps.push(match expected {
                Some(name) => format!(
                    "This release has no {name}. Check {} for a file for your system.",
                    release.url
                ),
                None => format!(
                    "There is no release build for this system. See {} for the source code and other downloads.",
                    release.url
                ),
            });
            return steps;
        }
        Download::Asset(asset) => asset,
    };
    let name = &file.name;
    steps.push(format!("Download {name}: {}", file.url));
    steps.push(match &file.sha256 {
        Some(sum) => format!(
            "Check the download: its SHA-256 must be {sum} (the same value is in SHA256SUMS on the release page)."
        ),
        None => "Check the download against SHA256SUMS on the release page.".into(),
    });
    steps.push(format!(
        "Optional, with the GitHub CLI: gh attestation verify {name} --repo {REPOSITORY} (shows the build that produced it)."
    ));
    let folder = folder_of(&installation.exe);
    match installation.method {
        InstallMethod::WindowsInstaller => {
            steps.push(format!(
                "Close SyntaxDesk, then run {name}. It updates the existing installation in place and keeps the PATH entry."
            ));
            steps.push(
                "Windows may warn that the installer is not signed; continue only if the SHA-256 matches."
                    .into(),
            );
        }
        InstallMethod::WindowsPortable | InstallMethod::LinuxPortable => {
            steps.push(format!(
                "Extract it to a new folder, close SyntaxDesk, then replace the files in {folder} with the extracted ones."
            ));
        }
        InstallMethod::LinuxDeb => {
            steps.push(format!("Install it with: sudo apt install ./{name}"));
        }
        InstallMethod::MacApp => {
            steps.push(format!(
                "Quit SyntaxDesk, open {name} and drag SyntaxDesk to Applications, replacing the old copy."
            ));
            steps.push(
                "macOS may block the first launch because the app is not notarized; see TROUBLESHOOTING.md."
                    .into(),
            );
        }
        _ => {
            steps.push(format!(
                "Extract it and replace jsonfmt in {folder} with the extracted jsonfmt."
            ));
        }
    }
    steps
}

/// One-step install script command for Windows, as documented in docs/INSTALL.md. Running the
/// script again updates an installation it can manage: it verifies the signed `SHA256SUMS`
/// before it changes anything.
pub const INSTALL_SCRIPT_WINDOWS: &str =
    "irm https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.ps1 | iex";
/// One-step install script command for macOS and Linux, as documented in docs/INSTALL.md.
pub const INSTALL_SCRIPT_UNIX: &str =
    "curl -fsSL https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.sh | sh";
/// The upgrade section of the installation guide, for installations whose update method is not
/// known reliably.
pub const UPDATE_GUIDE: &str =
    "https://github.com/ZuhaibSohail163/jsonfmt/blob/main/docs/INSTALL.md#upgrade";

/// The shell a terminal command is meant for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// Windows PowerShell 5.1 or PowerShell 7.
    PowerShell,
    /// `sh` in a macOS or Linux terminal.
    Posix,
}

/// How to update the running installation from a terminal, for the desktop app's update
/// dialog. Only existing, documented mechanisms are named; nothing here runs a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TerminalUpdate {
    /// The install script updates this installation (default location, stable release).
    Script {
        /// [`INSTALL_SCRIPT_WINDOWS`] or [`INSTALL_SCRIPT_UNIX`].
        command: &'static str,
        /// Where to run it.
        shell: Shell,
    },
    /// The package manager that owns the installation updates it.
    PackageManager {
        /// The package manager's upgrade command.
        command: String,
    },
    /// Download `file` from the release, then install it with `command`.
    AfterDownload {
        /// The release asset to download.
        file: String,
        /// The command that installs it.
        command: String,
    },
    /// No terminal command applies; download the update from the release page.
    Download,
    /// A development build: update the source and rebuild.
    Rebuild,
    /// The installation method is not known reliably: see [`UPDATE_GUIDE`].
    SeeGuide,
}

/// Chooses the terminal update for `installation`. The install scripts are named only for the
/// locations they install to by default, and never for a pre-release (they install the latest
/// stable release); anything else falls back to the release page or the guide.
pub fn terminal_update(
    release: &Release,
    installation: &Installation,
    download: &Download,
) -> TerminalUpdate {
    if let Download::PackageManager { command } = download {
        return TerminalUpdate::PackageManager {
            command: command.clone(),
        };
    }
    let path = installation.exe.replace('\\', "/");
    let stable = !release.prerelease;
    match installation.method {
        InstallMethod::WindowsInstaller
            if stable
                && path
                    .to_ascii_lowercase()
                    .contains("/appdata/local/syntaxdesk/") =>
        {
            TerminalUpdate::Script {
                command: INSTALL_SCRIPT_WINDOWS,
                shell: Shell::PowerShell,
            }
        }
        InstallMethod::MacApp if stable && in_user_applications(&path) => TerminalUpdate::Script {
            command: INSTALL_SCRIPT_UNIX,
            shell: Shell::Posix,
        },
        InstallMethod::LinuxPortable if stable && path.contains("/.local/share/jsonfmt/") => {
            TerminalUpdate::Script {
                command: INSTALL_SCRIPT_UNIX,
                shell: Shell::Posix,
            }
        }
        InstallMethod::LinuxDeb => match download {
            Download::Asset(asset) => TerminalUpdate::AfterDownload {
                file: asset.name.clone(),
                command: format!("sudo apt install ./{}", asset.name),
            },
            _ => TerminalUpdate::Download,
        },
        InstallMethod::WindowsInstaller
        | InstallMethod::WindowsPortable
        | InstallMethod::MacApp
        | InstallMethod::LinuxPortable => TerminalUpdate::Download,
        InstallMethod::Development => TerminalUpdate::Rebuild,
        _ => TerminalUpdate::SeeGuide,
    }
}

/// `~/Applications/<name>.app`, where `install.sh` puts the app (not `/Applications`, where a
/// disk image is usually dragged to).
fn in_user_applications(path: &str) -> bool {
    let Some(rest) = path.strip_prefix("/Users/") else {
        return false;
    };
    let mut parts = rest.split('/');
    let (Some(user), Some(apps), Some(bundle), Some("Contents"), Some("MacOS")) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return false;
    };
    !user.is_empty() && apps == "Applications" && bundle.ends_with(".app")
}

fn folder_of(exe: &str) -> String {
    match exe.rfind(['/', '\\']) {
        Some(i) if i > 0 => exe[..i].to_string(),
        _ => "the current folder".into(),
    }
}

/// The page to send a user to when no specific release is known.
pub(super) fn releases_page() -> &'static str {
    RELEASES_PAGE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::update::{RELEASE_DOWNLOAD_PREFIX, RELEASE_PAGE_PREFIX};

    fn facts(exe: &str) -> InstallFacts {
        InstallFacts {
            exe: exe.into(),
            ..InstallFacts::default()
        }
    }

    #[test]
    fn platforms_map_to_release_targets() {
        let p = |os, arch| Platform::from_consts(os, arch).map(Platform::target_triple);
        assert_eq!(p("windows", "x86_64"), Some("x86_64-pc-windows-msvc"));
        assert_eq!(p("linux", "x86_64"), Some("x86_64-unknown-linux-gnu"));
        assert_eq!(p("macos", "aarch64"), Some("aarch64-apple-darwin"));
        assert_eq!(p("macos", "x86_64"), Some("x86_64-apple-darwin"));
        assert_eq!(p("linux", "aarch64"), Some("aarch64-unknown-linux-gnu"));
        assert_eq!(p("freebsd", "x86_64"), None);
        assert_eq!(p("linux", "riscv64"), None);
    }

    #[test]
    fn installations_are_classified() {
        use InstallMethod::*;
        let win = r"C:\Users\a\AppData\Local\JSON Formatter\jsonfmt.exe";
        let cases: Vec<(Os, InstallFacts, InstallMethod)> = vec![
            (
                Os::Windows,
                InstallFacts {
                    has_gui_sibling: true,
                    has_uninstaller: true,
                    ..facts(win)
                },
                WindowsInstaller,
            ),
            // v0.3.0 installs into the SyntaxDesk folder; the layout decides, not the name.
            (
                Os::Windows,
                InstallFacts {
                    is_gui: true,
                    has_uninstaller: true,
                    ..facts(r"C:\Users\a\AppData\Local\SyntaxDesk\jsonfmt-gui.exe")
                },
                WindowsInstaller,
            ),
            (
                Os::MacOs,
                facts("/Applications/SyntaxDesk.app/Contents/MacOS/jsonfmt"),
                MacApp,
            ),
            (
                Os::Windows,
                InstallFacts {
                    is_gui: true,
                    ..facts(r"D:\tools\jsonfmt\jsonfmt-gui.exe")
                },
                WindowsPortable,
            ),
            (Os::Windows, facts(r"D:\bin\jsonfmt.exe"), CliArchive),
            (
                Os::Windows,
                facts(r"C:\Users\a\AppData\Local\Microsoft\WinGet\Packages\x\jsonfmt.exe"),
                WinGet,
            ),
            (
                Os::Linux,
                InstallFacts {
                    dpkg_owned: true,
                    has_gui_sibling: true,
                    ..facts("/usr/bin/jsonfmt")
                },
                LinuxDeb,
            ),
            (
                Os::Linux,
                InstallFacts {
                    is_gui: true,
                    ..facts("/home/a/apps/jsonfmt/jsonfmt-gui")
                },
                LinuxPortable,
            ),
            (Os::Linux, facts("/home/a/.local/bin/jsonfmt"), CliArchive),
            (
                Os::Linux,
                facts("/home/linuxbrew/.linuxbrew/Cellar/jsonfmt/0.2.0/bin/jsonfmt"),
                HomebrewFormula,
            ),
            (
                Os::MacOs,
                facts("/Applications/JSON Formatter.app/Contents/MacOS/jsonfmt"),
                MacApp,
            ),
            (
                Os::MacOs,
                InstallFacts {
                    is_gui: true,
                    brew_cask: true,
                    ..facts("/Applications/JSON Formatter.app/Contents/MacOS/jsonfmt-gui")
                },
                HomebrewCask,
            ),
            (
                Os::MacOs,
                facts("/opt/homebrew/Cellar/jsonfmt/0.2.0/bin/jsonfmt"),
                HomebrewFormula,
            ),
            (
                Os::MacOs,
                facts("/Users/a/repo/target/release/jsonfmt"),
                Development,
            ),
            (
                Os::Windows,
                facts(r"C:\src\jsonfmt\target\debug\jsonfmt.exe"),
                Development,
            ),
            (
                Os::Linux,
                InstallFacts {
                    is_gui: true,
                    dpkg_owned: false,
                    ..facts("/opt/somewhere/jsonfmt-gui")
                },
                LinuxPortable,
            ),
            // Custom target directories (cargo-llvm-cov, CARGO_TARGET_DIR,
            // --target <triple>): recognized by Cargo's markers, not the path.
            (
                Os::Linux,
                InstallFacts {
                    cargo_build_dir: true,
                    ..facts("/home/a/build/llvm-cov-target/debug/jsonfmt")
                },
                Development,
            ),
            (
                Os::Windows,
                InstallFacts {
                    cargo_build_dir: true,
                    has_gui_sibling: true,
                    has_uninstaller: true,
                    ..facts(r"D:\cargo-out\x86_64-pc-windows-msvc\release\jsonfmt.exe")
                },
                Development,
            ),
            (
                Os::Linux,
                facts("/home/a/build/llvm-cov-target/debug/jsonfmt"),
                CliArchive,
            ),
            (Os::Linux, facts(""), Unknown),
        ];
        for (os, f, want) in cases {
            assert_eq!(classify_installation(os, &f), want, "{}", f.exe);
        }
    }

    #[test]
    fn a_desktop_installation_never_gets_the_cli_archive() {
        for os in [Os::Windows, Os::Linux, Os::MacOs] {
            let f = InstallFacts {
                is_gui: true,
                ..facts("/somewhere/odd/jsonfmt-gui")
            };
            let method = classify_installation(os, &f);
            assert_ne!(method, InstallMethod::CliArchive, "{os:?}");
            assert_ne!(AssetKind::for_method(method), Some(AssetKind::CliArchive));
        }
    }

    fn v(s: &str) -> Version {
        s.parse().unwrap()
    }

    fn release_with(names: &[&str]) -> Release {
        let mut r = Release::new(
            v("0.3.0"),
            format!("{RELEASE_PAGE_PREFIX}tag/v0.3.0"),
            false,
        );
        r.assets = names
            .iter()
            .map(|n| ReleaseAsset {
                name: (*n).into(),
                size: 100,
                url: format!("{RELEASE_DOWNLOAD_PREFIX}v0.3.0/{n}"),
                sha256: None,
            })
            .collect();
        r
    }

    #[test]
    fn asset_names_follow_the_release_contract() {
        let win = Platform::from_consts("windows", "x86_64").unwrap();
        let mac = Platform::from_consts("macos", "aarch64").unwrap();
        let rc = v("0.3.0-rc.2");
        assert_eq!(
            asset_name(&rc, win, AssetKind::Installer).as_deref(),
            Some("jsonfmt-0.3.0-win-x64-setup.exe"),
            "release candidates use the plain version"
        );
        assert_eq!(
            asset_name(&rc, mac, AssetKind::CliArchive).as_deref(),
            Some("jsonfmt-cli-0.3.0-osx-arm64.tar.gz")
        );
        assert_eq!(asset_name(&rc, mac, AssetKind::Portable), None);
        assert_eq!(asset_name(&rc, mac, AssetKind::Installer), None);
        assert_eq!(asset_name(&rc, win, AssetKind::Deb), None);
    }

    #[test]
    fn names_changed_with_0_2_1_and_older_releases_keep_theirs() {
        let linux = Platform::from_consts("linux", "x86_64").unwrap();
        let intel = Platform::from_consts("macos", "x86_64").unwrap();
        let name = |ver: &str, p, k| asset_name(&v(ver), p, k);
        assert_eq!(
            name("0.2.0", linux, AssetKind::Deb).as_deref(),
            Some("jsonfmt-gui-0.2.0-x86_64-unknown-linux-gnu.deb")
        );
        assert_eq!(
            name("0.2.0", intel, AssetKind::CliArchive).as_deref(),
            Some("jsonfmt-cli-0.2.0-x86_64-apple-darwin.tar.gz")
        );
        assert_eq!(
            name("0.2.1-rc.1", linux, AssetKind::Portable).as_deref(),
            Some("jsonfmt-0.2.1-linux-x64-portable.tar.gz")
        );
        assert_eq!(
            name("0.2.1", intel, AssetKind::DiskImage).as_deref(),
            Some("jsonfmt-0.2.1-osx-x64.dmg")
        );
        assert_eq!(
            name("1.0.0", linux, AssetKind::CliArchive).as_deref(),
            Some("jsonfmt-cli-1.0.0-linux-x64.tar.gz")
        );
    }

    #[test]
    fn downloads_are_chosen_per_method_and_missing_files_are_reported() {
        let linux = Platform::from_consts("linux", "x86_64");
        let r = release_with(&[
            "jsonfmt-cli-0.3.0-linux-x64.tar.gz",
            "jsonfmt-0.3.0-linux-x64.deb",
        ]);
        match choose_download(&r, linux, InstallMethod::LinuxDeb) {
            Download::Asset(a) => assert!(a.name.ends_with(".deb")),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            choose_download(&r, linux, InstallMethod::LinuxPortable),
            Download::NotPublished {
                expected: Some("jsonfmt-0.3.0-linux-x64-portable.tar.gz".into())
            }
        );
        assert!(matches!(
            choose_download(&r, linux, InstallMethod::HomebrewFormula),
            Download::PackageManager { command } if command == "brew upgrade jsonfmt"
        ));
        assert_eq!(
            choose_download(&r, linux, InstallMethod::Development),
            Download::ReleasePage
        );
        assert_eq!(
            choose_download(&r, None, InstallMethod::CliArchive),
            Download::NotPublished { expected: None },
            "unknown platform"
        );
        let arm = Platform::from_consts("linux", "aarch64");
        assert_eq!(
            choose_download(&r, arm, InstallMethod::CliArchive),
            Download::NotPublished {
                expected: Some("jsonfmt-cli-0.3.0-linux-arm64.tar.gz".into())
            },
            "no ARM64 Linux builds are published"
        );
    }

    #[test]
    fn instructions_never_suggest_running_anything_automatically() {
        let win = Platform::from_consts("windows", "x86_64");
        let mut r = release_with(&["jsonfmt-0.3.0-win-x64-setup.exe"]);
        r.assets[0].sha256 = Some("ab".repeat(32));
        let inst = Installation {
            method: InstallMethod::WindowsInstaller,
            exe: r"C:\Users\a\AppData\Local\JSON Formatter\jsonfmt-gui.exe".into(),
        };
        let d = choose_download(&r, win, inst.method);
        let steps = instructions(&r, &inst, &d);
        assert!(
            steps[0].starts_with("Download jsonfmt-0.3.0-win-x64-setup.exe: https://github.com/")
        );
        assert!(steps[1].contains(&"ab".repeat(32)));
        assert!(steps[2].contains("gh attestation verify"));
        assert!(steps.iter().any(|s| s.contains("Close SyntaxDesk")));

        let cli = Installation {
            method: InstallMethod::CliArchive,
            exe: "/home/a/.local/bin/jsonfmt".into(),
        };
        let r = release_with(&["jsonfmt-cli-0.3.0-linux-x64.tar.gz"]);
        let steps = instructions(
            &r,
            &cli,
            &choose_download(&r, Platform::from_consts("linux", "x86_64"), cli.method),
        );
        assert!(steps.last().unwrap().contains("/home/a/.local/bin"));

        let dev = Installation {
            method: InstallMethod::Development,
            exe: String::new(),
        };
        let steps = instructions(&r, &dev, &Download::ReleasePage);
        assert_eq!(steps.len(), 1);
        assert!(steps[0].contains("development build"));
        assert!(releases_page().ends_with("/releases"));
    }

    #[test]
    fn every_download_gets_a_checksum_step_and_the_platform_warning() {
        // Without GitHub's digest the steps still require a checksum check.
        let mac = Installation {
            method: InstallMethod::MacApp,
            exe: "/Applications/JSON Formatter.app/Contents/MacOS/jsonfmt-gui".into(),
        };
        let r = release_with(&["jsonfmt-0.3.0-osx-arm64.dmg"]);
        assert_eq!(r.assets[0].sha256, None);
        let d = choose_download(&r, Platform::from_consts("macos", "aarch64"), mac.method);
        let steps = instructions(&r, &mac, &d);
        assert_eq!(
            steps[1],
            "Check the download against SHA256SUMS on the release page."
        );
        assert!(
            steps
                .last()
                .unwrap()
                .contains("not notarized; see TROUBLESHOOTING.md"),
            "{steps:?}"
        );

        let deb = Installation {
            method: InstallMethod::LinuxDeb,
            exe: "/usr/bin/jsonfmt".into(),
        };
        let r = release_with(&["jsonfmt-0.3.0-linux-x64.deb"]);
        let d = choose_download(&r, Platform::from_consts("linux", "x86_64"), deb.method);
        let steps = instructions(&r, &deb, &d);
        assert_eq!(
            steps.last().unwrap(),
            "Install it with: sudo apt install ./jsonfmt-0.3.0-linux-x64.deb"
        );
    }

    #[test]
    fn terminal_update_names_only_documented_mechanisms() {
        let at = |method, exe: &str| Installation {
            method,
            exe: exe.into(),
        };
        let r = release_with(&[
            "jsonfmt-0.3.0-win-x64-setup.exe",
            "jsonfmt-0.3.0-win-x64-portable.zip",
            "jsonfmt-0.3.0-linux-x64.deb",
            "jsonfmt-0.3.0-linux-x64-portable.tar.gz",
            "jsonfmt-0.3.0-osx-arm64.dmg",
        ]);
        let tu = |i: &Installation, os, arch| {
            let d = choose_download(&r, Platform::from_consts(os, arch), i.method);
            terminal_update(&r, i, &d)
        };
        let windows_script = TerminalUpdate::Script {
            command: INSTALL_SCRIPT_WINDOWS,
            shell: Shell::PowerShell,
        };
        let unix_script = TerminalUpdate::Script {
            command: INSTALL_SCRIPT_UNIX,
            shell: Shell::Posix,
        };
        let cases = [
            // The per-user installer's default folder: the install script updates it.
            (
                at(
                    InstallMethod::WindowsInstaller,
                    r"C:\Users\a\AppData\Local\SyntaxDesk\jsonfmt-gui.exe",
                ),
                "windows",
                windows_script.clone(),
            ),
            // Installed elsewhere: the script would install a second copy.
            (
                at(
                    InstallMethod::WindowsInstaller,
                    r"D:\Tools\SyntaxDesk\jsonfmt-gui.exe",
                ),
                "windows",
                TerminalUpdate::Download,
            ),
            (
                at(InstallMethod::WindowsPortable, r"D:\sd\jsonfmt-gui.exe"),
                "windows",
                TerminalUpdate::Download,
            ),
            (
                at(
                    InstallMethod::MacApp,
                    "/Users/a/Applications/SyntaxDesk.app/Contents/MacOS/jsonfmt-gui",
                ),
                "macos",
                unix_script.clone(),
            ),
            // Dragged from the disk image to /Applications.
            (
                at(
                    InstallMethod::MacApp,
                    "/Applications/SyntaxDesk.app/Contents/MacOS/jsonfmt-gui",
                ),
                "macos",
                TerminalUpdate::Download,
            ),
            (
                at(
                    InstallMethod::LinuxPortable,
                    "/home/a/.local/share/jsonfmt/jsonfmt-gui",
                ),
                "linux",
                unix_script,
            ),
            (
                at(InstallMethod::LinuxPortable, "/opt/sd/jsonfmt-gui"),
                "linux",
                TerminalUpdate::Download,
            ),
            (
                at(InstallMethod::LinuxDeb, "/usr/bin/jsonfmt-gui"),
                "linux",
                TerminalUpdate::AfterDownload {
                    file: "jsonfmt-0.3.0-linux-x64.deb".into(),
                    command: "sudo apt install ./jsonfmt-0.3.0-linux-x64.deb".into(),
                },
            ),
            (
                at(
                    InstallMethod::HomebrewCask,
                    "/opt/homebrew/Caskroom/jsonfmt-gui/0.2.1/SyntaxDesk.app/Contents/MacOS/jsonfmt-gui",
                ),
                "macos",
                TerminalUpdate::PackageManager {
                    command: "brew upgrade --cask jsonfmt-gui".into(),
                },
            ),
            (
                at(
                    InstallMethod::WinGet,
                    r"C:\Users\a\AppData\Local\Microsoft\WinGet\Packages\x\jsonfmt-gui.exe",
                ),
                "windows",
                TerminalUpdate::PackageManager {
                    command: "winget upgrade --id ZuhaibSohail.JSONFormatter".into(),
                },
            ),
            (
                at(
                    InstallMethod::Development,
                    "/src/target/release/jsonfmt-gui",
                ),
                "linux",
                TerminalUpdate::Rebuild,
            ),
            (
                at(InstallMethod::Unknown, "/somewhere/jsonfmt-gui"),
                "linux",
                TerminalUpdate::SeeGuide,
            ),
        ];
        for (installation, os, expected) in cases {
            assert_eq!(
                tu(&installation, os, "x86_64"),
                expected,
                "{installation:?}"
            );
        }
        // The scripts install the latest stable release, so a pre-release is downloaded.
        let mut pre = r.clone();
        pre.prerelease = true;
        let i = at(
            InstallMethod::WindowsInstaller,
            r"C:\Users\a\AppData\Local\SyntaxDesk\jsonfmt-gui.exe",
        );
        let d = choose_download(&pre, Platform::from_consts("windows", "x86_64"), i.method);
        assert_eq!(terminal_update(&pre, &i, &d), TerminalUpdate::Download);
        // The commands are the documented ones, on the official repository.
        for c in [INSTALL_SCRIPT_WINDOWS, INSTALL_SCRIPT_UNIX, UPDATE_GUIDE] {
            assert!(c.contains("ZuhaibSohail163/jsonfmt/"), "{c}");
        }
        assert!(!in_user_applications(
            "/Users//Applications/x.app/Contents/MacOS/y"
        ));
        assert!(!in_user_applications(
            "/Users/a/Desktop/x.app/Contents/MacOS/y"
        ));
    }
}
