#!/usr/bin/env bash
# End-to-end test of install.sh with this target's REAL release packages (release.yml, build
# job, macOS and Linux runners). The packages are copied into a local release folder signed
# with a throwaway key (the release key signs only in release-sign.yml), and install.sh runs
# against it with a temporary HOME: desktop app + CLI, reinstall over itself, uninstall,
# CLI only, a tampered package. On macOS also: the installed app's code signature, and the
# quarantine handling on a quarantined download.
# CI only: it runs the real installer flow (in a temporary HOME, never the runner user's).
# Usage: bash scripts/test-install-e2e.sh <dist-dir> <version> <target>
set -uo pipefail
dist="$(cd "${1:?dist dir}" && pwd)"; version="${2:?version}"; target="${3:?target}"
repo="$(cd "$(dirname "$0")/.." && pwd)"
base="${version%%-*}"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
passed=0; failed=0
ok() { passed=$((passed + 1)); echo "  ok    $*"; }
no() { failed=$((failed + 1)); echo "::error::install.sh e2e: $*"; echo "  FAIL  $*"; }
expect() { local d="$1"; shift; if "$@"; then ok "$d"; else no "$d"; fi; }

source "$repo/scripts/archive-lib.sh" # platform_id: asset names (BUILD.md "Release assets")
case "$target" in
  *apple-darwin) os=mac; app_pkg="jsonfmt-$base-$(platform_id "$target").dmg" ;;
  *linux-gnu) os=linux; app_pkg="jsonfmt-$base-$(platform_id "$target")-portable.tar.gz" ;;
  *) echo "install.sh does not handle $target (Windows uses install.ps1)"; exit 0 ;;
esac
cli_pkg="jsonfmt-cli-$base-$(platform_id "$target").tar.gz"

openssl ecparam -name prime256v1 -genkey -noout 2>/dev/null | openssl pkcs8 -topk8 -nocrypt -out "$tmp/key.pem"
openssl pkey -in "$tmp/key.pem" -pubout -out "$tmp/key.pub"
make_release() { # <label> <files...>: copies the packages and signs a fresh SHA256SUMS
  # The packages get the file names install.sh expects for <label> (they carry X.Y.Z).
  local d="$tmp/releases/v$1" label_base="${1%%-*}"; shift; mkdir -p "$d"
  for f in "$@"; do cp "$dist/$f" "$d/${f/-$base-/-$label_base-}"; done
  (cd "$d" && { sha256sum -b -- * 2>/dev/null || shasum -a 256 -b -- *; } >SHA256SUMS)
  openssl dgst -sha256 -sign "$tmp/key.pem" -out "$d/SHA256SUMS.sig" "$d/SHA256SUMS"
}
make_release "$version" "$cli_pkg" "$app_pkg"

home="$tmp/home"; mkdir -p "$home/Documents"; echo '{"keep":true}' >"$home/Documents/data.json"
inst() { env -u XDG_DATA_HOME -u XDG_STATE_HOME HOME="$home" JSONFMT_INSTALL_SOURCE="$tmp/releases" \
  JSONFMT_INSTALL_PUBLIC_KEY_FILE="$tmp/key.pub" sh "$repo/install.sh" --yes "$@" >"$tmp/out" 2>&1; }
show() { sed 's/^/        | /' "$tmp/out"; }
bin="$home/.local/bin"
if [[ $os == mac ]]; then app="$home/Applications/JSON Formatter.app"; else app="$home/.local/share/jsonfmt"; fi

echo "== desktop app + CLI ($target)"
inst --version "$version" || { no "install"; show; }
expect "jsonfmt reports $base" test "$("$bin/jsonfmt" --version)" = "jsonfmt $base"
expect "jsonfmt-gui reports $base" test "$("$bin/jsonfmt-gui" --version)" = "jsonfmt-gui $base"
expect "the installed jsonfmt processes JSON" test "$(printf '{"b":1,"a":2}' | "$bin/jsonfmt" minify --sort-keys)" = '{"a":2,"b":1}'
if [[ $os == mac ]]; then
  expect "the installed app's code signature is valid" codesign --verify --deep --strict "$app"
  echo "  info  Gatekeeper assessment (expected: rejected, unnotarized; Gate 4 waiver):"
  spctl --assess --type execute -vv "$app" 2>&1 | sed 's/^/        | /' || true
else
  expect "desktop entry written" test -f "$home/.local/share/applications/io.github.zuhaibsohail163.jsonfmt.desktop"
  if command -v desktop-file-validate >/dev/null; then
    expect "desktop entry is valid" desktop-file-validate "$home/.local/share/applications/io.github.zuhaibsohail163.jsonfmt.desktop"
  fi
fi
inst --version "$version" || { no "reinstall"; show; }
expect "reinstall over itself works" test "$("$bin/jsonfmt" --version)" = "jsonfmt $base"
expect "no staging leftovers" test -z "$(find "$home" -name '*.jsonfmt-new' -o -name '*.jsonfmt-old')"

if [[ $os == mac ]]; then
  echo "== quarantine handling (macOS)"
  # A download made by a browser carries com.apple.quarantine; the installer must keep it
  # unless asked, and remove it only from the installed app when asked.
  make_release "$version-q" "$cli_pkg" "$app_pkg"
  mv "$tmp/releases/v$version-q" "$tmp/q"; rm -rf "$tmp/releases/v$version"; mv "$tmp/q" "$tmp/releases/v$version"
  xattr -w com.apple.quarantine "0083;$(printf '%x' "$(date +%s)");Safari;" "$tmp/releases/v$version/$app_pkg"
  echo quarantined >"$home/Documents/other-download.txt"
  xattr -w com.apple.quarantine "0083;$(printf '%x' "$(date +%s)");Safari;" "$home/Documents/other-download.txt"
  inst --version "$version" --keep-quarantine || { no "install (keep quarantine)"; show; }
  if xattr -r "$app" 2>/dev/null | grep -q com.apple.quarantine; then
    ok "quarantine of the download carries over to the installed app"
    expect "unattended run keeps it and explains Open Anyway" grep -q "Kept the quarantine attribute" "$tmp/out"
    inst --version "$version" --remove-quarantine || { no "install (remove quarantine)"; show; }
    expect "--remove-quarantine removes it from the installed app" bash -c '! xattr -r "$1" 2>/dev/null | grep -q com.apple.quarantine' _ "$app"
  else
    echo "  info  this runner did not carry the quarantine attribute into the installed app; removal not exercised"
  fi
  expect "other files keep their quarantine" bash -c 'xattr "$1" | grep -q com.apple.quarantine' _ "$home/Documents/other-download.txt"
  expect "the app still runs" test "$("$bin/jsonfmt-gui" --version)" = "jsonfmt-gui $base"
fi

echo "== refusal of a tampered package"
# A correctly signed 9.9.9 release whose package is changed after signing: install.sh must
# reach the checksum comparison and refuse there (not earlier, e.g. on a missing file).
make_release 9.9.9 "$cli_pkg" "$app_pkg"
printf 'x' >>"$tmp/releases/v9.9.9/${app_pkg/-$base-/-9.9.9-}"
before="$("$bin/jsonfmt" --version)"
if inst --version 9.9.9; then no "a tampered package was installed"
elif grep -q 'does not match the signed SHA256SUMS' "$tmp/out"; then ok "a tampered package is refused"
else no "a tampered package is refused by the checksum check"; show; fi
expect "the installed version is untouched" test "$("$bin/jsonfmt" --version)" = "$before"

echo "== uninstall"
inst --uninstall || { no "uninstall"; show; }
expect "the app is removed" test ! -e "$app"
expect "the command links are removed" test ! -e "$bin/jsonfmt" -a ! -L "$bin/jsonfmt" -a ! -L "$bin/jsonfmt-gui"
expect "user documents are kept" grep -q keep "$home/Documents/data.json"

echo "== CLI only"
inst --cli-only --version "$version" || { no "CLI-only install"; show; }
expect "jsonfmt (CLI only) reports $base" test "$("$bin/jsonfmt" --version)" = "jsonfmt $base"
expect "no app with --cli-only" test ! -e "$app"
inst --uninstall || no "CLI-only uninstall"
expect "CLI-only uninstall removes jsonfmt" test ! -e "$bin/jsonfmt"

echo "install.sh end to end ($target): $passed passed, $failed failed"
[[ $failed -eq 0 ]]
