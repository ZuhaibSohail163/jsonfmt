#!/usr/bin/env bash
# Prints the GitHub release notes for VERSION (X.Y.Z): the CHANGELOG.md section
# "## [X.Y.Z]" (without its heading), followed by the download table, checksum
# instructions and the signing status. Used by .github/workflows/release.yml for
# the draft release body; review and edit the draft before publishing.
# Usage: bash scripts/release-notes.sh <version> > notes.md
set -euo pipefail
cd "$(dirname "$0")/.."
v="${1:?version required}"; v="${v#v}"; v="${v%%-*}"
repo_url="https://github.com/ZuhaibSohail163/jsonfmt"

section="$(awk -v h="## [$v]" 'index($0, h) == 1 {on=1; next} on && /^## / {exit} on {print}' CHANGELOG.md)"
[[ -n "${section//[[:space:]]/}" ]] || { echo "CHANGELOG.md has no '## [$v]' section" >&2; exit 1; }
# Drop leading blank lines; make repository-relative links absolute (a release
# body is not rendered relative to the repository).
printf '%s\n' "$section" | sed -e '/./,$!d' \
  -e "s#](\(docs/[^)]*\|[A-Z_]*\.md[^)]*\))#]($repo_url/blob/main/\1)#g"

cat <<EOF

## Downloads

Every desktop download also contains the headless \`jsonfmt\` CLI. The CLI archives contain only
\`jsonfmt\` and need no display or GUI libraries.

| Platform | Desktop app + CLI | CLI only |
|---|---|---|
| Windows 10/11 x64 | \`jsonfmt-gui-$v-x86_64-pc-windows-msvc-setup.exe\` (per-user installer; adds \`jsonfmt\` to PATH) or \`jsonfmt-gui-$v-x86_64-pc-windows-msvc-portable.zip\` | \`jsonfmt-cli-$v-x86_64-pc-windows-msvc.zip\` |
| Linux x86_64 (glibc 2.35+, e.g. Ubuntu 22.04+) | \`jsonfmt-gui-$v-x86_64-unknown-linux-gnu.deb\` or \`jsonfmt-gui-$v-x86_64-unknown-linux-gnu-portable.tar.gz\` | \`jsonfmt-cli-$v-x86_64-unknown-linux-gnu.tar.gz\` |
| macOS 11+ Apple Silicon | \`jsonfmt-gui-$v-aarch64-apple-darwin.dmg\` | \`jsonfmt-cli-$v-aarch64-apple-darwin.tar.gz\` |
| macOS 11+ Intel | \`jsonfmt-gui-$v-x86_64-apple-darwin.dmg\` | \`jsonfmt-cli-$v-x86_64-apple-darwin.tar.gz\` |

\`manifest.json\` lists every asset with its kind, target, size and SHA-256.

## Verify your download

\`\`\`bash
sha256sum --check --ignore-missing SHA256SUMS             # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS         # macOS
\`\`\`

\`\`\`powershell
(Get-FileHash .\\jsonfmt-cli-$v-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash.ToLower()
# compare with the matching line in SHA256SUMS
\`\`\`

\`SHA256SUMS\` detects a damaged download. To check that a file was built by this repository's
release workflow (signed build provenance), use the [GitHub CLI](https://cli.github.com):

\`\`\`bash
gh attestation verify jsonfmt-cli-$v-x86_64-unknown-linux-gnu.tar.gz --repo ZuhaibSohail163/jsonfmt
\`\`\`

## Updating

\`jsonfmt update --check\` or *Help → Check for updates…* in the app compares your version with
the newest release and shows the matching download and steps. Nothing is checked in the background
and nothing is installed automatically.

## Not code-signed

These builds are **not code-signed (Windows) or notarized (macOS)** yet, so the first launch
shows a warning. Verify the download first (above), then allow only that program. Never turn
off SmartScreen or Gatekeeper as a whole.

- **Windows:** SmartScreen may show "Windows protected your PC" for the installer or for
  programs from a downloaded \`.zip\`. Choose *More info → Run anyway* only if the SHA-256
  matches \`SHA256SUMS\`.
- **macOS:** Gatekeeper blocks the app on first launch, and Control-click → *Open* no longer
  bypasses it on macOS 15 and later. Open the app once, then go to *System Settings → Privacy &
  Security*, click *Open Anyway* (available for about an hour after the attempt) and confirm
  with your password. The CLI from a browser-downloaded archive extracted in Finder is blocked
  the same way: allow it like the app, or remove the download mark from that one verified file
  with \`xattr -d com.apple.quarantine ./jsonfmt\`.
- **Linux:** the \`.deb\` and archives are not GPG-signed; verify with \`SHA256SUMS\` before
  installing.

Step-by-step instructions: [TROUBLESHOOTING.md]($repo_url/blob/main/docs/TROUBLESHOOTING.md#installation).
EOF
