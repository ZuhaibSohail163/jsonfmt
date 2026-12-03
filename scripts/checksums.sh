#!/usr/bin/env bash
# Writes SHA256SUMS and manifest.json for every release asset in DIR and then
# verifies them independently (Tasks 1046, 1086).
# Usage: bash scripts/checksums.sh DIR VERSION
# Verify a downloaded release later with:  sha256sum --check --strict SHA256SUMS
# (macOS: shasum -a 256 --check SHA256SUMS; PowerShell: Get-FileHash, see BUILD.md).
set -euo pipefail
dir="$1"; version="$2"
cd "$dir"
rm -f SHA256SUMS manifest.json

sha256() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }
size_of() { wc -c <"$1" | tr -d ' '; }

files=()
while IFS= read -r f; do files+=("${f#./}"); done < <(find . -maxdepth 1 -type f ! -name 'SHA256SUMS' ! -name 'manifest.json' | sort)
[[ ${#files[@]} -gt 0 ]] || { echo "no assets in $dir" >&2; exit 1; }
for f in "${files[@]}"; do
  [[ "$f" =~ ^[A-Za-z0-9._-]+$ ]] || { echo "unexpected characters in asset name: $f" >&2; exit 1; }
done
# Binary mode ('*'), so the file verifies identically on every OS.
sha256 -b "${files[@]}" > SHA256SUMS

kind_of() {
  case "$1" in
    jsonfmt-cli-*) echo "cli-archive" ;;
    jsonfmt-gui-*-portable.*) echo "gui-portable-archive (includes jsonfmt CLI)" ;;
    *.dmg|*-setup.exe|*.deb|*.AppImage|*.msi) echo "gui-installer (includes jsonfmt CLI)" ;;
    *) echo "other" ;;
  esac
}
target_of() {
  local t
  t="$(echo "$1" | grep -oE '(x86_64|aarch64)-(unknown-linux-gnu|apple-darwin|pc-windows-msvc)' || true)"
  echo "${t:-unknown}"
}
{
  echo "{"
  echo "  \"version\": \"${version}\","
  echo "  \"assets\": ["
  n=${#files[@]}; i=0
  for f in "${files[@]}"; do
    i=$((i+1)); sep=","; [[ $i -eq $n ]] && sep=""
    sum="$(sha256 "$f" | cut -d' ' -f1)"
    echo "    {\"name\": \"$f\", \"kind\": \"$(kind_of "$f")\", \"target\": \"$(target_of "$f")\", \"size\": $(size_of "$f"), \"sha256\": \"$sum\"}$sep"
  done
  echo "  ]"
  echo "}"
} > manifest.json

# Independent verification: re-hash from disk and require the version in every name.
sha256 --check --strict SHA256SUMS
for f in "${files[@]}"; do
  [[ "$f" == *"$version"* ]] || { echo "asset $f does not carry version $version" >&2; exit 1; }
done
echo "checksums and manifest OK for ${#files[@]} assets"
