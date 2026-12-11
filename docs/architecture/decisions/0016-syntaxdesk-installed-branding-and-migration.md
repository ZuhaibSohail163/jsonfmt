# 0016. SyntaxDesk preferences, installed branding and the JSON Formatter migration

- **Status:** Accepted (Phase 4 of the SyntaxDesk modernization, approved by the maintainer 2026-12-11)
- **Date:** 2026-12-11
- **Related:** ADR 0015 (design system), ADR 0013 (install scripts), ADR 0012 (update checks),
  [packaging/nsis/README.md](../../../packaging/nsis/README.md), [PRIVACY.md](../../PRIVACY.md),
  [GUI.md](../../GUI.md#preferences-v030)

## Context

v0.3.0 publishes the desktop app as **SyntaxDesk**. v0.2.x was published as *JSON Formatter*
(Windows: `%LOCALAPPDATA%\JSON Formatter`, Installed apps entry "JSON Formatter"; macOS:
`JSON Formatter.app`; Debian package `json-formatter`). Three things are new:

1. The app remembers a few preferences between sessions (it kept none before).
2. The platform icons, the Windows executable resources and every installed name show SyntaxDesk.
3. The product name feeds the Windows install folder and registry keys, so an upgrade would
   otherwise leave JSON Formatter installed next to SyntaxDesk, with two `jsonfmt` on PATH.

Constraints: no new runtime dependency, no TOML parser, `unsafe_code = "forbid"`, identifiers
stay (crates, executables, repository, update URL, bundle id, WinGet id, Debian package name,
Homebrew token, desktop-file id, artifact names, signing).

## Decision

1. **Preferences** (`crates/jsonfmt-gui/src/preferences.rs`). Exactly six values: theme,
   default indentation (1–16 spaces or tab), sort keys, CSV formula safety, sidebar
   collapsed, split position. One small file, `settings.toml`, in the per-user configuration
   folder (`%APPDATA%\SyntaxDesk`, `~/Library/Application Support/SyntaxDesk`,
   `$XDG_CONFIG_HOME/syntaxdesk` or `~/.config/syntaxdesk`). It is a `key = value` subset of
   TOML that the app writes and reads by hand: no parser dependency. Reading is bounded
   (16 KiB), happens once before the window opens (no theme flash), and is tolerant: unknown
   keys are ignored, an invalid value falls back to its default, anything unreadable gives
   the defaults plus a status message. Writing is debounced (400 ms) and runs off the UI
   thread through `write_output_file` (temp file in the same folder, then replace), so a
   failed save keeps the previous file. A shared generation counter drops a save that is
   older than one already written, and closing the window saves first. Layout changes forced
   by a narrow window never overwrite the remembered sidebar state. Documents, results,
   paths, queries, clipboard contents and comparison inputs are never stored.
2. **Icons and executable resources.** `assets/icons/` is regenerated from the approved
   `assets/brand/` SVGs with `tools/icon-gen`. `crates/jsonfmt-gui/build.rs` embeds the icon
   and a VERSIONINFO block (product SyntaxDesk, original file name `jsonfmt-gui.exe`) using
   the build-only crate `embed-resource` (MIT). It adds nothing to the program and does
   nothing on other targets.
3. **Packaging metadata.** `product-name = "SyntaxDesk"`. The Debian package name is pinned
   to the published `json-formatter` (cargo-packager would otherwise derive a new one); the
   desktop entry file stays `jsonfmt-gui.desktop` because it comes from the binary name.
   The macOS bundle becomes `SyntaxDesk.app` with the same bundle identifier.
4. **Windows installer.** A copy of the cargo-packager 0.11.8 NSIS template
   (`packaging/nsis/`, MIT) with five marked changes: after a successful and complete install (every file and
   registry value written), remove the JSON Formatter v0.2.x installation, but only one that matches exactly what that
   installer wrote, by running its own uninstaller at a path the installer builds; the
   shortcuts carry no explicit AppUserModelID; the uninstaller shows the app icon; the page-header
   artwork sits at the right (the welcome and header artwork is generated from the logo). Any
   failure keeps the new installation and tells the user what is left. The uninstaller never
   deletes the preferences.
5. **Scripts and updater.** `install.ps1` knows both Windows folders; `install.sh` installs
   `SyntaxDesk.app` and replaces a `JSON Formatter.app` it installed before; the update
   instructions in `jsonfmt-core` name SyntaxDesk. Detection was already layout-based.

## Alternatives considered

- **Keep the product name "JSON Formatter" for packaging only.** Avoids the migration, but
  Start menu, Installed apps, the macOS app and the launcher would keep the old name.
- **Run the old `UninstallString` from the registry.** Simpler, but it executes whatever a
  registry value says; building the path ourselves and comparing is safer.
- **Set the AppUserModelID in the app.** Needs a Win32 call and `unsafe`, which the workspace
  forbids. Removing the ID from the shortcuts gives consistent grouping without code.
- **A TOML crate (`toml`, `basic-toml`).** Not needed for six flat values, and the file must be
  read before the window opens with strict size limits.
- **Store preferences in the registry / `NSUserDefaults`.** Platform-specific code for no gain;
  a file is easier to inspect, back up and reset.

## Consequences

- The app now writes one file in the user's configuration folder (PRIVACY.md updated).
- The Windows installer template is ours to maintain when cargo-packager is upgraded
  (procedure in `packaging/nsis/README.md`).
- Downgrading to v0.2.x gives two side-by-side installations on Windows.
- A taskbar pin of v0.2.x stops working after the upgrade; the user pins SyntaxDesk again.
- `embed-resource` adds build-time crates (`toml`, `vswhom`, `winreg` …) on Windows only.
