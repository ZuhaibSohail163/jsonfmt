#!/usr/bin/env bash
# macOS only. Gives the app bundle built by cargo-packager (`--formats app`) a valid ad-hoc
# code signature and packs it into the release disk image (ADR 0013):
#   <out-dir>/jsonfmt-<version>-<platform>.dmg   (the app plus an Applications link)
#
# Why: without a seal over the whole bundle, macOS reports a downloaded app as "damaged"
# instead of offering System Settings -> Privacy & Security -> Open Anyway. An ad-hoc
# signature (`codesign --sign -`) is not a Developer ID signature: Gatekeeper still treats the
# app as unnotarized (Gate 4 waiver). It is applied here, not through cargo-packager's
# `signing-identity`, because cargo-packager 0.11.8 always adds `--timestamp`, which needs
# Apple's timestamp service and is meaningless for ad-hoc signatures.
# The image has no licence agreement (cargo-packager's create-dmg adds LICENSE as one), so it
# mounts without a prompt; LICENSE stays inside the app (Contents/Resources).
#
# Usage: bash scripts/package-dmg.sh <target> <path/to/SyntaxDesk.app> <out-dir>
set -euo pipefail
[[ $# -eq 3 ]] || { echo "usage: package-dmg.sh <target> <app-bundle> <out-dir>" >&2; exit 2; }
target="$1"; app="${2%/}"; mkdir -p "$3"; out="$(cd "$3" && pwd)"
[[ "$target" == *apple-darwin ]] || { echo "package-dmg.sh is for macOS targets" >&2; exit 2; }
[[ -d "$app/Contents/MacOS" ]] || { echo "$app is not an app bundle" >&2; exit 1; }
for tool in codesign hdiutil ditto; do command -v "$tool" >/dev/null || { echo "$tool is required (macOS)" >&2; exit 1; }; done
cd "$(dirname "$0")/.."
source scripts/archive-lib.sh
version="$(workspace_version)"
dmg="$out/jsonfmt-${version}-$(platform_id "$target").dmg"

tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
stage="$tmp/SyntaxDesk"
mkdir -p "$stage"
ditto --norsrc --noextattr "$app" "$stage/$(basename "$app")"
bundle="$stage/$(basename "$app")"

# Inside out: the helper executable first, then the bundle (which signs the main executable
# and seals the resources). No --timestamp and no hardened runtime: neither applies to ad-hoc.
for exe in "$bundle"/Contents/MacOS/*; do
  [[ "$(basename "$exe")" == jsonfmt-gui ]] && continue
  codesign --force --sign - "$exe"
done
codesign --force --sign - "$bundle"
codesign --verify --deep --strict --verbose=2 "$bundle"
codesign --display --verbose=2 "$bundle" 2>&1 | grep -E '^(Identifier|Signature|Sealed Resources)' || true

ln -s /Applications "$stage/Applications"

# `hdiutil create` occasionally fails on CI runners for reasons outside this script (the
# exact cause of the one observed failure is unknown: `-quiet` hid its message), so it gets
# up to DMG_CREATE_ATTEMPTS tries. Every failure prints hdiutil's own message and a warning,
# and a failure on the last try fails the script: a permanent error still fails, only later.
# Before each try the image this script writes is removed, so a partial file from a failed
# try is never kept or reused; nothing else is deleted.
attempts="${DMG_CREATE_ATTEMPTS:-3}"
delay="${DMG_CREATE_RETRY_SECONDS:-10}"
for ((attempt = 1; ; attempt++)); do
  rm -f "$dmg"
  if hdiutil create -volname "SyntaxDesk" -srcfolder "$stage" -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$dmg"; then
    break
  fi
  rm -f "$dmg"
  if ((attempt >= attempts)); then
    echo "::error::hdiutil create failed $attempt times; see its messages above" >&2
    exit 1
  fi
  echo "::warning::hdiutil create failed (attempt $attempt of $attempts); retrying in ${delay}s" >&2
  sleep "$delay"
done
hdiutil verify "$dmg"
ls -la "$dmg"
