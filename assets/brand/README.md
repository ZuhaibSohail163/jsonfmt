# SyntaxDesk brand assets

| File | What |
|---|---|
| `syntaxdesk.svg` | **Master logo** ("Structured": navy plate `#111827`, braces `#60A5FA`, code lines `#F1F5F9`), approved 2026-12-10. Every icon is rendered from it, except at 16 and 24 px. |
| `syntaxdesk-16.svg` | Pixel-aligned 16 px variant (1 px braces and lines on whole pixels) |
| `syntaxdesk-24.svg` | Pixel-aligned 24 px variant (2 px braces and lines on whole pixels) |

The master is the approved SVG with only the attributes of the web page it came from removed
(`font-family`, `style`, `data-d-component`, fixed width and height); geometry and colors are
unchanged. The small variants keep its proportions: braces with a centre point, three lines,
the middle one shorter, all ending at the same right edge.

## Regenerating the platform icons

`tools/icon-gen` (development only; ADR 0015) renders the icons. From the repository root:

```sh
cargo run --release --locked --manifest-path tools/icon-gen/Cargo.toml -- --out assets/icons --preview
cargo test --release --locked --manifest-path tools/icon-gen/Cargo.toml
```

It writes `icon-{32,64,128,256,512,1024}.png`, `icon.ico` (16, 24, 32, 48, 64, 128, 256 px),
`icon.icns` (16 to 1024 px including @2x), `icon-64.rgba` (window icon) and, with
`--preview`, `preview.png` (all sizes on dark and light backgrounds, and the 16/24 px variants
magnified next to a plain downscale of the master). The output is byte-for-byte reproducible
with the committed `tools/icon-gen/Cargo.lock`. Delete `preview.png` afterwards; it is not an
application asset.

The same run writes the **Windows installer artwork**: `installer-sidebar.bmp` (164×314,
welcome and finish pages) and `installer-header.bmp` (150×57, the header of the other pages,
shown at the right), uncompressed 24-bit bitmaps as the NSIS Modern UI expects. They show the
logo above unchanged on the Midnight Dark background `#0D1117`, the name "SyntaxDesk" in
`#E6EDF3` and, on the sidebar, the tagline in `#8B949E`. The name is set in Segoe UI Semibold,
so run the generator on Windows: elsewhere it stops with an error rather than write artwork in
a different font. With `--preview` it also writes `installer-preview.png`, a sketch of both
installer pages (kept as [`assets/design/installer-artwork-preview.png`](../design/installer-artwork-preview.png)).
cargo-packager reads the bitmaps through `sidebar-image` and `header-image` in
`crates/jsonfmt-gui/Cargo.toml`; delete `installer-preview.png` from `assets/icons` afterwards.

**Status (Phase 4, 2026-12-11):** the maintainer approved the previews
([`assets/design/logo-preview.png`](../design/logo-preview.png)), and `assets/icons/` now holds
the generated SyntaxDesk set (PNG 32–1024, `icon.ico` with 16–256 px, `icon.icns`,
`icon-64.rgba`). The `preview.png` from that run was byte-identical to the approved preview.
The icon is embedded in `jsonfmt-gui.exe` by `crates/jsonfmt-gui/build.rs` and used by the
installer ([packaging/nsis/](../../packaging/nsis/README.md)). The logo as received is kept
unchanged in [`assets/design/`](../design/README.md).
