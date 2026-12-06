# Installing JSON Formatter

JSON Formatter has two programs: the desktop app (`jsonfmt-gui`) and the command-line tool
(`jsonfmt`). The installation scripts install both for your user account, or only `jsonfmt`.
You can also download the packages yourself from the
[releases page](https://github.com/ZuhaibSohail163/jsonfmt/releases); see
[README.md](../README.md#installation).

The scripts are available from version **0.2.1**. Releases before 0.2.1 have no signed
`SHA256SUMS`, so the scripts refuse to install them.

| Platform | Script | Default: app + `jsonfmt` | `jsonfmt` only |
|---|---|---|---|
| macOS 11+ (Apple silicon, Intel) | `install.sh` | `~/Applications/JSON Formatter.app`, commands linked in `~/.local/bin` | `~/.local/bin/jsonfmt` |
| Linux x86_64 (glibc 2.35+) | `install.sh` | `~/.local/share/jsonfmt/`, menu entry, commands linked in `~/.local/bin` | `~/.local/bin/jsonfmt` |
| Windows 10/11 x64 | `install.ps1` | the release's per-user installer: `%LOCALAPPDATA%\JSON Formatter`, Start menu entry, one user PATH entry | `%LOCALAPPDATA%\Programs\jsonfmt`, one user PATH entry |

Neither script needs administrator rights or `sudo`. `install.sh` refuses to run as root.

## What the scripts check

Before anything is installed, the script:

1. downloads `SHA256SUMS` and `SHA256SUMS.sig` from the release;
2. checks that `SHA256SUMS.sig` is a valid signature of `SHA256SUMS` made with the **JSON
   Formatter release key** (ECDSA P-256 with SHA-256). The public key is written into the
   script itself, so a changed release on GitHub cannot bring its own key;
3. downloads the package for your system and checks its SHA-256 against the signed
   `SHA256SUMS`;
4. runs the downloaded `jsonfmt --version` (and `jsonfmt-gui --version`) and checks that they
   report the expected version.

If any check fails, the script stops and nothing is installed or changed. Downloads use HTTPS
only.

## Install on macOS or Linux

**Recommended: download the script, read it, then run it.**

```sh
curl -fsSLO https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.sh
less install.sh                 # read what it does
sh install.sh                   # interactive: shows the plan and asks before changing anything
```

One step (the same checks, but you run the script without reading it first):

```sh
curl -fsSL https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.sh | sh
```

Options (`sh install.sh --help`):

| Option | Environment variable | Meaning |
|---|---|---|
| `--cli-only` | `JSONFMT_CLI_ONLY=1` | install only the `jsonfmt` command |
| `--version X.Y.Z` | `JSONFMT_VERSION` | install this release (default: the latest) |
| `--bin-dir DIR` | `JSONFMT_BIN_DIR` | folder for the commands (default `~/.local/bin`) |
| `--app-dir DIR` | `JSONFMT_APP_DIR` | macOS: folder for the app (default `~/Applications`); Linux: folder for the program files (default `~/.local/share/jsonfmt`) |
| `-y`, `--yes` | `JSONFMT_INSTALL_YES=1` | unattended: no questions |
| `--remove-quarantine` |  | macOS: remove the quarantine attribute from the installed JSON Formatter app without asking ([below](#macos-gatekeeper-and-quarantine)) |
| `--keep-quarantine` |  | macOS: keep it and do not ask |
| `--uninstall` |  | remove what the script installed |

`GITHUB_TOKEN`, if set, is sent to GitHub only to raise the API rate limit when the script
looks up the latest version.

The script never edits shell profiles. If `~/.local/bin` is not on your `PATH`, it prints the
line to add, for example `export PATH="$HOME/.local/bin:$PATH"` in `~/.zshrc` or `~/.bashrc`.
If another `jsonfmt` comes first on your `PATH` (for example from Homebrew or the `.deb`
package), it tells you so.

On Linux the desktop app needs the usual desktop libraries, which every desktop installation
has (X11 or Wayland client libraries and xkbcommon; the list is in
[BUILD.md](../BUILD.md#linux-runtime-libraries)). Before installing the app, the script
checks for them; if any are missing it installs nothing and prints the command to add them, for
example `sudo apt install libxkbcommon-x11-0 libx11-xcb1`. It never runs `sudo` itself.
`--cli-only` needs none of them. Linux on arm64 and musl-based distributions have no build; the
script refuses them.

### macOS: Gatekeeper and quarantine

JSON Formatter is not notarized by Apple yet ([BUILD.md](../BUILD.md#code-signing-tasks-1054-1055-requires-credentials)). Since
0.2.1 the app carries an ad-hoc code signature, so macOS no longer says it is "damaged".
Unnotarized apps still need one confirmation on the first start, but only if macOS marked
the files as downloaded from the internet (the `com.apple.quarantine` attribute). Files that
`curl` downloads usually have no such mark, so the script mostly installs an app that opens
directly.

If the installed app does carry the mark:

- **interactive** run: the script asks whether to remove it from the installed
  `JSON Formatter.app` (default: no);
- `--remove-quarantine`: it removes it from the installed app without asking;
- `--keep-quarantine`, or an unattended run without either option: it keeps the mark and
  tells you how to open the app: start it once, then
  **System Settings → Privacy & Security → Open Anyway**.

The script removes the attribute only from the JSON Formatter files it has just installed and
verified (`xattr -dr com.apple.quarantine "~/Applications/JSON Formatter.app"`). It never
changes Gatekeeper settings (`spctl`), other apps or other files.

## Install on Windows

**Recommended: download the script, read it, then run it** (PowerShell, Windows PowerShell
5.1 or PowerShell 7):

```powershell
Invoke-WebRequest https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.ps1 -OutFile install.ps1
notepad install.ps1             # read what it does
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

`-ExecutionPolicy Bypass` applies to this one run only; it does not change your execution
policy.

One step (the same checks, but you run the script without reading it first):

```powershell
irm https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.ps1 | iex
```

With options in one step:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.ps1))) -CliOnly -Yes
```

| Option | Environment variable | Meaning |
|---|---|---|
| `-CliOnly` | `JSONFMT_CLI_ONLY=1` | install only `jsonfmt.exe` |
| `-Version X.Y.Z` | `JSONFMT_VERSION` | install this release (default: the latest) |
| `-InstallDir DIR` | `JSONFMT_INSTALL_DIR` | `-CliOnly` folder (default `%LOCALAPPDATA%\Programs\jsonfmt`) |
| `-Yes` | `JSONFMT_INSTALL_YES=1` | unattended: no questions |
| `-Uninstall` |  | remove what was installed |

The default installs through the release's per-user installer (`setup.exe /S`), the same one
you can run by hand; Windows lists it under **Settings → Apps**. With `-CliOnly` the script
copies `jsonfmt.exe` and adds its folder to your user PATH once. Open a new terminal
afterwards. The script tells you if PowerShell runs as administrator; that is not needed.

Windows SmartScreen may warn about the unsigned installer when you run it by hand. The script
runs it after checking the release signature and SHA-256; a file downloaded by the script
has no "downloaded from the internet" mark, so Windows usually shows no warning.

## Interactive and unattended runs

Without `--yes` / `-Yes`, the script shows what it will install and where, and asks before it
changes anything. With `--yes` / `-Yes` (or when there is no terminal, for example in a
provisioning script), it uses the defaults and asks nothing. On macOS the unattended default
keeps the quarantine attribute.

## Upgrade

Run the script again, with the same options as the first time. It replaces the installed
version with the latest one (or `--version` / `-Version`):

- the new version is downloaded, verified and test-run before the old one is touched, so a
  failed download or check leaves the old version working. On macOS and Linux the new files
  are also staged next to the old ones and swapped in by renaming. On Windows the per-user
  installer replaces the app in place, and `-CliOnly` copies the files over the old ones;
- no second PATH entry is added; on Windows, duplicate spellings of the same folder collapse
  into one entry;
- files the script did not install are never overwritten. If `~/.local/bin/jsonfmt` exists
  and was not installed by the script, it stops and asks you to remove or move it.

To switch between the app and `--cli-only` / `-CliOnly`, uninstall first.

The app also offers *Help → Check for updates* and `jsonfmt update`
([CLI.md](CLI.md#update-checks)); they show what to download but do not install.

## Your files and settings

JSON Formatter keeps no settings files. Installing, upgrading and uninstalling touch only the
paths in the table at the top and, on macOS/Linux, the install record
`~/.local/state/jsonfmt-install/receipt` (on Windows with `-CliOnly`: the
`.jsonfmt-install` marker in the install folder). Your JSON documents and other files are
never changed.

## Uninstall

| Installed with | Remove with |
|---|---|
| `install.sh` (macOS, Linux) | `sh install.sh --uninstall` (add the same `--bin-dir` / `--app-dir` if you used them) |
| `install.ps1` (Windows, app) | `.\install.ps1 -Uninstall`, or **Settings → Apps → JSON Formatter → Uninstall** |
| `install.ps1 -CliOnly` | `.\install.ps1 -Uninstall` (add `-InstallDir` if you used it) |

The uninstaller lists what it will remove and asks first (`--yes` / `-Yes` skips the
question). It removes only what the install record lists: the app, the command links, the
Linux menu entry, the Windows PATH entry and the record itself. Without the script, remove by
hand:

- macOS: `~/Applications/JSON Formatter.app`, `~/.local/bin/jsonfmt`, `~/.local/bin/jsonfmt-gui`,
  `~/.local/state/jsonfmt-install/`;
- Linux: `~/.local/share/jsonfmt/`, `~/.local/bin/jsonfmt`, `~/.local/bin/jsonfmt-gui`,
  `~/.local/share/applications/io.github.zuhaibsohail163.jsonfmt.desktop`,
  `~/.local/state/jsonfmt-install/`;
- Windows: Settings → Apps for the app; for `-CliOnly` delete
  `%LOCALAPPDATA%\Programs\jsonfmt` and remove it from your user PATH
  (Settings → System → About → Advanced system settings → Environment Variables).

## Verify a download by hand

Package names from 0.2.1: `jsonfmt-<version>-<platform>…` (desktop app with the CLI) and
`jsonfmt-cli-<version>-<platform>…` (CLI only), for example `jsonfmt-0.2.1-win-x64-setup.exe`,
`jsonfmt-0.2.1-osx-arm64.dmg`, `jsonfmt-cli-0.2.1-linux-x64.tar.gz`
([BUILD.md](../BUILD.md#release-assets)). The installation scripts themselves are not release
files; get them from the repository as shown above.

Every release from 0.2.1 has `SHA256SUMS`, `SHA256SUMS.sig` and the public key
`jsonfmt-release-signing.pub.pem`. Compare the key with the one in the repository
([`packaging/release-signing/`](../packaging/release-signing/README.md))
rather than trusting the copy on the release page. Its SHA-256 fingerprint is
`cafb5a516eaa3bf45702a07dc361bc1824189fa4cef64b1f5e8f8b3cac1280d6`
(`openssl pkey -pubin -in jsonfmt-release-signing.pub.pem -outform DER | sha256sum`). Then:

```sh
openssl dgst -sha256 -verify jsonfmt-release-signing.pub.pem -signature SHA256SUMS.sig SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS        # macOS: shasum -a 256 --check --ignore-missing SHA256SUMS
```

The first command must print `Verified OK`. On Windows, `Get-FileHash <file> -Algorithm SHA256`
shows the SHA-256 to compare with `SHA256SUMS`. GitHub build provenance can be checked too:
`gh attestation verify <file> --repo ZuhaibSohail163/jsonfmt`
([BUILD.md](../BUILD.md#verifying-a-download)).
