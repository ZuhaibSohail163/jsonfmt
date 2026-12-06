#!/usr/bin/env bash
# Tests for the release signing tools (ADR 0013): scripts/release-signing-key.sh,
# scripts/sign-release.sh and the signature checks of scripts/verify-release-assets.sh.
# Everything runs in a temporary copy of the files involved, with throwaway keys; the real
# repository and its public key are never changed. No network.
# Usage: bash scripts/test-release-signing.sh     (needs openssl)
set -uo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
passed=0; failed=0
ok() { passed=$((passed + 1)); echo "  ok    $*"; }
no() { failed=$((failed + 1)); echo "  FAIL  $*"; }
expect() { local d="$1"; shift; if "$@"; then ok "$d"; else no "$d"; fi; }
fails() { local d="$1" m="$2"; shift 2; if "$@" >"$tmp/out" 2>&1; then no "$d (succeeded)"; elif ! grep -Fq -- "$m" "$tmp/out"; then no "$d (message)"; sed 's/^/        | /' "$tmp/out"; else ok "$d"; fi; }
command -v openssl >/dev/null || { echo "openssl is required" >&2; exit 1; }

# A copy of the parts of the repository the tools touch.
fake="$tmp/repo"; mkdir -p "$fake/scripts"
cp "$repo"/scripts/{release-signing-key.sh,sign-release.sh,verify-release-assets.sh,release-verify-lib.sh,archive-lib.sh,checksums.sh,supported-targets.txt} "$fake/scripts/" 2>/dev/null
cp "$repo"/{install.sh,install.ps1,Cargo.toml} "$fake/"
rm -rf "$fake/packaging/release-signing"
pub="$fake/packaging/release-signing/jsonfmt-release-signing.pub.pem"
keys="$tmp/keys"; mkdir -p "$keys"

echo "== release-signing-key.sh"
fails "refuses a private key path inside the repository" "inside the repository" bash "$fake/scripts/release-signing-key.sh" "$fake/key.pem"
expect "nothing was written inside the repository" test ! -e "$fake/key.pem" -a ! -e "$pub"
bash "$fake/scripts/release-signing-key.sh" "$keys/release.pem" >"$tmp/out" 2>&1 || { no "creates a key"; cat "$tmp/out"; }
expect "writes the private key outside the repository" test -s "$keys/release.pem"
expect "the private key is readable only by the owner (POSIX hosts)" bash -c '[[ "$(uname -s)" == MINGW* || "$(uname -s)" == MSYS* ]] || [[ "$(ls -l "$1" | cut -c1-10)" == "-rw-------" ]]' _ "$keys/release.pem"
expect "writes the public key into packaging/release-signing" openssl pkey -pubin -in "$pub" -noout
expect "never prints the private key" bash -c '! grep -q "PRIVATE KEY" "$1"' _ "$tmp/out"
expect "prints the gh secret command for the release environment" grep -q "gh secret set JSONFMT_RELEASE_SIGNING_KEY --env release" "$tmp/out"
embedded_sh="$(awk '/^# BEGIN JSONFMT RELEASE KEY$/{f=1;next} /^# END JSONFMT RELEASE KEY$/{f=0} f' "$fake/install.sh" | sed "s/^release_key='//; s/'\$//")"
expect "install.sh now embeds the public key" test "$embedded_sh" = "$(cat "$pub")"
embedded_ps="$(awk '/^# BEGIN JSONFMT RELEASE KEY/{f=1;next} /^# END JSONFMT RELEASE KEY/{f=0} f' "$fake/install.ps1" | tr -d '\r' | sed '1d;$d')"
expect "install.ps1 now embeds the public key" test "$embedded_ps" = "$(cat "$pub")"
crs() { tr -cd '\r' <"$1" | wc -c | tr -d ' '; }
expect "install.sh keeps LF line endings" test "$(crs "$fake/install.sh")" -eq 0
expect "install.ps1 keeps its line endings (LF here)" test "$(crs "$fake/install.ps1")" -eq "$(crs "$repo/install.ps1")"
expect "only the key lines of install.sh changed" bash -c 'diff "$1" "$2" | grep "^[<>]" | grep -v -e "NOT CONFIGURED" -e "^[<>] release_key=" -e "^[<>] [A-Za-z0-9+/=-]" | grep -q . && exit 1 || exit 0' _ "$repo/install.sh" "$fake/install.sh"
expect "install.sh is still valid sh" sh -n "$fake/install.sh"
fails "refuses to replace an existing key without --rotate" "add --rotate" bash "$fake/scripts/release-signing-key.sh" "$keys/second.pem"
expect "the existing public key was kept" bash -c 'openssl pkey -in "$1" -pubout | tr -d "\r" | cmp -s - "$2"' _ "$keys/release.pem" "$pub"
fails "refuses to overwrite an existing private key file" "already exists" bash "$fake/scripts/release-signing-key.sh" "$keys/release.pem" --rotate
mkdir -p "$tmp/other-checkout" && git -C "$tmp/other-checkout" init -q 2>/dev/null
fails "refuses a path inside any Git working tree" "inside a Git working tree" bash "$fake/scripts/release-signing-key.sh" "$tmp/other-checkout/key.pem" --rotate
expect "nothing was written in that working tree" test ! -e "$tmp/other-checkout/key.pem"
upper="$(tr '[:lower:]' '[:upper:]' <<<"$fake")"
if [[ -d "$upper" ]]; then # case-insensitive file system (Windows, macOS default)
  fails "refuses the repository under a differently cased path" "inside the repository" bash "$fake/scripts/release-signing-key.sh" "$upper/key.pem" --rotate
  expect "nothing was written there" test ! -e "$fake/key.pem"
else ok "case-variant path: not applicable on this case-sensitive file system"; fi
before="$(cat "$fake/install.sh")"
bash "$fake/scripts/release-signing-key.sh" --embed >/dev/null 2>&1 || no "--embed"
expect "--embed is idempotent" test "$before" = "$(cat "$fake/install.sh")"
# A Windows checkout has install.ps1 with CRLF (.gitattributes); it must stay CRLF throughout.
tr -d '\r' <"$fake/install.ps1" | sed 's/$/\r/' >"$tmp/crlf" && cat "$tmp/crlf" >"$fake/install.ps1"
bash "$fake/scripts/release-signing-key.sh" --embed >/dev/null 2>&1 || no "--embed (CRLF)"
expect "a CRLF install.ps1 stays CRLF on every line" test "$(crs "$fake/install.ps1")" -eq "$(wc -l <"$fake/install.ps1" | tr -d ' ')"
expect "and still embeds the key" test "$(awk '/^# BEGIN JSONFMT RELEASE KEY/{f=1;next} /^# END JSONFMT RELEASE KEY/{f=0} f' "$fake/install.ps1" | tr -d '\r' | sed '1d;$d')" = "$(cat "$pub")"

echo "== sign-release.sh"
dist="$tmp/dist"; mkdir -p "$dist"
echo "package" >"$dist/jsonfmt-cli-0.0.0-linux-x64.tar.gz"
(cd "$dist" && sha256sum -b -- * >SHA256SUMS 2>/dev/null || shasum -a 256 -b -- * >SHA256SUMS)
fails "refuses without the secret" "JSONFMT_RELEASE_SIGNING_KEY is not set" env -u JSONFMT_RELEASE_SIGNING_KEY bash "$fake/scripts/sign-release.sh" "$dist"
openssl ecparam -name prime256v1 -genkey -noout 2>/dev/null | openssl pkcs8 -topk8 -nocrypt -out "$keys/wrong.pem"
fails "refuses a key that is not the committed one" "does not belong to the committed public key" env JSONFMT_RELEASE_SIGNING_KEY="$(cat "$keys/wrong.pem")" bash "$fake/scripts/sign-release.sh" "$dist"
expect "no signature was written with the wrong key" test ! -e "$dist/SHA256SUMS.sig"
fails "refuses garbage as the key" "not a valid PEM private key" env JSONFMT_RELEASE_SIGNING_KEY="not a key" bash "$fake/scripts/sign-release.sh" "$dist"
rt="$tmp/runner-temp"; mkdir -p "$rt"
env RUNNER_TEMP="$rt" JSONFMT_RELEASE_SIGNING_KEY="$(cat "$keys/wrong.pem")" bash "$fake/scripts/sign-release.sh" "$dist" >/dev/null 2>&1
env RUNNER_TEMP="$rt" JSONFMT_RELEASE_SIGNING_KEY="$(cat "$keys/release.pem")" bash "$fake/scripts/sign-release.sh" "$dist" >/dev/null 2>&1 || no "signs with RUNNER_TEMP"
expect "the temporary key file is removed after a failure and after success" test -z "$(ls -A "$rt")"
rm -f "$dist/SHA256SUMS.sig" "$dist/jsonfmt-release-signing.pub.pem"
cp "$dist/SHA256SUMS" "$tmp/sums.good"; printf 'not a checksum line
' >>"$dist/SHA256SUMS"
fails "refuses to sign a malformed SHA256SUMS" "malformed lines" env JSONFMT_RELEASE_SIGNING_KEY="$(cat "$keys/release.pem")" bash "$fake/scripts/sign-release.sh" "$dist"
cp "$tmp/sums.good" "$dist/SHA256SUMS"
JSONFMT_RELEASE_SIGNING_KEY="$(cat "$keys/release.pem")" bash "$fake/scripts/sign-release.sh" "$dist" >"$tmp/out" 2>&1 || { no "signs"; cat "$tmp/out"; }
expect "signs SHA256SUMS" openssl dgst -sha256 -verify "$pub" -signature "$dist/SHA256SUMS.sig" "$dist/SHA256SUMS"
expect "attaches the committed public key" cmp -s "$pub" "$dist/jsonfmt-release-signing.pub.pem"
expect "never prints the private key" bash -c '! grep -q "PRIVATE KEY" "$1"' _ "$tmp/out"
expect "leaves no key file behind in the release folder" bash -c '! grep -rl "PRIVATE KEY" "$1"' _ "$dist"
echo "tampered" >>"$dist/SHA256SUMS"
expect "a changed SHA256SUMS no longer verifies" bash -c '! openssl dgst -sha256 -verify "$1" -signature "$2" "$3" >/dev/null 2>&1' _ "$pub" "$dist/SHA256SUMS.sig" "$dist/SHA256SUMS"

echo "== verify-release-assets.sh: the asset contract (one CLI archive; set, checksum and signature checks)"
# Only the set/checksum/signature results are asserted here; the archive's stub binary is a
# shell script, so the per-archive architecture check fails by design and is ignored.
cdist="$tmp/contract"; mkdir -p "$cdist" "$tmp/cb/jsonfmt-cli-0.0.0-linux-x64"
printf '#!/bin/sh\necho "jsonfmt 0.0.0"\n' >"$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/jsonfmt"; chmod 755 "$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/jsonfmt"
for f in LICENSE README.md CLI.md THIRD-PARTY-NOTICES.html; do echo doc >"$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/$f"; done
(cd "$tmp/cb" && tar -czf "$cdist/jsonfmt-cli-0.0.0-linux-x64.tar.gz" jsonfmt-cli-0.0.0-linux-x64)
bash "$fake/scripts/checksums.sh" "$cdist" 0.0.0 >/dev/null || no "checksums.sh on the contract set"
expect "manifest.json records the platform name" grep -q '"platform": "linux-x64"' "$cdist/manifest.json"
expect "manifest.json records the target triple" grep -q '"target": "x86_64-unknown-linux-gnu"' "$cdist/manifest.json"
vra() { bash "$fake/scripts/verify-release-assets.sh" "$cdist" 0.0.0 --target x86_64-unknown-linux-gnu --cli-only --complete "$@" >"$tmp/vout" 2>&1; }
has() { grep -Fq -- "$1" "$tmp/vout"; }
vra --unsigned
expect "--unsigned: the 1 package plus SHA256SUMS and manifest.json is the complete set" has "PASS  exactly the 1 expected assets plus SHA256SUMS manifest.json"
expect "--unsigned: the signature is reported as not checked yet, not as passed" has "SKIP  release signature (--unsigned"
signc() { JSONFMT_RELEASE_SIGNING_KEY="$(cat "$keys/release.pem")" bash "$fake/scripts/sign-release.sh" "$cdist" >/dev/null 2>&1; }
signc || no "sign the contract set"
vra
expect "signed set: 14-file-style set accepted (package + 4 release files)" has "PASS  exactly the 1 expected assets plus SHA256SUMS manifest.json SHA256SUMS.sig jsonfmt-release-signing.pub.pem"
expect "signed set: SHA256SUMS lines are well formed" has "PASS  SHA256SUMS lines are well formed"
expect "signed set: no duplicate entries" has "PASS  SHA256SUMS has no duplicate entries"
expect "signed set: lists exactly the expected packages" has "PASS  SHA256SUMS lists exactly the 1 release packages"
expect "signed set: manifest has one entry per line" has "PASS  manifest.json has one entry per SHA256SUMS line"
expect "signed set: signature verifies with the committed key" has "PASS  SHA256SUMS.sig verifies with the committed release public key"
vra --unsigned
expect "--unsigned refuses a set that already carries signature files" has "FAIL  asset set differs"
case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*) expect "on Windows the extracted Unix executable bit is SKIPPED, not failed" has "SKIP  jsonfmt-cli-0.0.0-linux-x64.tar.gz: extracted jsonfmt executable bit" ;;
  *) expect "on a POSIX host the extracted executable bit is checked" has "PASS  jsonfmt-cli-0.0.0-linux-x64.tar.gz: extracted jsonfmt is executable" ;;
esac
expect "the archive listing mode is checked on every host" has "PASS  jsonfmt-cli-0.0.0-linux-x64.tar.gz: permissions (binaries 755, documents 644)"
echo extra >"$cdist/unexpected.txt"; vra
expect "an unexpected extra file fails the set check" has "FAIL  asset set differs"
rm "$cdist/unexpected.txt"
cp "$cdist/SHA256SUMS" "$tmp/c.sums"
cat "$tmp/c.sums" "$tmp/c.sums" >"$cdist/SHA256SUMS"; signc; vra
expect "a package listed twice (validly signed) fails" has "FAIL  SHA256SUMS lists files more than once"
{ cat "$tmp/c.sums"; echo "0000  ../escape"; } >"$cdist/SHA256SUMS"
JSONFMT_RELEASE_SIGNING_KEY="$(cat "$keys/release.pem")" openssl dgst -sha256 -sign "$keys/release.pem" -out "$cdist/SHA256SUMS.sig" "$cdist/SHA256SUMS"; vra
expect "a malformed or path-like entry (validly signed) fails" has "FAIL  SHA256SUMS has malformed lines"
: >"$cdist/SHA256SUMS"; openssl dgst -sha256 -sign "$keys/release.pem" -out "$cdist/SHA256SUMS.sig" "$cdist/SHA256SUMS"; vra
expect "an empty SHA256SUMS (validly signed) fails" has "FAIL  SHA256SUMS has malformed lines"
cp "$tmp/c.sums" "$cdist/SHA256SUMS"; openssl dgst -sha256 -sign "$keys/wrong.pem" -out "$cdist/SHA256SUMS.sig" "$cdist/SHA256SUMS"; vra
expect "a signature by another key fails" has "FAIL  SHA256SUMS.sig does not verify with the committed release public key"
signc; cp "$keys/wrong.pem" "$tmp/w.pem"; openssl pkey -in "$tmp/w.pem" -pubout -out "$cdist/jsonfmt-release-signing.pub.pem" 2>/dev/null; vra
expect "an attached public key that is not the committed one fails" has "FAIL  jsonfmt-release-signing.pub.pem differs from the committed public key"

echo "== verify-release-assets.sh: an archive whose listing fails is never extracted"
# release-sign.yml verifies build artifacts in a privileged context: nothing from an archive
# with unexpected, unsafe or non-regular members may be written to disk.
ca="jsonfmt-cli-0.0.0-linux-x64.tar.gz"; cp "$cdist/$ca" "$tmp/c.tgz"
echo extra >"$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/extra.sh"
(cd "$tmp/cb" && tar -czf "$cdist/$ca" jsonfmt-cli-0.0.0-linux-x64); vra --unsigned || true
expect "an archive with an unexpected member is not extracted" has "FAIL  $ca: not extracted (its listing failed the checks above)"
expect "... and nothing from it is reported as extracted" bash -c '! grep -Fq "PASS  $1: extracts" "$2"' _ "$ca" "$tmp/vout"
rm "$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/extra.sh"
mv "$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/LICENSE" "$tmp/LICENSE.real"
if ln -s /etc/passwd "$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/LICENSE" 2>/dev/null && [[ -L "$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/LICENSE" ]]; then
  (cd "$tmp/cb" && tar -czf "$cdist/$ca" jsonfmt-cli-0.0.0-linux-x64); vra --unsigned || true
  expect "an archive with a symbolic link member is not extracted" has "FAIL  $ca: not extracted (its listing failed the checks above)"
  rm "$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/LICENSE"
else
  rm -f "$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/LICENSE"
  echo "  SKIP  symbolic-link member (this system cannot create symbolic links; checked on Linux/macOS CI)"
fi
mv "$tmp/LICENSE.real" "$tmp/cb/jsonfmt-cli-0.0.0-linux-x64/LICENSE"
cp "$tmp/c.tgz" "$cdist/$ca"; vra --unsigned || true
expect "the unchanged archive still extracts" has "PASS  $ca: extracts"

echo "== install.sh with the generated key embedded (no override)"
# The real flow: the script trusts only its embedded key. A throwaway Linux CLI release.
src="$tmp/releases/v0.0.1"; mkdir -p "$src" "$tmp/b/jsonfmt-cli-0.0.1-linux-x64"
printf '#!/bin/sh\necho "jsonfmt 0.0.1"\n' >"$tmp/b/jsonfmt-cli-0.0.1-linux-x64/jsonfmt"; chmod 755 "$tmp/b"/*/jsonfmt
(cd "$tmp/b" && tar -czf "$src/jsonfmt-cli-0.0.1-linux-x64.tar.gz" jsonfmt-cli-0.0.1-linux-x64)
(cd "$src" && { sha256sum -b -- * 2>/dev/null || shasum -a 256 -b -- *; } >SHA256SUMS)
fakes="$tmp/fakes"; mkdir -p "$fakes"
printf '#!/bin/sh\ncase "$1" in -m) echo x86_64 ;; *) echo Linux ;; esac\n' >"$fakes/uname"
printf '#!/bin/sh\necho "glibc 2.39"\n' >"$fakes/getconf"
printf '#!/bin/sh\necho 1000\n' >"$fakes/id"; chmod 755 "$fakes"/*
inst() { env -u JSONFMT_INSTALL_PUBLIC_KEY_FILE HOME="$tmp/home" PATH="$fakes:$PATH" JSONFMT_INSTALL_SOURCE="$tmp/releases" sh "$fake/install.sh" --yes --cli-only --version 0.0.1; }
openssl dgst -sha256 -sign "$keys/wrong.pem" -out "$src/SHA256SUMS.sig" "$src/SHA256SUMS"
fails "a release signed with another key is refused by the embedded key" "is not signed with the JSON Formatter release key" inst
openssl dgst -sha256 -sign "$keys/release.pem" -out "$src/SHA256SUMS.sig" "$src/SHA256SUMS"
if inst >"$tmp/out" 2>&1; then ok "a release signed with the release key installs"; else no "install with the embedded key"; cat "$tmp/out"; fi
expect "no test-key warning without the override" bash -c '! grep -q "testing only" "$1"' _ "$tmp/out"

echo "release signing tests: $passed passed, $failed failed"
[[ $failed -eq 0 ]]
