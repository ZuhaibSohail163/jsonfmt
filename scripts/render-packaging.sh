#!/usr/bin/env bash
# Renders the Homebrew and WinGet templates in packaging/ for one release
# (Tasks 1049, 1051, 1056). Usage:
#   scripts/render-packaging.sh <version> <path/to/SHA256SUMS> [out-dir]
# Output goes to out-dir (default dist/packaging) for review. This script never
# pushes or submits anything; publishing is a manual, approved step.
set -euo pipefail
version="$1"; sums="$2"; out="${3:-dist/packaging}"
mkdir -p "$out/homebrew" "$out/winget/manifests/z/ZuhaibSohail/JSONFormatter/$version"

sha_for() { # file-name -> sha256 (fails if missing)
  local s; s="$(awk -v f="$1" '$2==f || $2=="*"f {print $1}' "$sums")"
  [[ -n "$s" ]] || { echo "no checksum for $1 in $sums" >&2; exit 1; }
  echo "$s"
}
subst=(
  -e "s/@VERSION@/${version}/g"
  -e "s/@RELEASE_DATE@/$(date -u +%Y-%m-%d)/g"
)
# Asset names from 0.2.1 (BUILD.md "Release assets"); placeholders keep the target triple.
source scripts/archive-lib.sh # platform_id
for t in aarch64-apple-darwin x86_64-apple-darwin x86_64-unknown-linux-gnu; do
  key="$(echo "$t" | tr 'a-z-' 'A-Z_')"
  subst+=(-e "s/@SHA_CLI_${key}@/$(sha_for "jsonfmt-cli-${version}-$(platform_id "$t").tar.gz")/g")
done
for t in aarch64-apple-darwin x86_64-apple-darwin; do
  key="$(echo "$t" | tr 'a-z-' 'A-Z_')"
  subst+=(-e "s/@SHA_GUI_${key}@/$(sha_for "jsonfmt-${version}-$(platform_id "$t").dmg")/g")
done
subst+=(-e "s/@SHA_GUI_X86_64_PC_WINDOWS_MSVC@/$(sha_for "jsonfmt-${version}-win-x64-setup.exe")/g")

sed "${subst[@]}" packaging/homebrew/jsonfmt.rb > "$out/homebrew/jsonfmt.rb"
sed "${subst[@]}" packaging/homebrew/jsonfmt-gui.rb > "$out/homebrew/jsonfmt-gui.rb"
for f in packaging/winget/*.yaml; do
  sed "${subst[@]}" "$f" > "$out/winget/manifests/z/ZuhaibSohail/JSONFormatter/$version/$(basename "$f")"
done
if grep -R "@[A-Z_0-9]*@" "$out"; then echo "unrendered placeholders remain" >&2; exit 1; fi
echo "Rendered packaging for $version in $out"
