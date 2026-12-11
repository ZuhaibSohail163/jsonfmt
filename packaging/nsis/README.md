# Windows installer template

`installer.nsi` is the NSIS template cargo-packager uses for `jsonfmt-<version>-win-x64-setup.exe`
(`template` in `[package.metadata.packager.nsis]`, `crates/jsonfmt-gui/Cargo.toml`). It is a
copy of **cargo-packager 0.11.8** `src/package/nsis/installer.nsi`, released under the MIT
license ([LICENSE-cargo-packager-MIT](LICENSE-cargo-packager-MIT)). Every change is marked
`SyntaxDesk:` in the file, and there are five of them. Decision record:
[ADR 0016](../../docs/architecture/decisions/0016-syntaxdesk-installed-branding-and-migration.md).

| Change | Why |
|---|---|
| Section `MigrateLegacyInstall`, after `Install` | Removes the JSON Formatter v0.2.x installation that SyntaxDesk replaces |
| `ClearErrors` / `$InstallIncomplete` in `Install` | The migration runs only after an install that wrote every file and registry value |
| Shortcuts without an explicit AppUserModelID | Every launch path groups under one taskbar button (see below) |
| `MUI_UNICON` = the installer icon | The uninstaller shows the SyntaxDesk icon too |
| `MUI_HEADERIMAGE_RIGHT` | The page-header artwork (logo and name) sits at the right of the page title |

Nothing else differs from upstream. In particular the uninstaller has no "delete app data"
option (no `appdata-paths` is configured), so the preferences in `%APPDATA%\SyntaxDesk` survive
uninstall and upgrades (docs/PRIVACY.md).

## Upgrade from JSON Formatter v0.2.x

v0.2.0 and v0.2.1 were published as **JSON Formatter**: per-user install in
`%LOCALAPPDATA%\JSON Formatter`, Installed apps entry `HKCU\...\Uninstall\JSON Formatter`,
Start menu folder "JSON Formatter", that folder in the user PATH. SyntaxDesk installs into
`%LOCALAPPDATA%\SyntaxDesk` with its own entry, so the old installer's in-place upgrade check
does not see it. Sequence:

1. The normal install runs completely: files, `uninstall.exe`, the Installed apps entry, the
   Start menu shortcut and the user PATH entry for `%LOCALAPPDATA%\SyntaxDesk` (section
   `AddToPath`, which never adds an entry twice).
2. `MigrateLegacyInstall` reads `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\JSON Formatter`.
   No entry: done. If step 1 could not write every file or registry value, it stops here and keeps the old
   installation (see below). Otherwise the installation is removed **only if all of these hold**:
   - `DisplayName` is `JSON Formatter` and `Publisher` is `Zuhaib Sohail`;
   - `InstallLocation` is exactly `%LOCALAPPDATA%\JSON Formatter` (quoted or not), the folder
     v0.2.x always used unless the user picked another one;
   - `UninstallString` is exactly `"%LOCALAPPDATA%\JSON Formatter\uninstall.exe"`;
   - `uninstall.exe`, `jsonfmt-gui.exe` and `jsonfmt.exe` exist in that folder;
   - SyntaxDesk was not installed into that same folder.
3. It runs `"<that folder>\uninstall.exe" /S _?=<that folder>`. The path is built by the
   installer from `%LOCALAPPDATA%`; the registry's `UninstallString` is only compared, never
   executed. The old uninstaller removes its files, shortcuts, Installed apps entry and its
   own PATH entry, so the user PATH ends with exactly one entry, `%LOCALAPPDATA%\SyntaxDesk`,
   and new terminals run the new `jsonfmt`.
4. It checks the result: exit code 0, the Installed apps entry gone, `jsonfmt.exe` and
   `jsonfmt-gui.exe` gone. Then it deletes `uninstall.exe` (an uninstaller started with `_?=`
   cannot delete itself), removes the folder with a plain `RMDir` (only if empty), and deletes
   the install-location value `HKCU\Software\Zuhaib Sohail\JSON Formatter` (the key only if
   empty).

The installer stops an old `jsonfmt-gui.exe` that is still running before it copies files
(upstream `CheckIfAppIsRunning`; the program name did not change), so step 3 does not fail on
a running app.

### Failure handling

| Situation | Result |
|---|---|
| No JSON Formatter installation | Nothing happens |
| SyntaxDesk could not write all of its files (for example a file in use: a **silent** install skips such a file, still exits 0 and only sets the NSIS error flag; checked on 2026-12-11 with a minimal NSIS script) | The old installation is kept and keeps working; a warning asks to close both apps and run the installer again |
| Unexpected details (other folder, publisher, uninstaller path or missing files) | Nothing is removed; a message (and the install log) says it stays installed next to SyntaxDesk and how to remove it in Settings → Apps |
| The old uninstaller fails or leaves `jsonfmt.exe` / `jsonfmt-gui.exe` behind | SyntaxDesk stays fully installed; a warning names the folder, says to remove "JSON Formatter" in Settings → Apps (or delete the folder), and that until then a new terminal may still run the old `jsonfmt` (its PATH entry comes first) |
| Silent install (`/S`) | Same decisions; the messages go to the install log only |

Files the old installer did not create (for example a user's notes in that folder) are never
deleted: there is no recursive delete anywhere in this section.

### Downgrade and recovery

- **Downgrade** (running a v0.2.x setup after SyntaxDesk): the old installer does not know
  SyntaxDesk, so both are installed side by side, each with its own Start menu entry, Installed
  apps entry and PATH entry. Remove the one you do not want in Settings → Apps.
- **Recovery** after a failed removal: close running copies of JSON Formatter, then uninstall
  "JSON Formatter" in Settings → Apps. If it is no longer listed, delete
  `%LOCALAPPDATA%\JSON Formatter` and remove that folder from the user PATH (Settings → System →
  About → Advanced system settings → Environment Variables). Running the SyntaxDesk setup again
  repairs SyntaxDesk itself.
- Preferences (`%APPDATA%\SyntaxDesk\settings.toml`) are not touched by any of these steps.

## Taskbar grouping (AppUserModelID)

Upstream stamps `io.github.zuhaibsohail163.jsonfmt` as the AppUserModelID on the Start menu and
desktop shortcuts, but the app never sets an ID for its own process. A window started from such
a shortcut takes the shortcut's ID; a window started any other way (`jsonfmt-gui FILE` in a
terminal, "Open with", Explorer) gets an ID Windows derives from the executable path, and can
show up as a second taskbar button next to a pinned one. v0.2.x behaves like this. Without the
explicit ID, every launch path uses the path-derived ID, so pinned, Start menu and running
windows share one button. Setting the ID in the app instead would need a Win32 call and
`unsafe` code, which the workspace forbids (`unsafe_code = "forbid"`).

A taskbar pin of v0.2.x points to `%LOCALAPPDATA%\JSON Formatter\jsonfmt-gui.exe` and stops
working once that is removed; pin SyntaxDesk again. Status: **not yet verified on a real
desktop** (needs an interactive Windows session on a disposable machine).

## Tests

- `scripts/test-installer-migration-windows.ps1`: upgrade from the published v0.2.1 setup
  (SHA-256 pinned), unexpected folder, unexpected publisher, a failing old uninstaller,
  reinstall, uninstall keeping the preferences. It installs software, so it refuses to run
  outside GitHub Actions unless `-DisposableMachine` is given. CI job `installer-windows`.
- `scripts/smoke-installer-windows.ps1`: fresh install, PATH, CLI, GUI launch, reinstall,
  uninstall (CI and release workflow).
- `crates/jsonfmt-gui/tests/resources.rs`: the packager configuration keeps the identifiers and
  uses this template and the icons; the executable embeds the icon and version information.

## Updating cargo-packager

When `cargo-packager` is upgraded (CI installs it with `--version 0.11.8 --locked`):

1. Diff the new upstream `src/package/nsis/installer.nsi` against 0.11.8.
2. Apply the upstream changes to `installer.nsi`, keeping the five `SyntaxDesk:` blocks.
3. Update the version here and in the header of `installer.nsi`, and the license copy if
   upstream changed it.
4. Build an installer (`cargo packager -p jsonfmt-gui --release --formats nsis`) and run the
   migration test on a disposable runner.
