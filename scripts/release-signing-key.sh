#!/usr/bin/env bash
# Creates the release signing key (ADR 0013) and writes its PUBLIC half into the repository:
#   packaging/release-signing/jsonfmt-release-signing.pub.pem, and the embedded copies in
#   install.sh and install.ps1.
# The PRIVATE key is written only to the path you give, which must be outside the repository.
# Store it as the GitHub Actions secret JSONFMT_RELEASE_SIGNING_KEY, keep an offline backup
# (anyone with it can sign releases), then delete the file.
#
# Usage: bash scripts/release-signing-key.sh <private-key-path-outside-the-repo> [--rotate]
#        bash scripts/release-signing-key.sh --embed      (re-copy the committed public key into
#                                                          install.sh/install.ps1 only)
# Needs openssl. Run from any directory.
set -euo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd -P)"
pub="$repo/packaging/release-signing/jsonfmt-release-signing.pub.pem"

embed() { # copies $pub between the BEGIN/END markers of both install scripts
  local key; key="$(tr -d '\r' < "$pub")"
  [[ "$key" == "-----BEGIN PUBLIC KEY-----"*"-----END PUBLIC KEY-----" ]] || { echo "$pub is not a PEM public key" >&2; exit 1; }
  local f tmp
  for f in "$repo/install.sh" "$repo/install.ps1"; do
    tmp="$(mktemp)"
    # The key travels through the environment (some awks reject newlines in -v values).
    # Each file keeps its line endings: CRLF if its first line has one (install.ps1 checked
    # out on Windows), LF otherwise. Detected here: Git for Windows awk drops CRs on input.
    local crlf=0; [[ -n "$(head -n 1 "$f" | tr -cd '\r')" ]] && crlf=1
    KEY="$key" awk -v ps="$([[ "$f" == *.ps1 ]] && echo 1 || echo 0)" -v crlf="$crlf" '
      BEGIN { key = ENVIRON["KEY"] }
      function out(s) { if (crlf) gsub(/\n/, "\r\n", s); printf "%s%s", s, (crlf ? "\r\n" : "\n") }
      { sub(/\r$/, "") }
      /^# BEGIN JSONFMT RELEASE KEY$/ { out($0); inside = 1
        if (ps == 1) { out("$ReleaseKey = @'"'"'"); out(key); out("'"'"'@") }
        else { out("release_key='"'"'" key "'"'"'") }
        next }
      /^# END JSONFMT RELEASE KEY$/ { inside = 0 }
      !inside { out($0) }' "$f" > "$tmp"
    grep -q "BEGIN PUBLIC KEY" "$tmp" || { rm -f "$tmp"; echo "markers not found in $f" >&2; exit 1; }
    cat "$tmp" > "$f"; rm -f "$tmp"
    echo "embedded the public key in ${f#"$repo"/}"
  done
}

if [[ "${1:-}" == "--embed" ]]; then embed; exit 0; fi

out="${1:?usage: release-signing-key.sh <private-key-path-outside-the-repo> [--rotate]}"
rotate="${2:-}"
command -v openssl >/dev/null || { echo "openssl is required" >&2; exit 1; }
out_dir="$(cd "$(dirname "$out")" && pwd -P)" || { echo "the folder of $out does not exist" >&2; exit 1; }
out="$out_dir/$(basename "$out")"
# Never inside this repository or any other Git working tree (where it could be committed).
# Compared case-insensitively with symbolic links resolved, because Windows and macOS file
# systems usually ignore case.
lower() { tr '[:upper:]' '[:lower:]' <<<"$1"; }
case "$(lower "$out_dir")/" in "$(lower "$repo")"/*) echo "refusing to write the private key inside the repository ($repo)" >&2; exit 1 ;; esac
if command -v git >/dev/null && git -C "$out_dir" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  echo "refusing to write the private key inside a Git working tree ($(git -C "$out_dir" rev-parse --show-toplevel))" >&2; exit 1
fi
[[ ! -e "$out" && ! -L "$out" ]] || { echo "$out already exists; choose a new path (an existing key is never overwritten)" >&2; exit 1; }
if [[ -f "$pub" && "$rotate" != "--rotate" ]]; then
  echo "$pub already exists. Rotating the key makes install scripts downloaded before the change reject new releases;" >&2
  echo "add --rotate if that is intended (see ADR 0013, \"Key rotation\")." >&2
  exit 1
fi

umask 077
# Create the file exclusively first (noclobber), so a file appearing meanwhile is not replaced;
# remove a partly written key if anything below fails before the self-test.
( set -o noclobber; : > "$out" ) || { echo "$out already exists; choose a new path" >&2; exit 1; }
trap 'rm -f "$out"; echo "key generation failed; nothing was kept" >&2' ERR
openssl ecparam -name prime256v1 -genkey -noout | openssl pkcs8 -topk8 -nocrypt -out "$out"
chmod 600 "$out" 2>/dev/null || true
if [[ "$(uname -s)" != MINGW* && "$(uname -s)" != MSYS* && "$(uname -s)" != CYGWIN* ]]; then
  # Owner read/write only (on Windows the file inherits the user profile's ACL instead).
  perms="$(ls -l "$out" | cut -c1-10)"
  [[ "$perms" == "-rw-------" ]] || { rm -f "$out"; echo "could not restrict $out to its owner ($perms); nothing was kept" >&2; exit 1; }
fi
trap - ERR
mkdir -p "$(dirname "$pub")"
openssl pkey -in "$out" -pubout | tr -d '\r' > "$pub"   # LF line endings, also on Windows
chmod 644 "$pub"
embed

# Self-test: sign and verify a sample with the new pair.
sample="$(mktemp)"; sig="$(mktemp)"; trap 'rm -f "$sample" "$sig"' EXIT
echo "jsonfmt release signing self-test" > "$sample"
openssl dgst -sha256 -sign "$out" -out "$sig" "$sample"
openssl dgst -sha256 -verify "$pub" -signature "$sig" "$sample" >/dev/null
echo "self-test: signature verifies with the committed public key"

cat <<EOF

Private key: $out   (not printed; never commit it)
Public key:  ${pub#"$repo"/}

Next steps:
  1. Add it as a secret of the "release" ENVIRONMENT (not a repository secret):
       gh secret set JSONFMT_RELEASE_SIGNING_KEY --env release < "$out"
     or Settings -> Environments -> release -> Add environment secret,
     name JSONFMT_RELEASE_SIGNING_KEY, value: the whole file content.
  2. Make an encrypted offline backup and check it (docs/RELEASE_CHECKLIST.md,
     "Release signing key setup"), then delete $out.
  3. Commit the public key and the two install scripts (git diff shows only the key lines).
EOF
