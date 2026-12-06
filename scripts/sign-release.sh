#!/usr/bin/env bash
# Signs SHA256SUMS of a release with the release signing key (ADR 0013) and adds the public key:
#   <dir>/SHA256SUMS.sig                    DER ECDSA P-256 signature over SHA-256 of SHA256SUMS
#   <dir>/jsonfmt-release-signing.pub.pem   copy of packaging/release-signing/jsonfmt-release-signing.pub.pem
# The private key comes from the environment variable JSONFMT_RELEASE_SIGNING_KEY (PEM), set
# only in the signing step of release.yml (job `sign`, `release` environment) from the secret of
# the same name. It is written to a private temporary file for openssl and deleted afterwards;
# it is never printed.
# Refuses to sign if the key's public half differs from the committed public key, so a release
# can only be signed with the key that install.sh and install.ps1 trust.
#
# Usage: JSONFMT_RELEASE_SIGNING_KEY="$(cat key.pem)" bash scripts/sign-release.sh <dir>
set -euo pipefail
dir="${1:?usage: sign-release.sh <dir>}"
repo="$(cd "$(dirname "$0")/.." && pwd)"
pub="$repo/packaging/release-signing/jsonfmt-release-signing.pub.pem"
fail() { if [[ "${GITHUB_ACTIONS:-}" == true ]]; then echo "::error::$*" >&2; else echo "sign-release: $*" >&2; fi; exit 1; }

[[ -f "$dir/SHA256SUMS" ]] || fail "$dir/SHA256SUMS does not exist (run scripts/checksums.sh first)"
# Sign only a well-formed list of plain file names (what checksums.sh writes).
grep -Evq '^[0-9a-f]{64} [ *][A-Za-z0-9._+-]+$' "$dir/SHA256SUMS" && fail "$dir/SHA256SUMS has malformed lines; refusing to sign it"
[[ -s "$dir/SHA256SUMS" ]] || fail "$dir/SHA256SUMS is empty; refusing to sign it"
[[ -f "$pub" ]] || fail "no committed public key ($pub); create the key with scripts/release-signing-key.sh"
[[ -n "${JSONFMT_RELEASE_SIGNING_KEY:-}" ]] || fail "JSONFMT_RELEASE_SIGNING_KEY is not set (secret missing from the release environment, or the job does not use that environment?)"
command -v openssl >/dev/null || fail "openssl is required"

# Private temporary folder (the runner's temp directory on GitHub Actions), removed on every
# exit: success, failure, or a cancelled job (INT/TERM/HUP end the script through the EXIT trap).
tmp="$(mktemp -d "${RUNNER_TEMP:-${TMPDIR:-/tmp}}/jsonfmt-sign.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
trap 'exit 1' INT TERM HUP
chmod 700 "$tmp"
( umask 077; printf '%s\n' "$JSONFMT_RELEASE_SIGNING_KEY" > "$tmp/key.pem" )
openssl pkey -in "$tmp/key.pem" -pubout -out "$tmp/derived.pub.pem" 2>/dev/null \
  || fail "JSONFMT_RELEASE_SIGNING_KEY is not a valid PEM private key"
# Compare the keys themselves (DER), not their text.
openssl pkey -pubin -in "$tmp/derived.pub.pem" -outform DER -out "$tmp/derived.der"
openssl pkey -pubin -in "$pub" -outform DER -out "$tmp/committed.der"
cmp -s "$tmp/derived.der" "$tmp/committed.der" \
  || fail "the signing key does not belong to the committed public key ${pub#"$repo"/}"

openssl dgst -sha256 -sign "$tmp/key.pem" -out "$dir/SHA256SUMS.sig" "$dir/SHA256SUMS"
rm -f "$tmp/key.pem"
cp "$pub" "$dir/jsonfmt-release-signing.pub.pem"
openssl dgst -sha256 -verify "$pub" -signature "$dir/SHA256SUMS.sig" "$dir/SHA256SUMS" >/dev/null \
  || fail "the new signature does not verify"
echo "SHA256SUMS signed; signature verifies with ${pub#"$repo"/}"
