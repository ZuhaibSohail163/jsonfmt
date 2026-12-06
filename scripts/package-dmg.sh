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
# Usage: bash scripts/package-dmg.sh <target> <path/to/JSON Formatter.app> <out-dir>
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
stage="$tmp/JSON Formatter"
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
rm -f "$dmg"
hdiutil create -quiet -volname "JSON Formatter" -srcfolder "$stage" -fs HFS+ -format UDZO -imagekey zlib-level=9 -ov "$dmg"
hdiutil verify -quiet "$dmg"
ls -la "$dmg"
