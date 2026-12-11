# 0015. SyntaxDesk design system, icons and logo assets

- **Status:** Accepted (Phase 1 of the SyntaxDesk modernization, approved by the maintainer 2026-12-10)
- **Date:** 2026-12-10
- **Related:** [DESIGN_SYSTEM.md](../../DESIGN_SYSTEM.md), [GUI.md](../../GUI.md),
  [assets/brand/README.md](../../../assets/brand/README.md), ADR 0010 (GUI structure)

## Context

v0.3.0 renames the desktop application to **SyntaxDesk** and gives it a new shell (sidebar,
workspace, panels, status bar) following the approved reference design "UI2". The current GUI
styles widgets one by one with iced's built-in Light/Dark themes, has no icons, and its
platform icons come from a hand-written renderer. Constraints: stay on iced 0.14, no web
runtime, no unnecessary dependencies, offline, no change to `jsonfmt-core` or the CLI.

## Decision

1. **Tokens.** `crates/jsonfmt-gui/src/theme/mod.rs` holds the color tokens of two themes,
   *Midnight Dark* and *Cloud Light*, with the approved values unchanged. Where an approved
   color is too faint for **text** on one of the three surfaces, a separate `*_text` token
   carries a readable shade (accent, success, warning, error), and the primary button's hover
   fill is darker than the approved hover color, whose white label would be 3.7:1. The theme
   follows the OS when "System" is chosen (iced 0.14 `system::theme_changes`, wired in Phase 2).
2. **Shared styles.** `theme/styles.rs` is the only place that styles widgets: buttons
   (primary, secondary, ghost, sidebar row, tab), containers (panel, panel header, status bar,
   dialog, tooltip), text, text fields, drop-downs and their menus, check boxes, editors,
   scrollbars, separators. Each function reads the tokens of the theme it receives.
3. **Metrics and fonts.** A 4 px spacing grid, 32 px controls, 6 px radius, 220 px sidebar.
   Native fonts only: Segoe UI / Consolas on Windows, Helvetica Neue / Menlo on macOS, the
   desktop defaults on Linux. No text font is bundled.
4. **Icons.** The Lucide icon font (lucide-static 1.89.0, ISC, Feather-derived icons MIT) is
   bundled unmodified as `assets/fonts/lucide/lucide.ttf` and used as text glyphs
   (`ui/icons.rs`); no SVG renderer or icon crate. Icon-only buttons are built by
   `icon_button`, which requires a tooltip label.
5. **Logo assets.** `assets/brand/syntaxdesk.svg` (the approved "Structured" logo) is the
   master; `syntaxdesk-16.svg` and `syntaxdesk-24.svg` are hand-aligned to the pixel grid.
   `tools/icon-gen` (development only, its own Cargo workspace, `resvg`) renders every
   platform icon from them reproducibly. Its dependencies never reach the application.
6. **Editor line numbers: deferred.** iced 0.14's `text_editor` exposes the line count and the
   cursor position (`Content::line_count`, `Content::cursor`) but not its scroll offset or its
   wrapped (visual) lines; only mouse-wheel scrolling is reported, as `Action::Scroll`, while
   scrolling caused by typing, selection or cursor keys is not. A line-number gutter beside the
   editor would therefore drift, and with line wrapping (which must stay) one logical line can
   cover several rows. A reliable gutter needs a custom editor widget, which is out of scope.
   The status bar shows the line count and the cursor's line and column instead (column
   converted from the editor's byte index to characters; computed when the cursor moves).

## Consequences

- A token change restyles the whole application; tests pin the approved values and every
  text/surface pair (WCAG AA 4.5:1 for text, 3:1 for icons, status marks and focus rings),
  including the existing syntax colors on the new editor backgrounds (one light-theme syntax
  color, numbers, was darkened from `#098658` to `#00704A` for this).
- The Lucide font adds about 1.07 MB to the GUI binary once the shell uses it (Phase 2).
  Subsetting would cut this to a few kilobytes but needs a font subsetting tool; see the
  open decision in IMPLEMENTATION_STATUS.md.
- The font file is pinned by SHA-256 in a test; updating it means updating its README, the
  notices (`about.hbs`) and the codepoint table together.
- Accessibility limits of iced 0.14 remain (no screen-reader API, no Tab focus for buttons);
  the design system makes no compliance claim beyond the measured contrast.
- `tools/icon-gen` is not built by the quality gate; it has its own tests
  (`cargo test --manifest-path tools/icon-gen/Cargo.toml`).
