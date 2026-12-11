#!/usr/bin/env bash
# Regression tests for install.sh (ADR 0013). No network and no real installation: every run
# uses a temporary HOME, a local release folder (JSONFMT_INSTALL_SOURCE) signed with a
# throwaway key, stub jsonfmt/jsonfmt-gui programs and fake platform tools (uname, getconf,
# sysctl, id, hdiutil, ditto, xattr), so both the Linux and the macOS paths run on any host.
# The real packages are exercised by scripts/test-install-e2e.sh in release.yml.
# Usage: bash scripts/test-install.sh        (needs openssl, tar, sha256sum or shasum)
set -uo pipefail
repo="$(cd "$(dirname "$0")/.." && pwd)"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT
passed=0; failed=0
ok() { passed=$((passed + 1)); echo "  ok    $*"; }
no() { failed=$((failed + 1)); echo "  FAIL  $*"; }
expect() { local d="$1"; shift; if "$@"; then ok "$d"; else no "$d"; fi; }
command -v openssl >/dev/null || { echo "openssl is required" >&2; exit 1; }
sha256() { if command -v sha256sum >/dev/null; then sha256sum -b "$@"; else shasum -a 256 -b "$@"; fi; }
# Git for Windows: make `ln -s` create links that `[ -L ]` recognises.
case "$(uname -s)" in MINGW* | MSYS* | CYGWIN*) export MSYS=winsymlinks:lnk ;; esac

# ---- fake platform tools ---------------------------------------------------------------------
fakes="$tmp/fakes"; mkdir -p "$fakes"
cat >"$fakes/uname" <<'EOF'
#!/bin/sh
case "${1:-}" in -m) echo "$FAKE_ARCH" ;; *) echo "$FAKE_OS" ;; esac
EOF
cat >"$fakes/getconf" <<'EOF'
#!/bin/sh
[ -n "${FAKE_GLIBC:-}" ] || exit 1
echo "glibc $FAKE_GLIBC"
EOF
cat >"$fakes/sysctl" <<'EOF'
#!/bin/sh
echo "${FAKE_TRANSLATED:-0}"
EOF
cat >"$fakes/id" <<'EOF'
#!/bin/sh
echo "${FAKE_UID:-1000}"
EOF
# A fake disk image is a tar.gz; "attach" unpacks it at the mount point.
cat >"$fakes/hdiutil" <<'EOF'
#!/bin/sh
case "$1" in
  attach) shift; mnt=""; img=""
    while [ $# -gt 0 ]; do case "$1" in -mountpoint) mnt="$2"; shift ;; -*) ;; *) img="$1" ;; esac; shift; done
    mkdir -p "$mnt" && tar -xzf "$img" -C "$mnt" ;;
  detach) rm -rf "$2" ;;
  *) exit 1 ;;
esac
EOF
cat >"$fakes/ditto" <<'EOF'
#!/bin/sh
cp -R "$1" "$2"
EOF
# Quarantine is modelled as a marker file: <dir>/.fake-quarantine, or .<name>.fake-quarantine next to a file.
cat >"$fakes/xattr" <<'EOF'
#!/bin/sh
marker() { if [ -d "$1" ]; then echo "$1/.fake-quarantine"; else echo "$(dirname "$1")/.$(basename "$1").fake-quarantine"; fi; }
case "$1" in
  -r) if [ -d "$2" ]; then find "$2" -name .fake-quarantine | sed 's/$/: com.apple.quarantine/'
      elif [ -f "$(marker "$2")" ]; then echo "$2: com.apple.quarantine"; fi ;;
  -dr) if [ -d "$3" ]; then find "$3" -name .fake-quarantine -exec rm -f {} +; else rm -f "$(marker "$3")"; fi ;;
  *) exit 1 ;;
esac
EOF
# ldconfig -p: the GUI runtime libraries, minus those named in FAKE_MISSING_LIBS.
cat >"$fakes/ldconfig" <<'EOF'
#!/bin/sh
echo "8 libs found in cache"
for so in libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 libXi.so.6 libxcb.so.1 libxkbcommon.so.0 libxkbcommon-x11.so.0 libwayland-client.so.0 libc.so.6; do
  case " ${FAKE_MISSING_LIBS:-} " in *" $so "*) continue ;; esac
  printf '\t%s (libc6,x86-64) => /usr/lib/x86_64-linux-gnu/%s\n' "$so" "$so"
done
EOF
chmod 755 "$fakes"/*

# ---- keys and releases -------------------------------------------------------------------------
newkey() { openssl ecparam -name prime256v1 -genkey -noout 2>/dev/null | openssl pkcs8 -topk8 -nocrypt -out "$1.key"; openssl pkey -in "$1.key" -pubout -out "$1.pub"; }
newkey "$tmp/test"; newkey "$tmp/other"
src="$tmp/releases"

stub() { # <path> <output line>
  printf '#!/bin/sh\n[ "$1" = --version ] && echo "%s"\n' "$2" >"$1"; chmod 755 "$1"
}
# make_release <version> [options: report=<version the binaries print>, quarantine, only=<target>,
#   bundle=<macOS app name; default SyntaxDesk.app, "JSON Formatter.app" for a v0.2.x-style release>,
#   noicon: a Linux portable archive without jsonfmt-gui.png, like v0.2.x]
make_release() {
  local v="$1"; shift
  local report="$v" quarantine=0 only="" bundle="SyntaxDesk.app" icon=1
  for o in "$@"; do case "$o" in report=*) report="${o#report=}" ;; quarantine) quarantine=1 ;; noicon) icon=0 ;; only=*) only="${o#only=}" ;; bundle=*) bundle="${o#bundle=}" ;; esac; done
  local d="$src/v$v" b="$tmp/build-$v"; rm -rf "$d" "$b"; mkdir -p "$d" "$b"
  local t
  for t in linux-x64 osx-arm64 osx-x64; do # platform names (BUILD.md "Release assets")
    [[ -z "$only" || "$only" == "$t" ]] || continue
    mkdir -p "$b/jsonfmt-cli-$v-$t"; stub "$b/jsonfmt-cli-$v-$t/jsonfmt" "jsonfmt $report"
    (cd "$b" && tar -czf "$d/jsonfmt-cli-$v-$t.tar.gz" "jsonfmt-cli-$v-$t")
    if [[ "$t" == linux-* ]]; then
      local p="jsonfmt-$v-$t-portable"; mkdir -p "$b/$p"
      stub "$b/$p/jsonfmt" "jsonfmt $report"; stub "$b/$p/jsonfmt-gui" "jsonfmt-gui $report"
      [[ $icon -eq 1 ]] && echo "fake icon" >"$b/$p/jsonfmt-gui.png"
      (cd "$b" && tar -czf "$d/$p.tar.gz" "$p")
    else
      local a="$b/dmg-$t/$bundle"; mkdir -p "$a/Contents/MacOS"
      stub "$a/Contents/MacOS/jsonfmt" "jsonfmt $report"; stub "$a/Contents/MacOS/jsonfmt-gui" "jsonfmt-gui $report"
      [[ $quarantine -eq 1 ]] && touch "$a/.fake-quarantine"
      (cd "$b/dmg-$t" && tar -czf "$d/jsonfmt-$v-$t.dmg" "$bundle")
    fi
  done
  (cd "$d" && sha256 -- * >SHA256SUMS)
  openssl dgst -sha256 -sign "$tmp/test.key" -out "$d/SHA256SUMS.sig" "$d/SHA256SUMS"
}

# run_install <home> [env assignments...] -- [install.sh args...]; output in $tmp/out
run_install() {
  local home="$1"; shift
  local envs=()
  while [[ $# -gt 0 && "$1" != -- ]]; do envs+=("$1"); shift; done
  [[ "${1:-}" == -- ]] && shift
  mkdir -p "$home"
  env -u XDG_DATA_HOME -u XDG_STATE_HOME -u JSONFMT_VERSION -u JSONFMT_BIN_DIR -u JSONFMT_APP_DIR \
    HOME="$home" PATH="$fakes:$PATH" TMPDIR="$tmp" \
    FAKE_OS=Linux FAKE_ARCH=x86_64 FAKE_GLIBC=2.35 \
    JSONFMT_INSTALL_SOURCE="$src" JSONFMT_INSTALL_PUBLIC_KEY_FILE="$tmp/test.pub" \
    "${envs[@]+"${envs[@]}"}" sh "$repo/install.sh" --yes "$@" >"$tmp/out" 2>&1
}
says() { grep -Fq -- "$1" "$tmp/out"; }
show_out() { sed 's/^/        | /' "$tmp/out"; }
nothing_installed() { [[ ! -e "$1/.local/bin/jsonfmt" && ! -L "$1/.local/bin/jsonfmt" && ! -e "$1/.local/state/jsonfmt-install/receipt" && ! -e "$1/.local/share/jsonfmt" && ! -e "$1/Applications/JSON Formatter.app" && ! -e "$1/Applications/SyntaxDesk.app" ]]; }
runs() { [[ "$("$1" --version 2>/dev/null)" == "$2" ]]; }
no_leftovers() { ! find "$1" -name '*.jsonfmt-new' -o -name '*.jsonfmt-old' | grep -q .; }

make_release 1.0.0
make_release 1.0.1

echo "== Linux: desktop app + CLI"
h="$tmp/home-linux"
mkdir -p "$h/.local/bin" "$h/.local/share" "$h/.config/jsonfmt" "$h/Documents"
echo keep >"$h/.local/bin/other-tool"; echo keep >"$h/.local/share/notes.txt"
echo keep >"$h/.config/jsonfmt/settings"; echo keep >"$h/Documents/data.json"
run_install "$h" -- --version 1.0.0 || { no "install 1.0.0"; show_out; }
expect "installs the program files in ~/.local/share/jsonfmt" runs "$h/.local/share/jsonfmt/jsonfmt-gui" "jsonfmt-gui 1.0.0"
expect "links jsonfmt into ~/.local/bin" test -L "$h/.local/bin/jsonfmt"
expect "the jsonfmt link runs version 1.0.0" runs "$h/.local/bin/jsonfmt" "jsonfmt 1.0.0"
expect "links jsonfmt-gui into ~/.local/bin" runs "$h/.local/bin/jsonfmt-gui" "jsonfmt-gui 1.0.0"
expect "writes a desktop entry" grep -q '^Exec=".*/.local/share/jsonfmt/jsonfmt-gui" %f$' "$h/.local/share/applications/io.github.zuhaibsohail163.jsonfmt.desktop"
expect "the desktop entry shows the SyntaxDesk icon from the archive" grep -qx "Icon=$h/.local/share/jsonfmt/jsonfmt-gui.png" "$h/.local/share/applications/io.github.zuhaibsohail163.jsonfmt.desktop"
expect "the icon is installed in the program folder" test -f "$h/.local/share/jsonfmt/jsonfmt-gui.png"
expect "records what it installed" grep -qx "mode app" "$h/.local/state/jsonfmt-install/receipt"
expect "marks the program folder as its own" test -f "$h/.local/share/jsonfmt/.jsonfmt-install"
expect "reports the verified signature" says "Verified: release signature and SHA-256"
expect "warns that a test key is trusted" says "testing only"
expect "explains how to add ~/.local/bin to PATH" says 'export PATH='

run_install "$h" -- --version 1.0.0 || { no "reinstall 1.0.0"; show_out; }
expect "reinstalling the same version works" runs "$h/.local/bin/jsonfmt" "jsonfmt 1.0.0"
run_install "$h" -- --version 1.0.1 || { no "upgrade to 1.0.1"; show_out; }
expect "upgrade: jsonfmt is 1.0.1" runs "$h/.local/bin/jsonfmt" "jsonfmt 1.0.1"
expect "upgrade: jsonfmt-gui is 1.0.1" runs "$h/.local/bin/jsonfmt-gui" "jsonfmt-gui 1.0.1"
expect "upgrade: one jsonfmt entry in ~/.local/bin" test "$(find "$h/.local/bin" -name 'jsonfmt*' | wc -l | tr -d ' ')" -eq 2
expect "upgrade: no staging leftovers" no_leftovers "$h"
expect "upgrade: receipt shows 1.0.1" grep -qx "version 1.0.1" "$h/.local/state/jsonfmt-install/receipt"

# A failed upgrade leaves the working installation alone.
make_release 1.0.2
printf 'garbage' >>"$src/v1.0.2/jsonfmt-1.0.2-linux-x64-portable.tar.gz"
if run_install "$h" -- --version 1.0.2; then no "tampered upgrade was installed"; else ok "a tampered package is refused"; fi
expect "the refusal names the checksum mismatch" says "does not match the signed SHA256SUMS"
expect "after a refused upgrade 1.0.1 still works" runs "$h/.local/bin/jsonfmt" "jsonfmt 1.0.1"

if run_install "$h" -- --cli-only --version 1.0.1; then no "switched to --cli-only over an app install"; else ok "switching modes without --uninstall is refused"; fi
expect "the refusal explains --uninstall" says "run with --uninstall first"

# A receipt edited to name other paths cannot make --uninstall delete them.
printf 'dir %s\nfile %s\nlink %s\n' "$h/Documents" "$h/.local/share/notes.txt" "$h/.local/bin/other-tool" >>"$h/.local/state/jsonfmt-install/receipt"
run_install "$h" -- --uninstall || { no "uninstall"; show_out; }
expect "uninstall keeps a folder that is not JSON Formatter (edited receipt)" grep -qx keep "$h/Documents/data.json"
expect "uninstall reports what it kept" says "Kept $h/Documents"
expect "uninstall removes the program files" test ! -e "$h/.local/share/jsonfmt"
expect "uninstall removes the command links" test ! -e "$h/.local/bin/jsonfmt" -a ! -L "$h/.local/bin/jsonfmt" -a ! -L "$h/.local/bin/jsonfmt-gui"
expect "uninstall removes the desktop entry" test ! -e "$h/.local/share/applications/io.github.zuhaibsohail163.jsonfmt.desktop"
expect "uninstall removes the receipt" test ! -e "$h/.local/state/jsonfmt-install/receipt"
for f in .local/bin/other-tool .local/share/notes.txt .config/jsonfmt/settings Documents/data.json; do
  expect "user file $f is kept" grep -qx keep "$h/$f"
done
run_install "$h" -- --uninstall || no "second uninstall"
expect "uninstalling again is harmless" says "Nothing to uninstall"
make_release 1.1.0 only=linux-x64 noicon
run_install "$h" -- --version 1.1.0 || { no "install a release without an icon"; show_out; }
expect "an archive without the icon (v0.2.x) falls back to a theme icon" grep -qx "Icon=accessories-text-editor" "$h/.local/share/applications/io.github.zuhaibsohail163.jsonfmt.desktop"
run_install "$h" -- --version 1.0.1 || { no "upgrade to a release with an icon"; show_out; }
expect "upgrading to an archive with the icon switches the desktop entry to it" grep -qx "Icon=$h/.local/share/jsonfmt/jsonfmt-gui.png" "$h/.local/share/applications/io.github.zuhaibsohail163.jsonfmt.desktop"
run_install "$h" -- --uninstall || no "uninstall after icon tests"
expect "uninstall removes the icon with the program folder" test ! -e "$h/.local/share/jsonfmt/jsonfmt-gui.png"

echo "== Linux: CLI only"
h="$tmp/home-cli"
run_install "$h" -- --cli-only --version 1.0.0 || { no "cli install"; show_out; }
expect "installs a regular jsonfmt file" test -f "$h/.local/bin/jsonfmt" -a ! -L "$h/.local/bin/jsonfmt"
expect "jsonfmt runs 1.0.0" runs "$h/.local/bin/jsonfmt" "jsonfmt 1.0.0"
expect "no desktop app with --cli-only" test ! -e "$h/.local/share/jsonfmt" -a ! -e "$h/.local/bin/jsonfmt-gui"
run_install "$h" -- --cli-only --version 1.0.1 || { no "cli upgrade"; show_out; }
expect "CLI upgrade to 1.0.1" runs "$h/.local/bin/jsonfmt" "jsonfmt 1.0.1"
expect "CLI upgrade leaves no temporary files" test -z "$(find "$h/.local/bin" -name '.jsonfmt.new.*')"
run_install "$h" -- --uninstall || no "cli uninstall"
expect "CLI uninstall removes jsonfmt" test ! -e "$h/.local/bin/jsonfmt"

h="$tmp/home-custom"
run_install "$h" -- --cli-only --version 1.0.0 --bin-dir "$h/tools/bin" || { no "custom bin dir"; show_out; }
expect "--bin-dir is honoured" runs "$h/tools/bin/jsonfmt" "jsonfmt 1.0.0"
run_install "$h" JSONFMT_BIN_DIR="$h/tools/bin" -- --uninstall || no "uninstall custom"
expect "uninstall with the same --bin-dir" test ! -e "$h/tools/bin/jsonfmt"

echo "== refusals (nothing is installed)"
h="$tmp/home-foreign"; mkdir -p "$h/.local/bin"; echo "#!/bin/sh" >"$h/.local/bin/jsonfmt"
if run_install "$h" -- --version 1.0.0; then no "overwrote a jsonfmt it did not install"; else ok "a foreign ~/.local/bin/jsonfmt is not replaced"; fi
expect "the foreign file is unchanged" grep -qx '#!/bin/sh' "$h/.local/bin/jsonfmt"

h="$tmp/home-foreign-dir"; mkdir -p "$h/.local/share/jsonfmt"; echo mine >"$h/.local/share/jsonfmt/file"
if run_install "$h" -- --version 1.0.0; then no "replaced a foreign ~/.local/share/jsonfmt"; else ok "a foreign program folder is not replaced"; fi
expect "the foreign folder is unchanged" grep -qx mine "$h/.local/share/jsonfmt/file"
mkdir -p "$h/.local/state/jsonfmt-install"; printf 'mode app\nversion 1.0.0\ndir %s\n' "$h/.local/share/jsonfmt" >"$h/.local/state/jsonfmt-install/receipt"
if run_install "$h" -- --version 1.0.0; then no "replaced a folder without the marker (receipt edited)"; else ok "a receipt alone does not let it replace a folder without its marker"; fi
expect "that folder is unchanged too" grep -qx mine "$h/.local/share/jsonfmt/file"

refused() { # <description> <expected message> <run_install args...>
  local d="$1" m="$2"; shift 2
  local h="$tmp/home-refused-$RANDOM"
  if run_install "$h" "$@"; then no "$d (was installed)"; show_out
  elif ! says "$m"; then no "$d (message)"; show_out
  elif ! nothing_installed "$h"; then no "$d (left files behind)"
  else ok "$d"; fi
}
cp -R "$src/v1.0.0" "$src/v1.0.3"
for f in "$src/v1.0.3"/*; do case "$f" in *1.0.0*) mv "$f" "${f/1.0.0/1.0.3}" ;; esac; done
(cd "$src/v1.0.3" && sed 's/1\.0\.0/1.0.3/g' SHA256SUMS >S && mv S SHA256SUMS) # edited after signing
refused "an edited SHA256SUMS fails the signature" "is not signed with the JSON Formatter release key" -- --version 1.0.3
refused "a signature by another key is refused" "is not signed with the JSON Formatter release key" JSONFMT_INSTALL_PUBLIC_KEY_FILE="$tmp/other.pub" -- --version 1.0.0
make_release 1.0.4; rm "$src/v1.0.4/SHA256SUMS.sig"
refused "a release without SHA256SUMS.sig is refused" "SHA256SUMS.sig is missing" -- --version 1.0.4
make_release 1.0.5 report=9.9.9
refused "binaries reporting another version are refused" "reports 'jsonfmt 9.9.9'" -- --version 1.0.5
make_release 1.0.6; : >"$src/v1.0.6/SHA256SUMS.sig"
refused "an empty signature is refused" "is not signed" -- --version 1.0.6
refused "without the release key in the script, nothing is installed" "release key" JSONFMT_INSTALL_PUBLIC_KEY_FILE= -- --version 1.0.0
refused "glibc older than 2.35 is refused" "older than 2.35" FAKE_GLIBC=2.31 -- --version 1.0.0
refused "a non-glibc Linux is refused" "does not use glibc" FAKE_GLIBC= -- --version 1.0.0
refused "Linux on arm64 is refused (no build)" "no Linux build for aarch64" FAKE_ARCH=aarch64 -- --version 1.0.0
refused "running as root is refused" "do not run this with sudo" FAKE_UID=0 -- --version 1.0.0
refused "an unsupported system is refused" "unsupported system" FAKE_OS=FreeBSD -- --version 1.0.0
refused "an invalid version is refused" "is not a version" -- --version 1.0
refused "an unknown option is refused" "unknown option --frobnicate" -- --frobnicate
refused "a test key without a local release folder is refused" "only for tests with JSONFMT_INSTALL_SOURCE" JSONFMT_INSTALL_SOURCE= -- --version 1.0.0
refused "missing GUI libraries are reported with the packages to install" "sudo apt install libxkbcommon-x11-0 libwayland-client0" FAKE_MISSING_LIBS="libxkbcommon-x11.so.0 libwayland-client.so.0" -- --version 1.0.0
expect "the message offers --cli-only" says "--cli-only"
expect "and names the Fedora packages" says "sudo dnf install libxkbcommon-x11 libwayland-client"
h="$tmp/home-nolibs"
run_install "$h" FAKE_MISSING_LIBS="libX11.so.6 libxkbcommon.so.0" -- --cli-only --version 1.0.0 || { no "CLI install without GUI libraries"; show_out; }
expect "--cli-only needs none of the GUI libraries" runs "$h/.local/bin/jsonfmt" "jsonfmt 1.0.0"

# Hostile archives (re-signed, so only the layout check can stop them).
resign() { (cd "$1" && rm -f SHA256SUMS SHA256SUMS.sig && sha256 -- * >SHA256SUMS) && openssl dgst -sha256 -sign "$tmp/test.key" -out "$1/SHA256SUMS.sig" "$1/SHA256SUMS"; }
make_release 1.0.7 only=linux-x64
b="$tmp/evil-1.0.7"; p="jsonfmt-1.0.7-linux-x64-portable"; mkdir -p "$b/$p"; echo x >"$b/escape"
stub "$b/$p/jsonfmt" "jsonfmt 1.0.7"; stub "$b/$p/jsonfmt-gui" "jsonfmt-gui 1.0.7"
(cd "$b" && tar -czf "$src/v1.0.7/$p.tar.gz" "$p/../escape" "$p") && resign "$src/v1.0.7"
refused "an archive entry with .. is refused before extraction" "contains paths outside" -- --version 1.0.7
expect "nothing was written outside the staging folder" test ! -e "$tmp/escape"
make_release 1.0.8 only=linux-x64
b="$tmp/evil-1.0.8"; p="jsonfmt-1.0.8-linux-x64-portable"; mkdir -p "$b/$p"
stub "$b/$p/jsonfmt" "jsonfmt 1.0.8"; stub "$b/$p/jsonfmt-gui" "jsonfmt-gui 1.0.8"; ln -s /etc "$b/$p/etc"
(cd "$b" && tar -czf "$src/v1.0.8/$p.tar.gz" "$p") && resign "$src/v1.0.8"
refused "an archive with a symbolic link is refused" "contains links or special files" -- --version 1.0.8
make_release 2.0.2 only=linux-x64
b="$tmp/evil-2.0.2"; p="jsonfmt-2.0.2-linux-x64-portable"; mkdir -p "$b/$p"; echo x >"$b/abs-escape"
stub "$b/$p/jsonfmt" "jsonfmt 2.0.2"; stub "$b/$p/jsonfmt-gui" "jsonfmt-gui 2.0.2"
(cd "$b" && tar -czPf "$src/v2.0.2/$p.tar.gz" "$p" "$b/abs-escape") && resign "$src/v2.0.2"
if tar -tzPf "$src/v2.0.2/$p.tar.gz" | grep -q '^/'; then
  refused "an archive entry with an absolute path is refused before extraction" "contains paths outside" -- --version 2.0.2
else ok "absolute-path entry: this tar cannot create one (not applicable)"; fi
make_release 1.0.9 only=linux-x64
b="$tmp/evil-1.0.9"; p="jsonfmt-1.0.9-linux-x64-portable"; mkdir -p "$b/$p" "$b/other"
stub "$b/$p/jsonfmt" "jsonfmt 1.0.9"; stub "$b/$p/jsonfmt-gui" "jsonfmt-gui 1.0.9"; echo x >"$b/other/f"
(cd "$b" && tar -czf "$src/v1.0.9/$p.tar.gz" "$p" other) && resign "$src/v1.0.9"
refused "an archive with a second top-level folder is refused" "contains paths outside" -- --version 1.0.9

h="$tmp/home-help"
if run_install "$h" -- --help && says "Usage: sh install.sh"; then ok "--help prints the usage"; else no "--help"; fi

echo "== macOS: desktop app + CLI, quarantine"
make_release 2.0.0 quarantine
mac() { run_install "$1" FAKE_OS=Darwin FAKE_ARCH="${ARCH:-arm64}" FAKE_GLIBC= "${@:2}"; }
h="$tmp/home-mac"; mkdir -p "$h/Applications/Other.app"; touch "$h/Applications/Other.app/.fake-quarantine"
ARCH=arm64 mac "$h" -- --version 2.0.0 || { no "mac install"; show_out; }
app="$h/Applications/SyntaxDesk.app"
expect "installs the app in ~/Applications" runs "$app/Contents/MacOS/jsonfmt-gui" "jsonfmt-gui 2.0.0"
expect "links jsonfmt from the app" runs "$h/.local/bin/jsonfmt" "jsonfmt 2.0.0"
expect "unattended without a flag: quarantine is kept" test -f "$app/.fake-quarantine"
expect "and the user is told how to open the app" says "Kept the quarantine attribute"
mac "$h" -- --version 2.0.0 --keep-quarantine || no "mac reinstall keep"
expect "--keep-quarantine keeps it" test -f "$app/.fake-quarantine"
mac "$h" -- --version 2.0.0 --remove-quarantine || { no "mac remove quarantine"; show_out; }
expect "--remove-quarantine removes it from the installed app" test ! -f "$app/.fake-quarantine"
expect "only from JSON Formatter: another app keeps its quarantine" test -f "$h/Applications/Other.app/.fake-quarantine"
expect "the removal is reported" says "Removed the quarantine attribute from $app"
expect "the macOS upgrade leaves no staging copies" no_leftovers "$h/Applications"
mac "$h" -- --uninstall || no "mac uninstall"
expect "uninstall removes the app" test ! -e "$app"
expect "uninstall leaves other apps alone" test -d "$h/Applications/Other.app"

echo "== macOS: upgrade from a JSON Formatter.app release (v0.2.x) to SyntaxDesk.app"
make_release 2.0.3 only=osx-arm64 "bundle=JSON Formatter.app"
make_release 2.0.4 only=osx-arm64
h="$tmp/home-mac-rename"; mkdir -p "$h/Applications/Other.app"
ARCH=arm64 mac "$h" -- --version 2.0.3 || { no "mac install of the old bundle"; show_out; }
expect "an older release still installs as JSON Formatter.app" runs "$h/Applications/JSON Formatter.app/Contents/MacOS/jsonfmt-gui" "jsonfmt-gui 2.0.3"
ARCH=arm64 mac "$h" -- --version 2.0.4 || { no "mac upgrade to SyntaxDesk.app"; show_out; }
expect "the upgrade installs SyntaxDesk.app" runs "$h/Applications/SyntaxDesk.app/Contents/MacOS/jsonfmt-gui" "jsonfmt-gui 2.0.4"
expect "and removes the JSON Formatter.app this script installed" test ! -e "$h/Applications/JSON Formatter.app"
expect "the commands point to the new app" runs "$h/.local/bin/jsonfmt" "jsonfmt 2.0.4"
expect "other apps are left alone" test -d "$h/Applications/Other.app"
mkdir -p "$h/Applications/JSON Formatter.app/Contents/MacOS"; echo mine >"$h/Applications/JSON Formatter.app/notes"
ARCH=arm64 mac "$h" -- --version 2.0.4 || { no "mac reinstall"; show_out; }
expect "a JSON Formatter.app this script did not install is kept" grep -qx mine "$h/Applications/JSON Formatter.app/notes"
mac "$h" -- --uninstall || no "mac uninstall after the rename"
expect "uninstall removes SyntaxDesk.app" test ! -e "$h/Applications/SyntaxDesk.app"

make_release 2.0.1 only=osx-arm64
h="$tmp/home-rosetta"
if ARCH=x86_64 mac "$h" FAKE_TRANSLATED=1 -- --version 2.0.1; then ok "a Rosetta shell on Apple silicon gets the arm64 build"; else no "Rosetta detection"; show_out; fi
h="$tmp/home-intel"
if ARCH=x86_64 mac "$h" -- --version 2.0.0 --cli-only; then ok "Intel Mac, CLI only"; else no "Intel CLI only"; show_out; fi
expect "Intel CLI only: jsonfmt runs" runs "$h/.local/bin/jsonfmt" "jsonfmt 2.0.0"

echo "== script checks"
expect "install.sh is valid POSIX sh syntax" sh -n "$repo/install.sh"
pub="$repo/packaging/release-signing/jsonfmt-release-signing.pub.pem"
embedded="$(awk '/^# BEGIN JSONFMT RELEASE KEY$/{f=1;next} /^# END JSONFMT RELEASE KEY$/{f=0} f' "$repo/install.sh" | sed "s/^release_key='//; s/'\$//")"
if [[ -f "$pub" ]]; then
  expect "install.sh embeds the committed public key" test "$embedded" = "$(cat "$pub")"
else
  expect "no committed key yet: install.sh holds the placeholder" test "$embedded" = "NOT CONFIGURED"
fi

deb_list="$(sed -n '/^depends = \[/,/^\]/p' "$repo/crates/jsonfmt-gui/Cargo.toml" | grep -o '"[^"]*"' | tr -d '"' | grep -v '^libc6\|^libgcc-s1$' | sort | tr '\n' ' ')"
script_list="$(sed -n 's/^linux_gui_libs="\(.*\)"$/\1/p' "$repo/install.sh" | tr ' ' '\n' | cut -d: -f2 | sort | tr '\n' ' ')"
expect "install.sh checks exactly the libraries the .deb declares ($deb_list)" test -n "$deb_list" -a "$deb_list" = "$script_list"

echo "install.sh tests: $passed passed, $failed failed"
[[ $failed -eq 0 ]]
