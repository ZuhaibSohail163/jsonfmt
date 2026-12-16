#!/usr/bin/env bash
# Runs the opt-in JSONPath Compliance Test Suite test (crates/jsonfmt-core/tests/jsonpath_cts.rs)
# against the PINNED suite revision (task 1127): the file must match the pinned SHA-256, so a
# changed upstream file is reported as such and never silently tested. Used by the weekly CI
# job and by `scripts/check.sh --full` / `scripts/check.ps1 -Full` when JSONFMT_CTS is set.
#   bash scripts/jsonpath-cts.sh              downloads the pinned cts.json (needs network)
#   bash scripts/jsonpath-cts.sh <cts.json>   uses a local copy (checked against the same hash)
# To move to a newer suite, update both values below and the results in docs/TESTING.md.
set -euo pipefail
cd "$(dirname "$0")/.."
CTS_REVISION=9c3681e0822c4ac3c806c5c9b07c3737bc7d82be
CTS_SHA256=9041d15d892e65c6ded600581abed3c2fa988c3987e4dff91db90e5a2eede858
url="https://raw.githubusercontent.com/jsonpath-standard/jsonpath-compliance-test-suite/$CTS_REVISION/cts.json"

if [[ $# -gt 0 ]]; then
  file="$1"
  [[ -f "$file" ]] || { echo "no such file: $file" >&2; exit 2; }
else
  tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
  file="$tmp/cts.json"
  echo "downloading $url"
  curl --proto '=https' --tlsv1.2 -fsSL --retry 3 -o "$file" "$url"
fi

if command -v sha256sum >/dev/null 2>&1; then actual="$(sha256sum "$file" | cut -d' ' -f1)"
else actual="$(shasum -a 256 "$file" | cut -d' ' -f1)"; fi
actual="${actual#\\}" # Git Bash prefixes the hash of a path with a backslash in it
if [[ "$actual" != "$CTS_SHA256" ]]; then
  echo "::error::cts.json SHA-256 is $actual, expected $CTS_SHA256 (revision $CTS_REVISION)" >&2
  exit 1
fi
echo "cts.json revision $CTS_REVISION, SHA-256 verified"
JSONFMT_CTS="$file" cargo test -p jsonfmt-core --locked --test jsonpath_cts -- --ignored --nocapture
