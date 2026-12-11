# Lucide icon font

`lucide.ttf` is the icon font of the SyntaxDesk interface (ADR 0015). It is the unmodified
upstream file.

| | |
|---|---|
| Project | Lucide, <https://lucide.dev>, source <https://github.com/lucide-icons/lucide> |
| Package | npm `lucide-static` **1.89.0**, file `font/lucide.ttf` |
| npm integrity (sha512 of the package) | `bYYyGCTr49WMpv920sv8hs1YyQquQBi5gnNMfozJXJaSl4N2K7Qa0VYgOYXgar2rqZuIVy3vwB+JY7hXSOXmqw==` (verified 2026-12-10) |
| SHA-256 of `lucide.ttf` | `f340014d4734ef96b1b6fc062d9d91143f368093e4b8e467997f51346e47b3e5` |
| Size | 1,065,624 bytes |
| License | ISC (Lucide); the icons derived from Feather are MIT. Full text: [LICENSE](LICENSE), copied unchanged from the package. |

Redistribution: both licenses allow it with the copyright and permission notices included.
`LICENSE` sits next to the font in the repository, and the release's `THIRD-PARTY-NOTICES.html`
reproduces it (`about.hbs`).

The icons used, with their Lucide names and codepoints, are listed in
`crates/jsonfmt-gui/src/ui/icons.rs`. Its tests check every codepoint against this file
(each one has a non-empty glyph; the font has no glyph names, so the names come from `package/font/codepoints.json`) and pin the SHA-256 above, so a font update must
update this README, `about.hbs` and the codepoints together.

To update: `npm pack lucide-static@<version>`, compare the package integrity with
`npm view lucide-static@<version> dist.integrity`, copy `package/font/lucide.ttf` and
`package/LICENSE`, update the codepoints from `package/font/codepoints.json`, then run
`cargo test -p jsonfmt-gui`.
