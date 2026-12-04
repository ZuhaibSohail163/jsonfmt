#!/usr/bin/env bash
# Release version consistency check.
# Usage: bash scripts/check-version.sh <version-or-tag> [--bin <path>]...
#   <version-or-tag>: 0.2.0, v0.2.0, 0.2.0-rc.1 or v0.2.0-rc.1
#
# Checks that the release version (without a -rc.N suffix) matches:
#   - [workspace.package] version in Cargo.toml (the single source of truth)
#   - the jsonfmt-core version in [workspace.dependencies]
#   - the jsonfmt-core / -cli / -gui entries in Cargo.lock
#   - the versions Cargo resolves for the three packages (if cargo is available)
#   - a "## [X.Y.Z]" section in CHANGELOG.md
#   - `<name> --version` of every binary passed with --bin, where <name> is the
#     file name without .exe (jsonfmt or jsonfmt-gui)
# On success it prints VERSION=, TAG= and PRERELEASE= lines that a workflow can
# append to $GITHUB_OUTPUT. Exits 1 on the first mismatch.
set -euo pipefail

fail() { echo "VERSION CHECK FAIL: $*" >&2; exit 1; }
[[ $# -ge 1 ]] || fail "usage: check-version.sh <version-or-tag> [--bin path]..."
input="${1#v}"; shift
bins=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --bin)
      [[ $# -ge 2 && -f "$2" ]] || fail "--bin needs an existing file (got '${2:-}')"
      bins+=("$(cd "$(dirname "$2")" && pwd)/$(basename "$2")"); shift 2 ;;
    *) fail "unknown argument $1" ;;
  esac
done
cd "$(dirname "$0")/.."

# Only plain SemVer releases and release candidates are allowed.
[[ "$input" =~ ^([0-9]+\.[0-9]+\.[0-9]+)(-rc\.[1-9][0-9]*)?$ ]] \
  || fail "'$input' is not X.Y.Z or X.Y.Z-rc.N"
version="${BASH_REMATCH[1]}"
prerelease=false; [[ -n "${BASH_REMATCH[2]}" ]] && prerelease=true

cargo_version="$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p;}' Cargo.toml)"
[[ "$cargo_version" == "$version" ]] \
  || fail "Cargo.toml [workspace.package] version is '$cargo_version', expected '$version'"

dep_version="$(sed -n 's/^jsonfmt-core = {.*version = "\([^"]*\)".*/\1/p' Cargo.toml)"
[[ "$dep_version" == "$version" ]] \
  || fail "Cargo.toml [workspace.dependencies] jsonfmt-core version is '$dep_version', expected '$version'"

for pkg in jsonfmt-core jsonfmt-cli jsonfmt-gui; do
  lock_version="$(awk -v p="$pkg" '$0 == "name = \"" p "\"" {getline; gsub(/version = |"/, ""); print; exit}' Cargo.lock)"
  [[ "$lock_version" == "$version" ]] \
    || fail "Cargo.lock has $pkg '$lock_version', expected '$version' (run cargo update --workspace)"
done

if command -v cargo >/dev/null 2>&1; then
  meta="$(cargo metadata --no-deps --format-version 1 --locked)"
  for pkg in jsonfmt-core jsonfmt-cli jsonfmt-gui; do
    grep -q "\"name\":\"$pkg\",\"version\":\"$version\"" <<<"$meta" \
      || fail "cargo metadata does not resolve $pkg to $version"
  done
fi

grep -Eq "^## \[$(sed 's/\./\\./g' <<<"$version")\]" CHANGELOG.md \
  || fail "CHANGELOG.md has no '## [$version]' section"

for bin in "${bins[@]+"${bins[@]}"}"; do
  name="$(basename "$bin")"; name="${name%.exe}"
  out="$("$bin" --version | tr -d '\r')"
  [[ "$out" == "$name $version" ]] || fail "$bin --version printed '$out', expected '$name $version'"
done

echo "VERSION=$version"
echo "TAG=v$input"
echo "PRERELEASE=$prerelease"
echo "version check OK: $input (Cargo.toml, Cargo.lock, cargo metadata, CHANGELOG, ${#bins[@]} binaries)" >&2
