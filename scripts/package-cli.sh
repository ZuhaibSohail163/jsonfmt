#!/usr/bin/env bash
# Builds the standalone CLI archive for one target (Task 1090).
# Usage: scripts/package-cli.sh <target-triple> <path-to-jsonfmt-binary> <out-dir>
# Produces jsonfmt-cli-<version>-<target>.tar.gz (or .zip for Windows) holding
# only the CLI binary, LICENSE, README, CLI docs and third-party notices.
set -euo pipefail
target="$1"; bin="$2"; out="$3"
version="$(grep -m1 '^version = ' Cargo.toml | sed -E 's/version = "(.*)"/\1/')"
name="jsonfmt-cli-${version}-${target}"
stage="$(mktemp -d)/${name}"
mkdir -p "$stage" "$out"
out="$(cd "$out" && pwd)"
cp "$bin" "$stage/"
cp LICENSE README.md "$stage/"
cp docs/CLI.md "$stage/CLI.md"
if [[ -f THIRD-PARTY-NOTICES.html ]]; then cp THIRD-PARTY-NOTICES.html "$stage/"; fi
chmod +x "$stage/$(basename "$bin")" || true
( cd "$(dirname "$stage")"
  if [[ "$target" == *windows* ]]; then
    if command -v 7z >/dev/null; then 7z a -tzip "${name}.zip" "$name" >/dev/null
    elif command -v zip >/dev/null; then zip -qr "${name}.zip" "$name"
    else powershell.exe -NoProfile -Command "Compress-Archive -Path '$name' -DestinationPath '${name}.zip'"
    fi
    mv "${name}.zip" "$out/"
  else
    tar -czf "${name}.tar.gz" "$name"
    mv "${name}.tar.gz" "$out/"
  fi )
ls -la "$out"
