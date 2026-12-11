//! Windows executable resources (ADR 0016): the SyntaxDesk icon and version information.
//!
//! Explorer, the taskbar, pinned shortcuts, Alt+Tab, Task Manager and Installed apps take the
//! icon and the description from these resources; without them Windows shows a generic
//! program icon. The resource script is generated here from the package metadata, so the
//! version always matches `Cargo.toml`. Other targets build nothing (`embed-resource` is a
//! build-time dependency only and adds nothing to the program).

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let icon = manifest.join("../../assets/icons/icon.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", icon.display());
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let version = std::env::var("CARGO_PKG_VERSION").expect("set by cargo");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("set by cargo"));
    let rc = out.join("jsonfmt-gui.rc");
    std::fs::write(&rc, resource_script(&version, &icon)).expect("write the resource script");
    embed_resource::compile(&rc, embed_resource::NONE)
        .manifest_required()
        .expect("compile the Windows resources (needs rc.exe from the Windows SDK, or windres)");
}

/// `major,minor,patch,0` for VERSIONINFO; a pre-release suffix (`-rc.1`) is dropped there but
/// kept in the version strings.
fn numeric_version(version: &str) -> String {
    let core = version.split(['-', '+']).next().unwrap_or("0.0.0");
    let mut parts: Vec<u16> = core.split('.').map(|p| p.parse().unwrap_or(0)).collect();
    parts.resize(4, 0);
    parts
        .iter()
        .map(u16::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

fn resource_script(version: &str, icon: &std::path::Path) -> String {
    // rc.exe reads `\` in strings as an escape; forward slashes are accepted as separators.
    let icon = icon.display().to_string().replace('\\', "/");
    let numeric = numeric_version(version);
    format!(
        r#"#pragma code_page(65001)
// The first icon resource is the one Windows shows for the executable and its shortcuts.
1 ICON "{icon}"

1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "Zuhaib Sohail"
      VALUE "FileDescription", "SyntaxDesk"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "jsonfmt-gui"
      VALUE "LegalCopyright", "Copyright (c) 2026 Zuhaib Sohail. MIT License."
      VALUE "OriginalFilename", "jsonfmt-gui.exe"
      VALUE "ProductName", "SyntaxDesk"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    )
}
