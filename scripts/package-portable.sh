#!/usr/bin/env bash
# Builds the portable desktop archive (GUI + CLI, no installer) for one target.
# Usage: bash scripts/package-portable.sh <target-triple> <dir-with-both-binaries> <out-dir>
# Produces jsonfmt-<version>-<platform>-portable.zip (Windows) or .tar.gz
# (Linux) containing jsonfmt-gui, jsonfmt, LICENSE, README.md, CLI.md, GUI.md
# and THIRD-PARTY-NOTICES.html (if generated); on Linux also jsonfmt-gui.png, the 256 px
# SyntaxDesk icon that install.sh uses for the desktop entry (Windows embeds it in the
# .exe). macOS ships the .dmg instead: a loose .app outside a disk image is not a supported
# macOS download.
set -euo pipefail
[[ $# -eq 3 ]] || { echo "usage: package-portable.sh <target> <binary-dir> <out-dir>" >&2; exit 2; }
target="$1"; bindir="$(cd "$2" && pwd)"; mkdir -p "$3"; out="$(cd "$3" && pwd)"
cd "$(dirname "$0")/.."
source scripts/archive-lib.sh
[[ "$target" != *apple-darwin ]] || { echo "portable archives are not built for macOS (use the .dmg)" >&2; exit 2; }
version="$(workspace_version)"
x="$(exe_suffix "$target")"
name="jsonfmt-${version}-$(platform_id "$target")-portable"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
stage="$tmp/$name"
mkdir -p "$stage"
cp "$bindir/jsonfmt-gui$x" "$bindir/jsonfmt$x" "$stage/"
cp LICENSE README.md docs/CLI.md docs/GUI.md "$stage/"
if [[ -f THIRD-PARTY-NOTICES.html ]]; then cp THIRD-PARTY-NOTICES.html "$stage/"; fi
if [[ "$target" == *linux* ]]; then cp assets/icons/icon-256.png "$stage/jsonfmt-gui.png"; chmod 644 "$stage/jsonfmt-gui.png"; fi
chmod 755 "$stage/jsonfmt-gui$x" "$stage/jsonfmt$x"
chmod 644 "$stage/LICENSE" "$stage/README.md" "$stage/CLI.md" "$stage/GUI.md"
make_archive "$target" "$tmp" "$name" "$out"
ls -la "$out"
