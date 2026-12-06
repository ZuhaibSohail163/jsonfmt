#!/usr/bin/env bash
# Prints the GitHub release notes for VERSION (X.Y.Z): the CHANGELOG.md section
# "## [X.Y.Z]" (without its heading), followed by installation, the download table,
# verification and the signing status. Used by .github/workflows/release.yml for the draft
# release body; review and edit the draft before publishing.
# Asset names: BUILD.md "Release assets" (from 0.2.1: jsonfmt-<v>-<platform>…).
# Usage: bash scripts/release-notes.sh <version> > notes.md
set -euo pipefail
cd "$(dirname "$0")/.."
v="${1:?version required}"; v="${v#v}"; v="${v%%-*}"
repo_url="https://github.com/ZuhaibSohail163/jsonfmt"
raw_url="https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main"

section="$(awk -v h="## [$v]" 'index($0, h) == 1 {on=1; next} on && /^## / {exit} on {print}' CHANGELOG.md)"
[[ -n "${section//[[:space:]]/}" ]] || { echo "CHANGELOG.md has no '## [$v]' section" >&2; exit 1; }
# Drop leading blank lines; make repository-relative links absolute (a release
# body is not rendered relative to the repository).
printf '%s\n' "$section" | sed -e '/./,$!d' \
  -e "s#](\(docs/[^)]*\|[A-Z_]*\.md[^)]*\))#]($repo_url/blob/main/\1)#g"

cat <<EOF

## Install with a script (recommended)

The install scripts download the right file for your computer, check its signature and SHA-256
before changing anything, and install for your user only (no administrator rights). Download
the script, read it, then run it:

\`\`\`bash
# macOS and Linux
curl -fsSLO $raw_url/install.sh
less install.sh
sh install.sh                    # --cli-only for just the jsonfmt command; --help for options
\`\`\`

\`\`\`powershell
# Windows (PowerShell)
Invoke-WebRequest $raw_url/install.ps1 -OutFile install.ps1
notepad install.ps1
powershell -ExecutionPolicy Bypass -File .\\install.ps1      # -CliOnly for just jsonfmt; -Help
\`\`\`

On macOS the script asks before removing the download quarantine mark from the installed
JSON Formatter app only (or use \`--remove-quarantine\`); Gatekeeper stays on. Upgrade by running
the script again; remove with \`--uninstall\` / \`-Uninstall\`. Details, one-step forms and manual
installation: [docs/INSTALL.md]($repo_url/blob/main/docs/INSTALL.md).

## Downloads

Every desktop download also contains the headless \`jsonfmt\` CLI. The CLI archives contain only
\`jsonfmt\` and need no display or GUI libraries.

| Platform | Desktop app + CLI | CLI only |
|---|---|---|
| Windows 10/11 x64 | \`jsonfmt-$v-win-x64-setup.exe\` (per-user installer; adds \`jsonfmt\` to PATH) or \`jsonfmt-$v-win-x64-portable.zip\` | \`jsonfmt-cli-$v-win-x64.zip\` |
| Linux x86_64 (glibc 2.35+, e.g. Ubuntu 22.04+) | \`jsonfmt-$v-linux-x64.deb\` or \`jsonfmt-$v-linux-x64-portable.tar.gz\` | \`jsonfmt-cli-$v-linux-x64.tar.gz\` |
| macOS 11+ Apple Silicon | \`jsonfmt-$v-osx-arm64.dmg\` | \`jsonfmt-cli-$v-osx-arm64.tar.gz\` |
| macOS 11+ Intel | \`jsonfmt-$v-osx-x64.dmg\` | \`jsonfmt-cli-$v-osx-x64.tar.gz\` |

Also attached: \`SHA256SUMS\` (SHA-256 of the 10 packages), \`SHA256SUMS.sig\` (its signature),
\`jsonfmt-release-signing.pub.pem\` (the public key, for reference) and \`manifest.json\` (every
package with its kind, target, platform, size and SHA-256). Asset names changed in 0.2.1; 0.2.0 used
\`jsonfmt-gui-0.2.0-<target triple>…\`.

## Verify your download

\`\`\`bash
sha256sum --check --ignore-missing SHA256SUMS             # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS         # macOS
\`\`\`

\`\`\`powershell
(Get-FileHash .\\jsonfmt-cli-$v-win-x64.zip -Algorithm SHA256).Hash.ToLower()
# compare with the matching line in SHA256SUMS
\`\`\`

\`SHA256SUMS\` detects a damaged or altered download. Two further checks show where it came from:

- **Release signature:** \`SHA256SUMS.sig\` is an ECDSA P-256 signature of \`SHA256SUMS\` made with
  the JSON Formatter release key. Check it against the key **from the repository**, not only the
  copy attached here (an attacker who could replace the files could replace that copy too):
  \`\`\`bash
  curl -fsSLO $raw_url/packaging/release-signing/jsonfmt-release-signing.pub.pem
  openssl dgst -sha256 -verify jsonfmt-release-signing.pub.pem -signature SHA256SUMS.sig SHA256SUMS
  \`\`\`
  The install scripts carry this key and do this check for you.
- **Build provenance:** each of the 10 packages has a signed GitHub attestation showing it was
  built by this repository's release workflow. \`SHA256SUMS\`, \`SHA256SUMS.sig\`, \`manifest.json\`
  and the public key are not attested themselves. With the [GitHub CLI](https://cli.github.com):
  \`\`\`bash
  gh attestation verify jsonfmt-cli-$v-linux-x64.tar.gz --repo ZuhaibSohail163/jsonfmt
  \`\`\`

## Updating

\`jsonfmt update --check\` or *Help → Check for updates…* in the app compares your version with
the newest release and shows the matching download and steps. Nothing is checked in the background
and nothing is installed automatically. Running the install script again also upgrades.

## Not code-signed by Apple or Microsoft

The release signature above proves that the files come from this project, but your operating
system does not check it. The programs are **not Authenticode-signed (Windows) or Developer
ID-signed and notarized (macOS)**, so the first launch can still show a warning. Verify the
download first, then allow only that program. Never turn off SmartScreen or Gatekeeper as a whole.

- **Windows:** SmartScreen may show "Windows protected your PC" for the installer or for
  programs from a downloaded \`.zip\`. Choose *More info → Run anyway* only for a verified file.
- **macOS:** the app has an ad-hoc code signature (an integrity seal, not a publisher identity),
  which should let macOS offer *Open Anyway* instead of reporting it as "damaged". Gatekeeper still blocks an app downloaded with a
  browser on first launch: open it once, then use *System Settings → Privacy & Security → Open
  Anyway* (macOS 15 and later; Control-click → *Open* no longer works). The install script can
  instead remove the quarantine mark from the installed app only, with your consent.
- **Linux:** the \`.deb\` and archives are covered by the release signature but have no GPG
  signature of their own.

Step-by-step instructions: [TROUBLESHOOTING.md]($repo_url/blob/main/docs/TROUBLESHOOTING.md#installation).
EOF
