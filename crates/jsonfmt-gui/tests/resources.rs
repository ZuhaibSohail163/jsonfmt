//! Installed-branding checks on the built `jsonfmt-gui` executable and the packaging
//! configuration (ADR 0016).
//!
//! Windows shows the executable's own icon resource in Explorer, on the taskbar, on pinned and
//! Start-menu shortcuts, in Alt+Tab and in Installed apps; a missing resource silently falls
//! back to the generic program icon. These tests read the binary Cargo built for this test run.

#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::path::Path;

fn workspace_file(relative: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

#[cfg(windows)] // the helpers below serve only the Windows resource test
/// The image payloads of an ICO file (each one becomes an `RT_ICON` resource unchanged).
fn ico_images(ico: &[u8]) -> Vec<&[u8]> {
    assert_eq!(&ico[..4], &[0, 0, 1, 0], "not an ICO file");
    let count = usize::from(u16::from_le_bytes([ico[4], ico[5]]));
    (0..count)
        .map(|i| {
            let entry = &ico[6 + 16 * i..6 + 16 * (i + 1)];
            let size = u32::from_le_bytes(entry[8..12].try_into().unwrap()) as usize;
            let offset = u32::from_le_bytes(entry[12..16].try_into().unwrap()) as usize;
            &ico[offset..offset + size]
        })
        .collect()
}

#[cfg(windows)]
fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

#[cfg(windows)]
/// Which of `needles` (each at least 2 bytes) occur in `haystack`, in one pass: the debug
/// executable is large, and a separate scan per needle is slow without optimizations.
fn found_in(haystack: &[u8], needles: &[&[u8]]) -> Vec<bool> {
    let pair = |b: &[u8]| usize::from(u16::from_le_bytes([b[0], b[1]]));
    let mut starts = vec![false; 1 << 16];
    for needle in needles {
        starts[pair(needle)] = true;
    }
    let mut found = vec![false; needles.len()];
    for start in 0..haystack.len().saturating_sub(1) {
        if starts[pair(&haystack[start..])] {
            for (i, needle) in needles.iter().enumerate() {
                found[i] |= haystack[start..].starts_with(needle);
            }
        }
    }
    found
}

#[test]
#[cfg(windows)]
fn windows_executable_embeds_the_syntaxdesk_icon_and_version_information() {
    let exe = std::fs::read(env!("CARGO_BIN_EXE_jsonfmt-gui")).expect("read jsonfmt-gui.exe");
    let ico = std::fs::read(workspace_file("assets/icons/icon.ico")).expect("read icon.ico");
    let images = ico_images(&ico);
    assert!(images.len() >= 6, "icon.ico should carry 16..256 px images");
    let strings: Vec<(String, Vec<u8>)> = [
        "ProductName",
        "SyntaxDesk",
        "FileDescription",
        "OriginalFilename",
        "jsonfmt-gui.exe",
        "ProductVersion",
        env!("CARGO_PKG_VERSION"),
    ]
    .iter()
    .map(|s| (format!("VERSIONINFO string {s:?}"), utf16(s)))
    .collect();
    let mut needles: Vec<(String, &[u8])> = images
        .iter()
        .enumerate()
        .map(|(i, image)| (format!("icon image {i} of icon.ico"), *image))
        .collect();
    needles.extend(
        strings
            .iter()
            .map(|(name, bytes)| (name.clone(), bytes.as_slice())),
    );
    let found = found_in(&exe, &needles.iter().map(|(_, n)| *n).collect::<Vec<_>>());
    let missing: Vec<&str> = needles
        .iter()
        .zip(found)
        .filter(|(_, found)| !found)
        .map(|((name, _), _)| name.as_str())
        .collect();
    assert!(
        missing.is_empty(),
        "not embedded in jsonfmt-gui.exe: {missing:?}"
    );
}

#[test]
fn window_icon_matches_the_generated_icon_set() {
    // main.rs loads the raw 64 px RGBA image; it must be the same artwork as icon-64.png
    // (both come from tools/icon-gen), straight alpha, 64 x 64 x 4 bytes.
    let rgba = std::fs::read(workspace_file("assets/icons/icon-64.rgba")).unwrap();
    assert_eq!(rgba.len(), 64 * 64 * 4);
    assert_eq!(
        rgba[3], 0,
        "the corner pixel is transparent (rounded square)"
    );
    let center = (32 * 64 + 32) * 4;
    assert_eq!(rgba[center + 3], 255, "the center pixel is opaque");
}

#[test]
fn packaging_keeps_the_identifiers_and_uses_the_new_icons() {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    let packager = manifest
        .split("[package.metadata.packager]")
        .nth(1)
        .expect("packager section");
    for line in [
        r#"product-name = "SyntaxDesk""#,
        r#"identifier = "io.github.zuhaibsohail163.jsonfmt""#,
        r#"{ path = "jsonfmt-gui", main = true }"#,
        r#"{ path = "jsonfmt", main = false }"#,
        // The Debian package keeps its published name (v0.2.1 shipped `Package: json-formatter`);
        // without it cargo-packager would derive `syntax-desk` from the product name.
        r#"package-name = "json-formatter""#,
        r#"installer-mode = "currentUser""#,
        r#"template = "../../packaging/nsis/installer.nsi""#,
        r#"installer-icon = "../../assets/icons/icon.ico""#,
    ] {
        assert!(packager.contains(line), "packager config lacks {line}");
    }
    for icon in [
        "icon-32.png",
        "icon-128.png",
        "icon-256.png",
        "icon-512.png",
        "icon.ico",
        "icon.icns",
    ] {
        assert!(
            packager.contains(&format!("../../assets/icons/{icon}")),
            "missing {icon}"
        );
        assert!(
            workspace_file(&format!("assets/icons/{icon}")).is_file(),
            "{icon} not generated"
        );
    }
}

/// The installer shows the SyntaxDesk artwork instead of the NSIS defaults: the configured
/// files exist and are what the NSIS Modern UI loads unscaled, uncompressed 24-bit bitmaps
/// at 164x314 (welcome and finish pages) and 150x57 (page header).
#[test]
fn installer_artwork_is_configured_and_has_the_modern_ui_format() {
    let manifest =
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    for (key, file, size) in [
        ("sidebar-image", "installer-sidebar.bmp", (164, 314)),
        ("header-image", "installer-header.bmp", (150, 57)),
    ] {
        let line = format!(r#"{key} = "../../assets/icons/{file}""#);
        assert!(manifest.contains(&line), "packager config lacks {line}");
        let bmp = std::fs::read(workspace_file(&format!("assets/icons/{file}"))).unwrap();
        let u32_at = |at: usize| u32::from_le_bytes(bmp[at..at + 4].try_into().unwrap());
        assert_eq!(&bmp[..2], b"BM", "{file} is not a BMP");
        assert_eq!(u32_at(2) as usize, bmp.len(), "{file}: file size field");
        assert_eq!((u32_at(18), u32_at(22)), size, "{file}: dimensions");
        assert_eq!(
            u16::from_le_bytes([bmp[28], bmp[29]]),
            24,
            "{file}: bits per pixel"
        );
        assert_eq!(u32_at(30), 0, "{file}: compressed");
    }
    let template = std::fs::read_to_string(workspace_file("packaging/nsis/installer.nsi")).unwrap();
    assert!(template.contains("!define MUI_HEADERIMAGE_RIGHT"));
}
