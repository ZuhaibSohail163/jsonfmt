//! SyntaxDesk icon generator (development only; ADR 0015, assets/brand/README.md).
//!
//! Renders the master logo `assets/brand/syntaxdesk.svg` and its pixel-aligned 16 and 24 px
//! variants into every platform icon:
//!
//! * `icon-{32,64,128,256,512,1024}.png`: Linux, README and cargo-packager inputs
//! * `icon.ico`: Windows (16, 24, 32, 48, 64, 128, 256 px; 256 px as PNG, the rest as 32-bit
//!   bitmaps, which every Windows icon consumer reads, including NSIS and rc.exe)
//! * `icon.icns`: macOS (16 to 1024 px including the @2x sizes, PNG entries)
//! * `icon-64.rgba`: the raw 64x64 RGBA window icon (`jsonfmt-gui/src/main.rs`)
//! * with `--preview`: `preview.png`, the sizes on dark and light backgrounds and the 16/24 px
//!   variants magnified next to a plain downscale of the master
//!
//! Usage: `cargo run --release --locked --manifest-path tools/icon-gen/Cargo.toml -- --out DIR [--preview]`
//!
//! The output is deterministic: the same SVGs and the same locked dependencies give the same
//! bytes (no timestamps or metadata are written).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};
use resvg::usvg;

type Result<T> = std::result::Result<T, String>;

/// Sizes in the Windows icon.
const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];
/// Standalone PNGs (the set `assets/icons` already has).
const PNG_SIZES: [u32; 6] = [32, 64, 128, 256, 512, 1024];
/// macOS icon entries: (type, pixel size).
const ICNS_ENTRIES: [(&[u8; 4], u32); 11] = [
    (b"icp4", 16),
    (b"ic11", 32), // 16@2x
    (b"icp5", 32),
    (b"ic12", 64), // 32@2x
    (b"icp6", 64),
    (b"ic07", 128),
    (b"ic13", 256), // 128@2x
    (b"ic08", 256),
    (b"ic14", 512), // 256@2x
    (b"ic09", 512),
    (b"ic10", 1024), // 512@2x
];

fn brand_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/brand")
}

/// The three source drawings.
struct Sources {
    master: usvg::Tree,
    px16: usvg::Tree,
    px24: usvg::Tree,
}

fn parse_svg(path: &Path) -> Result<usvg::Tree> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // The logo SVGs contain no text or images, so the default (empty) resolvers suffice.
    usvg::Tree::from_data(
        &data,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .map_err(|e| format!("{}: {e}", path.display()))
}

impl Sources {
    fn load(dir: &Path) -> Result<Self> {
        Ok(Self {
            master: parse_svg(&dir.join("syntaxdesk.svg"))?,
            px16: parse_svg(&dir.join("syntaxdesk-16.svg"))?,
            px24: parse_svg(&dir.join("syntaxdesk-24.svg"))?,
        })
    }

    /// The drawing used for `size`: the pixel-aligned variants at exactly 16 and 24 px,
    /// the master everywhere else.
    fn for_size(&self, size: u32) -> &usvg::Tree {
        match size {
            16 => &self.px16,
            24 => &self.px24,
            _ => &self.master,
        }
    }

    fn render(&self, size: u32) -> Result<Pixmap> {
        render(self.for_size(size), size)
    }
}

fn render(tree: &usvg::Tree, size: u32) -> Result<Pixmap> {
    let mut pixmap = Pixmap::new(size, size).ok_or("empty icon size")?;
    let scale = size as f32 / tree.size().width();
    resvg::render(
        tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

fn png(pixmap: &Pixmap) -> Result<Vec<u8>> {
    pixmap
        .encode_png()
        .map_err(|e| format!("PNG encoding: {e}"))
}

/// Straight (not premultiplied) RGBA bytes.
fn straight_rgba(pixmap: &Pixmap) -> Vec<u8> {
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.red(), c.green(), c.blue(), c.alpha()]
        })
        .collect()
}

/// A 32-bit BMP icon image: BITMAPINFOHEADER, bottom-up BGRA rows, then the 1-bit AND mask
/// (set where the pixel is fully transparent).
fn ico_bitmap(pixmap: &Pixmap) -> Vec<u8> {
    let (w, h) = (pixmap.width(), pixmap.height());
    let rgba = straight_rgba(pixmap);
    let mask_row = w.div_ceil(32) * 4;
    let mut out = Vec::new();
    for v in [40u32, w, h * 2] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&1u16.to_le_bytes()); // planes
    out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
    out.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&(w * h * 4 + mask_row * h).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]); // resolution, palette
    for y in (0..h).rev() {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            out.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    for y in (0..h).rev() {
        let mut row = vec![0u8; mask_row as usize];
        for x in 0..w {
            if rgba[((y * w + x) * 4 + 3) as usize] == 0 {
                row[(x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&row);
    }
    out
}

fn ico(sources: &Sources) -> Result<Vec<u8>> {
    let mut images = Vec::new();
    for size in ICO_SIZES {
        let pixmap = sources.render(size)?;
        images.push(if size >= 256 {
            png(&pixmap)?
        } else {
            ico_bitmap(&pixmap)
        });
    }
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // icon
    out.extend_from_slice(&(ICO_SIZES.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * ICO_SIZES.len() as u32;
    for (size, image) in ICO_SIZES.iter().zip(&images) {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(image.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += image.len() as u32;
    }
    for image in images {
        out.extend_from_slice(&image);
    }
    Ok(out)
}

fn icns(sources: &Sources) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    for (kind, size) in ICNS_ENTRIES {
        let data = png(&sources.render(size)?)?;
        body.extend_from_slice(kind);
        body.extend_from_slice(&(data.len() as u32 + 8).to_be_bytes());
        body.extend_from_slice(&data);
    }
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(body.len() as u32 + 8).to_be_bytes());
    out.extend_from_slice(&body);
    Ok(out)
}

/// The preview sheet: labels and backgrounds drawn from an SVG, icons drawn on top.
fn preview(sources: &Sources) -> Result<Pixmap> {
    const W: u32 = 1180;
    const SECTION: u32 = 440;
    let sizes = [16u32, 24, 32, 48, 64, 128];
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{h}" font-family="Segoe UI, Helvetica Neue, Arial, sans-serif">"#,
        h = SECTION * 2
    );
    let mut draws: Vec<(Pixmap, f32, f32, f32)> = Vec::new(); // pixmap, x, y, scale
    for (i, (bg, fg, name)) in [
        ("#0D1117", "#E6EDF3", "Midnight Dark background (#0D1117)"),
        ("#FFFFFF", "#24292F", "Cloud Light background (#FFFFFF)"),
    ]
    .into_iter()
    .enumerate()
    {
        let y0 = i as u32 * SECTION;
        svg += &format!(
            r#"<rect x="0" y="{y0}" width="{W}" height="{SECTION}" fill="{bg}"/><text x="24" y="{}" font-size="18" font-weight="600" fill="{fg}">{name}</text>"#,
            y0 + 34
        );
        svg += &format!(
            r#"<text x="24" y="{}" font-size="13" fill="{fg}">Actual size (1 px = 1 screen pixel at 100 % scaling)</text>"#,
            y0 + 62
        );
        let mut x = 24.0;
        let base = (y0 + 80 + 128) as f32;
        for size in sizes {
            draws.push((sources.render(size)?, x, base - size as f32, 1.0));
            svg += &format!(
                r#"<text x="{}" y="{}" font-size="12" fill="{fg}" text-anchor="middle">{size} px</text>"#,
                x + size as f32 / 2.0,
                base + 20.0
            );
            x += size as f32 + 56.0;
        }
        svg += &format!(
            r#"<text x="24" y="{}" font-size="13" fill="{fg}">Magnified: pixel-aligned variant (proposed) next to a plain downscale of the master</text>"#,
            y0 + 256
        );
        let zoom_y = (y0 + 272) as f32;
        let cases: [(u32, f32, &str, bool); 4] = [
            (16, 8.0, "16 px pixel-aligned", true),
            (16, 8.0, "16 px from master", false),
            (24, 6.0, "24 px pixel-aligned", true),
            (24, 6.0, "24 px from master", false),
        ];
        let mut zx = 24.0;
        for (size, k, label, aligned) in cases {
            let pixmap = if aligned {
                sources.render(size)?
            } else {
                render(&sources.master, size)?
            };
            draws.push((pixmap, zx, zoom_y, k));
            svg += &format!(
                r#"<text x="{}" y="{}" font-size="12" fill="{fg}" text-anchor="middle">{label}</text>"#,
                zx + size as f32 * k / 2.0,
                zoom_y + size as f32 * k + 20.0
            );
            zx += size as f32 * k + 72.0;
        }
    }
    svg += "</svg>";

    let fonts = usvg::FontdbResolver::system();
    let resolvers = usvg::Resolvers {
        font: &fonts,
        ..usvg::Resolvers::default()
    };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers)
        .map_err(|e| format!("preview: {e}"))?;
    let mut sheet = Pixmap::new(W, SECTION * 2).ok_or("preview size")?;
    resvg::render(&tree, Transform::identity(), &mut sheet.as_mut());
    let paint = PixmapPaint {
        quality: FilterQuality::Nearest,
        ..PixmapPaint::default()
    };
    for (pixmap, x, y, k) in draws {
        let t = Transform::from_row(k, 0.0, 0.0, k, x, y);
        sheet.draw_pixmap(0, 0, pixmap.as_ref(), &paint, t, None);
    }
    Ok(sheet)
}

fn write(dir: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let path = dir.join(name);
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    eprintln!("wrote {} ({} bytes)", path.display(), bytes.len());
    Ok(())
}

fn run(out: &Path, with_preview: bool) -> Result<()> {
    let sources = Sources::load(&brand_dir())?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    for size in PNG_SIZES {
        write(
            out,
            &format!("icon-{size}.png"),
            &png(&sources.render(size)?)?,
        )?;
    }
    write(out, "icon.ico", &ico(&sources)?)?;
    write(out, "icon.icns", &icns(&sources)?)?;
    write(out, "icon-64.rgba", &straight_rgba(&sources.render(64)?))?;
    if with_preview {
        write(out, "preview.png", &png(&preview(&sources)?)?)?;
    }
    Ok(())
}

/// Re-encodes an opaque PNG (such as an uncompressed screenshot from the GUI's
/// `design_preview` example) with compression. Lossless: refuses images with transparency,
/// whose premultiplied round trip could change pixels, and checks the pixels afterwards.
fn compress_png(input: &Path, output: &Path) -> Result<(u64, u64)> {
    let data = std::fs::read(input).map_err(|e| format!("{}: {e}", input.display()))?;
    let pixmap = Pixmap::decode_png(&data).map_err(|e| format!("{}: {e}", input.display()))?;
    if pixmap.pixels().iter().any(|p| p.alpha() != 255) {
        return Err(format!("{}: has transparency; not re-encoded", input.display()));
    }
    let png = pixmap.encode_png().map_err(|e| e.to_string())?;
    let check = Pixmap::decode_png(&png).map_err(|e| e.to_string())?;
    if check.data() != pixmap.data() {
        return Err("re-encoded pixels differ".into());
    }
    std::fs::write(output, &png).map_err(|e| format!("{}: {e}", output.display()))?;
    Ok((data.len() as u64, png.len() as u64))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [flag, input, output] = args.as_slice()
        && flag == "--compress-png"
    {
        return match compress_png(Path::new(input), Path::new(output)) {
            Ok((before, after)) => {
                eprintln!("{input} ({before} bytes) -> {output} ({after} bytes)");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("icon-gen: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let out = args
        .iter()
        .position(|a| a == "--out")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);
    let Some(out) = out else {
        eprintln!("usage: icon-gen --out DIR [--preview] | icon-gen --compress-png IN OUT");
        return ExitCode::from(2);
    };
    match run(&out, args.iter().any(|a| a == "--preview")) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("icon-gen: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn sources() -> Sources {
        Sources::load(&brand_dir()).expect("brand SVGs load")
    }

    fn u16le(b: &[u8], at: usize) -> u16 {
        u16::from_le_bytes([b[at], b[at + 1]])
    }

    fn u32be(b: &[u8], at: usize) -> u32 {
        u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    #[test]
    fn the_ico_holds_every_required_size_at_32_bits() {
        let ico = ico(&sources()).expect("ico");
        assert_eq!((u16le(&ico, 0), u16le(&ico, 2)), (0, 1));
        let count = u16le(&ico, 4) as usize;
        let sizes: Vec<u32> = (0..count)
            .map(|i| match ico[6 + 16 * i] {
                0 => 256,
                s => s as u32,
            })
            .collect();
        assert_eq!(sizes, ICO_SIZES);
        for i in 0..count {
            assert_eq!(u16le(&ico, 6 + 16 * i + 6), 32, "bit depth of entry {i}");
        }
    }

    #[test]
    fn the_icns_holds_every_entry_and_a_consistent_length() {
        let icns = icns(&sources()).expect("icns");
        assert_eq!(&icns[..4], b"icns");
        assert_eq!(u32be(&icns, 4) as usize, icns.len());
        let mut at = 8;
        let mut kinds = Vec::new();
        while at < icns.len() {
            kinds.push(icns[at..at + 4].to_vec());
            assert_eq!(&icns[at + 8..at + 12], b"\x89PNG", "entry at {at} is a PNG");
            at += u32be(&icns, at + 4) as usize;
        }
        assert_eq!(at, icns.len());
        let expected: Vec<Vec<u8>> = ICNS_ENTRIES.iter().map(|(k, _)| k.to_vec()).collect();
        assert_eq!(kinds, expected);
    }

    /// Inside the plate (away from its anti-aliased rounded corners), the 16 and 24 px
    /// variants contain only the three logo colors, fully opaque: no blurred half pixels.
    #[test]
    fn the_small_variants_are_pixel_exact() {
        let s = sources();
        for (size, inset) in [(16u32, 3u32), (24, 4)] {
            let rgba = straight_rgba(&s.render(size).expect("render"));
            let mut colors = BTreeSet::new();
            for y in inset..size - inset {
                for x in 2..size - 2 {
                    let i = ((y * size + x) * 4) as usize;
                    colors.insert([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]);
                }
            }
            let expected: BTreeSet<[u8; 4]> = [
                [0x11, 0x18, 0x27, 255],
                [0x60, 0xA5, 0xFA, 255],
                [0xF1, 0xF5, 0xF9, 255],
            ]
            .into();
            assert_eq!(colors, expected, "{size} px");
        }
    }

    #[test]
    fn rendering_is_deterministic() {
        let s = sources();
        assert_eq!(ico(&s).expect("ico"), ico(&s).expect("ico"));
        assert_eq!(icns(&s).expect("icns"), icns(&s).expect("icns"));
    }

    #[test]
    fn the_variants_are_used_only_at_their_own_size() {
        let s = sources();
        assert!(std::ptr::eq(s.for_size(16), &s.px16));
        assert!(std::ptr::eq(s.for_size(24), &s.px24));
        for size in [32, 48, 64, 128, 256, 1024] {
            assert!(std::ptr::eq(s.for_size(size), &s.master), "{size}");
        }
    }
}
