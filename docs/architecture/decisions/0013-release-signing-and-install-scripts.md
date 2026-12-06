# 0013. Release signing key and installation scripts

- **Status:** Accepted (design chosen by the maintainer 2026-12-05: release key, app + CLI or
  CLI only, a 0.2.1 packaging release). Native runs on macOS and Linux are pending (see
  Consequences).
- **Date:** 2026-12-05
- **Related:** tasks 1118–1120; ADR 0009 (dependencies), 0012 (update checking, task 1117);
  [BUILD.md](../../../BUILD.md#release-signing-key-adr-0013), [docs/INSTALL.md](../../INSTALL.md)

## Context

v0.2.0 shipped unsigned under the approved Gate 4 waiver. Users installing on macOS reported
problems. cargo-packager's app bundle has no code signature over the whole bundle, so a
browser download is reported as "damaged" with no *Open Anyway*. The `.dmg` also shows a
licence prompt. There was no scripted installation on any platform, so users had to pick
assets, check SHA-256 by hand and set up `PATH` themselves.

Developer ID signing, notarization and Authenticode certificates (tasks 1054, 1055) are still
not available. Without them the only integrity evidence on a release was `SHA256SUMS`. That
proves integrity but not origin, because it comes from the same place as the packages
(ADR 0012, item 5).

## Decision

1. **A project release key signs `SHA256SUMS`.** ECDSA P-256 with SHA-256, DER signature,
   made with `openssl dgst -sha256 -sign`, as the maintainer's other project does. The private
   key is the secret `JSONFMT_RELEASE_SIGNING_KEY` of the **`release` environment** (required
   reviewer, deployments from `main` only), not a repository secret, which any workflow run on
   any branch could read. Only the dedicated `sign` job uses that environment (since ADR 0014 in
   `release-sign.yml`, which runs from `main`); it
   receives only `SHA256SUMS` (made after the final packages, including the macOS ad-hoc
   signatures), runs no release binary, and passes the secret only to its signing step. Pull
   requests, also from forks, never get it. `scripts/sign-release.sh` writes the key to
   a private temp file, never prints it, and refuses a key whose public half differs from the
   committed `packaging/release-signing/jsonfmt-release-signing.pub.pem`. Each release gains two
   files, `SHA256SUMS.sig` and `jsonfmt-release-signing.pub.pem`, giving 14 in total. They are
   not listed in `SHA256SUMS`, so the provenance attestation subjects (the 10 packages) are
   unchanged. `assemble` verifies the 12 unsigned files (`--complete --unsigned`); the draft job
   (in `release-sign.yml` since ADR 0014) and the publish workflow verify the 14-file set and the signature against the
   committed key.
2. **The trust anchor travels with the installer, not the release.** `install.sh` and
   `install.ps1` embed the public key between `BEGIN/END JSONFMT RELEASE KEY` markers. Only
   `scripts/release-signing-key.sh` writes it there. Tests fail if an embedded copy differs from
   the committed file. A compromised release cannot bring its own key.
3. **Installation scripts, run by the user, outside the app.** Defaults are per user with no
   elevation:
   - macOS: the app in `~/Applications`, commands linked in `~/.local/bin`.
   - Linux: the portable archive in `~/.local/share/jsonfmt`, a desktop entry, and commands
     linked in `~/.local/bin`.
   - Windows: the existing per-user NSIS installer run with `/S`, which already manages its
     one user PATH entry; with `-CliOnly`, `jsonfmt.exe` in `%LOCALAPPDATA%\Programs\jsonfmt`
     with one de-duplicated user PATH entry.

   The order is: verify the signature, verify the SHA-256, test-run `--version`, then change
   files. The scripts:
   - record what they installed, replace only their own files, and uninstall only those;
   - never edit shell profiles;
   - support interactive and unattended (`--yes` / `-Yes`) runs;
   - document download-and-review before the one-step `curl | sh` / `irm | iex` forms.

   On Linux, `install.sh` checks that the GUI's run-time libraries are present before
   installing the app and, if not, prints the `apt`/`dnf` command for the user to run; it never
   runs `sudo` itself.

   They are not the in-app automatic installation of task 1117: the app still never downloads,
   replaces or runs update files (ADR 0012 unchanged).
4. **macOS: ad-hoc signature, consent-based quarantine removal.**
   - `scripts/package-dmg.sh` signs the bundle ad hoc (`codesign --sign -`, inside out, no
     `--timestamp`, which cargo-packager 0.11.8 would always add) and builds the `.dmg` with
     `hdiutil`, without a licence prompt.
   - `install.sh` removes `com.apple.quarantine` only from the JSON Formatter app it has just
     installed and verified, and only with `--remove-quarantine` or an interactive "yes"
     (default no). Unattended runs keep it and print the *Open Anyway* steps.
   - Gatekeeper settings are never changed.
. **Release asset names (from 0.2.1).** Names carry a short platform name instead of the Rust
   target triple, as many projects do (`jsonfmt-<v>-win-x64-setup.exe`,
   `jsonfmt-cli-<v>-osx-arm64.tar.gz`; BUILD.md "Release assets"). The update check keeps the
   old names for releases up to 0.2.0.
7. **Declared Linux run-time dependencies.** The `.deb` lists the libraries the GUI loads with
   `dlopen` (X11, xkbcommon, Wayland client), which cargo-packager cannot detect. A clean
   `ubuntu:22.04` container test in `release.yml` installs only the declared Depends.

## Consequences

- The Gate 4 waiver stays: an ad-hoc signature is not a Developer ID signature. Gatekeeper
  still treats the app as unnotarized, and Windows SmartScreen still warns when the installer
  is run by hand.
- Install scripts downloaded before a key rotation reject releases signed with the new key.
  **Key rotation:** run `release-signing-key.sh <new path> --rotate`, update the environment
  secret, commit the new public key and scripts, and say so in the release notes. Users must
  download the new script. If the key leaks, delete the secret at once, check recent releases,
  rotate and publish a notice (BUILD.md, "Compromise"). There is no revocation list: an old
  install script keeps trusting the old key, which is the accepted residual risk of embedding
  the anchor.
- Releases before 0.2.1 cannot be installed with the scripts (no signature).
- The release workflow needs a reviewer approval for every run that reaches `sign`, also for
  release candidates.
- Verified on Windows (2026-12-05): `install.ps1` signature checks against openssl-made
  signatures, PATH helpers and refusals in PowerShell 5.1 and 7; `install.sh` and the signing
  tools with fake platform tools in Git Bash. Not yet run natively: macOS (`hdiutil`, ad-hoc
  `codesign`, quarantine, `/bin/sh`), Linux, and the real-package end-to-end tests. CI and the
  release workflow run them, but they count as verified only after a passing run.
