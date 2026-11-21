#!/usr/bin/env bash
# Writes SHA256SUMS and manifest.json for every release asset in DIR and then
# verifies them independently (Tasks 1046, 1086). Usage: scripts/checksums.sh DIR VERSION
set -euo pipefail
dir="$1"; version="$2"
cd "$dir"
rm -f SHA256SUMS manifest.json
files=()
while IFS= read -r f; do files+=("$f"); done < <(find . -maxdepth 1 -type f ! -name 'SHA256SUMS' ! -name 'manifest.json' -printf '%f\n' | sort)
[[ ${#files[@]} -gt 0 ]] || { echo "no assets in $dir" >&2; exit 1; }
sha256sum "${files[@]}" > SHA256SUMS

kind_of() {
  case "$1" in
    jsonfmt-cli-*) echo "cli-archive" ;;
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
    sum="$(sha256sum "$f" | cut -d' ' -f1)"
    size="$(stat -c %s "$f")"
    echo "    {\"name\": \"$f\", \"kind\": \"$(kind_of "$f")\", \"target\": \"$(target_of "$f")\", \"size\": $size, \"sha256\": \"$sum\"}$sep"
  done
  echo "  ]"
  echo "}"
} > manifest.json

# Independent verification: re-hash from disk and require version in every name.
sha256sum --check --strict SHA256SUMS
for f in "${files[@]}"; do
  [[ "$f" == *"$version"* ]] || { echo "asset $f does not carry version $version" >&2; exit 1; }
done
echo "checksums and manifest OK for ${#files[@]} assets"
