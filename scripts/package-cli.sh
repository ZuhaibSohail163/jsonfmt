#!/usr/bin/env bash
# Builds the standalone CLI archive for one target (Task 1090).
# Usage: bash scripts/package-cli.sh <target-triple> <path-to-jsonfmt-binary> <out-dir>
# Produces jsonfmt-cli-<version>-<platform>.tar.gz (.zip for Windows; platform: linux-x64,
# osx-arm64, osx-x64, win-x64; scripts/archive-lib.sh platform_id) holding only
# the CLI binary, LICENSE, README.md, CLI.md and THIRD-PARTY-NOTICES.html (if
# generated; the release workflow always generates it). Contents are checked by
# scripts/verify-release-assets.sh.
set -euo pipefail
[[ $# -eq 3 ]] || { echo "usage: package-cli.sh <target> <jsonfmt-binary> <out-dir>" >&2; exit 2; }
target="$1"; bin="$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"; mkdir -p "$3"; out="$(cd "$3" && pwd)"
cd "$(dirname "$0")/.."
source scripts/archive-lib.sh
version="$(workspace_version)"
name="jsonfmt-cli-${version}-$(platform_id "$target")"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
stage="$tmp/$name"
mkdir -p "$stage"
cp "$bin" "$stage/jsonfmt$(exe_suffix "$target")"
cp LICENSE README.md docs/CLI.md "$stage/"
if [[ -f THIRD-PARTY-NOTICES.html ]]; then cp THIRD-PARTY-NOTICES.html "$stage/"; fi
chmod 755 "$stage/jsonfmt$(exe_suffix "$target")"
chmod 644 "$stage/LICENSE" "$stage/README.md" "$stage/CLI.md"
make_archive "$target" "$tmp" "$name" "$out"
ls -la "$out"
