#!/bin/sh
# Installs JSON Formatter for the current user on macOS or Linux: the desktop app plus the
# `jsonfmt` command line tool, or only the command line tool (--cli-only).
#
# Recommended: download the script, read it, then run it:
#   curl -fsSLO https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.sh
#   less install.sh
#   sh install.sh                 # add --help for the options
#
# One step (same checks, but you run the script without reading it first):
#   curl -fsSL https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.sh | sh
#   curl -fsSL https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.sh | sh -s -- --cli-only --yes
#
# Before anything is installed it checks that SHA256SUMS is signed with the JSON Formatter
# release key (the public key is in this script) and that the downloaded package matches
# SHA256SUMS. If any check fails, nothing is installed or changed.
#
# What it changes (no sudo, nothing outside these paths):
#   macOS app:  ~/Applications/JSON Formatter.app
#   Linux app:  ~/.local/share/jsonfmt/ and ~/.local/share/applications/io.github.zuhaibsohail163.jsonfmt.desktop
#   commands:   ~/.local/bin/jsonfmt (and jsonfmt-gui with the app)
#   record:     ~/.local/state/jsonfmt-install/receipt (what was installed, for upgrades and --uninstall)
# It never edits shell profiles, PATH, documents or other programs' files, and never changes
# Gatekeeper or any other security setting. JSON Formatter keeps no settings files.
#
# Full documentation: docs/INSTALL.md in the repository.

set -eu

repository="ZuhaibSohail163/jsonfmt"

# The public half of the release signing key (ADR 0013). Written by
# scripts/release-signing-key.sh; scripts/test-install.sh checks it equals
# packaging/release-signing/jsonfmt-release-signing.pub.pem.
# BEGIN JSONFMT RELEASE KEY
release_key='-----BEGIN PUBLIC KEY-----
MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAExqWooyYgfEuYhexdQiYj6kJMpa6D
8te4SHxNz0ONIlx6dUdrP4M4gQVDcnljNYURrZjaAXS50EkMcMRK1//VBA==
-----END PUBLIC KEY-----'
# END JSONFMT RELEASE KEY

usage() {
  cat <<'EOF'
Usage: sh install.sh [options]

Installs JSON Formatter for the current user (no sudo). Default: the desktop app and the
jsonfmt command. Every download is checked against the signed SHA256SUMS first.

Options:
  --cli-only            install only the jsonfmt command line tool
  --version X.Y.Z       install this release instead of the latest
  --bin-dir DIR         where the commands go (default: ~/.local/bin)
  --app-dir DIR         macOS: folder for the app (default: ~/Applications)
                        Linux: folder for the program files (default: ~/.local/share/jsonfmt)
  -y, --yes             unattended: no questions (also when no terminal is available)
  --remove-quarantine   macOS: remove the quarantine attribute from the installed, verified
                        JSON Formatter files without asking
  --keep-quarantine     macOS: never remove it and do not ask
  --uninstall           remove what this script installed (uses the same --bin-dir/--app-dir)
  -h, --help            show this help

Environment (same as the options): JSONFMT_VERSION, JSONFMT_BIN_DIR, JSONFMT_APP_DIR,
JSONFMT_INSTALL_YES=1, JSONFMT_CLI_ONLY=1, GITHUB_TOKEN (only for GitHub's rate limit).
EOF
}

fail() { echo "jsonfmt install: $*" >&2; exit 1; }
say() { echo "$*" >&2; }

# ---- options -------------------------------------------------------------------------------
mode=app; [ "${JSONFMT_CLI_ONLY:-}" = 1 ] && mode=cli
action=install
assume_yes=0; [ "${JSONFMT_INSTALL_YES:-}" = 1 ] && assume_yes=1
quarantine=ask
version="${JSONFMT_VERSION:-}"
bin_dir="${JSONFMT_BIN_DIR:-}"
app_dir="${JSONFMT_APP_DIR:-}"
while [ $# -gt 0 ]; do
  case "$1" in
    --cli-only) mode=cli ;;
    --version) [ $# -ge 2 ] || fail "--version needs a value"; version="$2"; shift ;;
    --version=*) version="${1#*=}" ;;
    --bin-dir) [ $# -ge 2 ] || fail "--bin-dir needs a value"; bin_dir="$2"; shift ;;
    --bin-dir=*) bin_dir="${1#*=}" ;;
    --app-dir) [ $# -ge 2 ] || fail "--app-dir needs a value"; app_dir="$2"; shift ;;
    --app-dir=*) app_dir="${1#*=}" ;;
    -y | --yes) assume_yes=1 ;;
    --remove-quarantine) quarantine=remove ;;
    --keep-quarantine) quarantine=keep ;;
    --uninstall) action=uninstall ;;
    -h | --help) usage; exit 0 ;;
    *) usage >&2; fail "unknown option $1" ;;
  esac
  shift
done
version="${version#v}"
# Test hooks: a replacement trust anchor is accepted only together with a local release folder,
# never for downloads from GitHub.
if [ -n "${JSONFMT_INSTALL_PUBLIC_KEY_FILE:-}" ] && [ -z "${JSONFMT_INSTALL_SOURCE:-}" ]; then
  fail "JSONFMT_INSTALL_PUBLIC_KEY_FILE is only for tests with JSONFMT_INSTALL_SOURCE; unset it"
fi

[ -n "${HOME:-}" ] || fail "HOME is not set"
if [ "$(id -u)" = 0 ] && [ "${JSONFMT_ALLOW_ROOT:-}" != 1 ]; then
  fail "do not run this with sudo or as root: it installs for your own user account and needs no administrator rights (set JSONFMT_ALLOW_ROOT=1 to install for root)"
fi

case "$(uname -s)" in
  Darwin) os=macos ;;
  Linux) os=linux ;;
  *) fail "unsupported system $(uname -s); on Windows use install.ps1" ;;
esac

data_home="${XDG_DATA_HOME:-$HOME/.local/share}"
state_dir="${XDG_STATE_HOME:-$HOME/.local/state}/jsonfmt-install"
receipt="$state_dir/receipt"
[ -n "$bin_dir" ] || bin_dir="$HOME/.local/bin"
if [ -z "$app_dir" ]; then
  if [ "$os" = macos ]; then app_dir="$HOME/Applications"; else app_dir="$data_home/jsonfmt"; fi
fi
# The macOS bundle is SyntaxDesk.app from v0.3.0; releases up to v0.2.x shipped
# "JSON Formatter.app" (chosen from the disk image below).
app_name="SyntaxDesk.app"
desktop_file="$data_home/applications/io.github.zuhaibsohail163.jsonfmt.desktop"
# The installed program files: the .app bundle on macOS, the folder itself on Linux.
if [ "$os" = macos ]; then program="$app_dir/$app_name"; else program="$app_dir"; fi

# ---- interaction ---------------------------------------------------------------------------
# Questions go to the terminal (/dev/tty), so they also work in `curl … | sh`. Without a
# terminal, or with --yes, the script runs unattended and never waits for an answer.
interactive=0
if [ "$assume_yes" = 0 ] && (: </dev/tty) 2>/dev/null; then interactive=1; fi

ask() { # <question> <default y|n>  -> returns 0 for yes
  if [ "$interactive" = 0 ]; then [ "$2" = y ]; return; fi
  if [ "$2" = y ]; then hint="[Y/n]"; else hint="[y/N]"; fi
  printf '%s %s ' "$1" "$hint" >/dev/tty
  answer=""; read -r answer </dev/tty || answer=""
  case "$answer" in
    [Yy] | [Yy][Ee][Ss]) return 0 ;;
    [Nn] | [Nn][Oo]) return 1 ;;
    *) [ "$2" = y ] ;;
  esac
}

# ---- receipt: what this script installed ---------------------------------------------------
# Lines: "mode <app|cli>", "version <X.Y.Z>", then "file|link|dir|desktop <path>".
receipt_mode() { [ -f "$receipt" ] && sed -n 's/^mode //p' "$receipt" | head -n 1 || true; }
receipt_version() { [ -f "$receipt" ] && sed -n 's/^version //p' "$receipt" | head -n 1 || true; }
in_receipt() { [ -f "$receipt" ] && grep -Fqx "$1 $2" "$receipt"; }

# A command path may be replaced only if this script put it there (or it is absent).
claim_command() { # <path>
  if [ -L "$1" ] || [ -e "$1" ]; then
    in_receipt link "$1" || in_receipt file "$1" ||
      fail "$1 already exists and was not installed by this script; move it away or choose another --bin-dir"
  fi
}

# Guards for removal and replacement: only paths that look like this script's own files.
is_program_dir() { # <dir>: a SyntaxDesk or JSON Formatter app bundle (macOS) or a folder with our marker (Linux)
  case "$1" in
    */SyntaxDesk.app | */"JSON Formatter.app") [ -x "$1/Contents/MacOS/jsonfmt-gui" ] ;;
    *) [ -f "$1/.jsonfmt-install" ] ;;
  esac
}
is_our_link() { # <path>: a symbolic link to a jsonfmt or jsonfmt-gui program
  [ -L "$1" ] || return 1
  case "$(readlink "$1")" in */jsonfmt | */jsonfmt-gui) return 0 ;; *) return 1 ;; esac
}

# ---- uninstall -----------------------------------------------------------------------------
uninstall() {
  if [ ! -f "$receipt" ]; then
    say "Nothing to uninstall: $receipt does not exist (JSON Formatter was not installed by this script for this user)."
    say "Installed another way? See docs/INSTALL.md, \"Uninstall\"."
    return 0
  fi
  say "This removes JSON Formatter $(receipt_version) ($(receipt_mode)) installed by this script:"
  awk '{ k = $1; p = $0; sub(/^[^ ]+ /, "", p); if (k ~ /^(file|link|dir|desktop)$/) print "  " p }' "$receipt" >&2
  say "Your documents and other files are not touched."
  ask "Remove these files?" y || fail "cancelled; nothing was removed"
  while read -r kind path; do
    case "$kind" in
      link) if is_our_link "$path"; then rm -f "$path"; elif [ -e "$path" ] || [ -L "$path" ]; then say "Kept $path (no longer a link to jsonfmt)"; fi ;;
      file) case "$path" in */jsonfmt) if [ -f "$path" ] && [ ! -L "$path" ]; then rm -f "$path"; fi ;; *) say "Kept $path (unexpected receipt entry)" ;; esac ;;
      desktop) case "$path" in */io.github.zuhaibsohail163.jsonfmt.desktop) if [ -f "$path" ] && [ ! -L "$path" ]; then rm -f "$path"; fi ;; *) say "Kept $path (unexpected receipt entry)" ;; esac ;;
      dir) if [ -d "$path" ] && [ ! -L "$path" ] && is_program_dir "$path"; then rm -rf "$path"; elif [ -e "$path" ]; then say "Kept $path (not a JSON Formatter installation)"; fi ;;
    esac
  done <"$receipt"
  rm -f "$receipt"
  rmdir "$state_dir" 2>/dev/null || true
  say "JSON Formatter was removed."
}

if [ "$action" = uninstall ]; then uninstall; exit 0; fi

# ---- platform ------------------------------------------------------------------------------
machine="$(uname -m)"
if [ "$os" = macos ]; then
  # A shell running under Rosetta reports x86_64 on Apple silicon; install the native build.
  if [ "$machine" = x86_64 ] && [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || echo 0)" = 1 ]; then machine=arm64; fi
  case "$machine" in
    arm64) target=aarch64-apple-darwin; platform=osx-arm64 ;;
    x86_64) target=x86_64-apple-darwin; platform=osx-x64 ;;
    *) fail "unsupported processor $machine" ;;
  esac
else
  case "$machine" in
    x86_64 | amd64) target=x86_64-unknown-linux-gnu; platform=linux-x64 ;;
    *) fail "there is no Linux build for $machine yet; build from source (README.md, \"Build from source\")" ;;
  esac
  glibc="$(getconf GNU_LIBC_VERSION 2>/dev/null | sed -n 's/^glibc //p')"
  [ -n "$glibc" ] || fail "this Linux system does not use glibc (e.g. Alpine/musl); the release builds need glibc 2.35 or newer; build from source instead"
  gmajor="${glibc%%.*}"; gminor="${glibc#*.}"; gminor="${gminor%%.*}"
  if [ "$gmajor" -lt 2 ] || { [ "$gmajor" -eq 2 ] && [ "$gminor" -lt 35 ]; }; then
    fail "glibc $glibc is older than 2.35, which the release builds need (e.g. Ubuntu 22.04 or Debian 12); build from source instead"
  fi
fi

# ---- Linux: libraries the desktop app loads at run time ------------------------------------
# The GUI opens these with dlopen (so ldd does not list them): winit's X11 backend and, in a
# Wayland session, libwayland-client. The .deb declares the same packages as Depends
# (crates/jsonfmt-gui/Cargo.toml; scripts/test-install.sh keeps the two lists equal).
# Format: soname:Debian/Ubuntu package:Fedora package.
linux_gui_libs="libX11.so.6:libx11-6:libX11 libX11-xcb.so.1:libx11-xcb1:libX11-xcb libXcursor.so.1:libxcursor1:libXcursor libXi.so.6:libxi6:libXi libxcb.so.1:libxcb1:libxcb libxkbcommon.so.0:libxkbcommon0:libxkbcommon libxkbcommon-x11.so.0:libxkbcommon-x11-0:libxkbcommon-x11 libwayland-client.so.0:libwayland-client0:libwayland-client"
check_linux_gui_libs() {
  cache=""
  for lc in ldconfig /sbin/ldconfig /usr/sbin/ldconfig; do
    if command -v "$lc" >/dev/null 2>&1; then cache="$("$lc" -p 2>/dev/null || true)"; [ -n "$cache" ] && break; fi
  done
  missing=""; apt_pkgs=""; dnf_pkgs=""
  for entry in $linux_gui_libs; do
    so="${entry%%:*}"; rest="${entry#*:}"; deb_pkg="${rest%%:*}"; rpm_pkg="${rest#*:}"
    found=0
    if [ -n "$cache" ]; then
      case "$cache" in *"$so "*) found=1 ;; esac
    else
      for d in /usr/lib/x86_64-linux-gnu /lib/x86_64-linux-gnu /usr/lib64 /lib64 /usr/lib /lib; do
        if [ -e "$d/$so" ]; then found=1; break; fi
      done
    fi
    if [ "$found" = 0 ]; then missing="$missing $so"; apt_pkgs="$apt_pkgs $deb_pkg"; dnf_pkgs="$dnf_pkgs $rpm_pkg"; fi
  done
  [ -z "$missing" ] && return 0
  say "The desktop app needs libraries that are not installed:$missing"
  say "Install them (this script never uses sudo itself), then run it again:"
  say "  Debian/Ubuntu: sudo apt install$apt_pkgs"
  say "  Fedora:        sudo dnf install$dnf_pkgs"
  say "Or install only the command line tool, which needs none of them: --cli-only"
  return 1
}
if [ "$os" = linux ] && [ "$mode" = app ] && [ "$action" = install ]; then
  check_linux_gui_libs || fail "missing libraries for the desktop app; nothing was installed"
fi

# ---- tools ---------------------------------------------------------------------------------
for tool in tar mktemp; do command -v "$tool" >/dev/null 2>&1 || fail "$tool is required"; done
command -v openssl >/dev/null 2>&1 || fail "openssl is required to check the release signature (nothing was installed)"
if command -v sha256sum >/dev/null 2>&1; then sha256() { sha256sum "$1" | cut -d' ' -f1; }
elif command -v shasum >/dev/null 2>&1; then sha256() { shasum -a 256 "$1" | cut -d' ' -f1; }
else fail "sha256sum or shasum is required"; fi
if [ "$os" = macos ] && [ "$mode" = app ]; then
  for tool in hdiutil ditto; do command -v "$tool" >/dev/null 2>&1 || fail "$tool is required"; done
fi

work="$(mktemp -d "${TMPDIR:-/tmp}/jsonfmt-install.XXXXXX")"
mounted=""
cleanup() {
  if [ -n "$mounted" ]; then hdiutil detach "$mounted" -quiet 2>/dev/null || hdiutil detach "$mounted" -force -quiet 2>/dev/null || true; fi
  rm -rf "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

fetch() { # <url> <file>; GITHUB_TOKEN goes only to the GitHub API (its rate limit), never to downloads
  if [ -n "${GITHUB_TOKEN:-}" ] && [ "${1#https://api.github.com/}" != "$1" ]; then
    curl -fsSL --proto '=https' --tlsv1.2 -H "Authorization: Bearer $GITHUB_TOKEN" -o "$2" "$1"
  else
    curl -fsSL --proto '=https' --tlsv1.2 -o "$2" "$1"
  fi
}

# ---- release -------------------------------------------------------------------------------
# JSONFMT_INSTALL_SOURCE (tests only): a local folder with one subfolder per release, named
# v<version>, laid out like the release's downloads. The signature is still required.
if [ -n "${JSONFMT_INSTALL_SOURCE:-}" ]; then
  [ -n "$version" ] || fail "JSONFMT_INSTALL_SOURCE needs --version"
  get() { cp "$JSONFMT_INSTALL_SOURCE/v$version/$1" "$work/$1" 2>/dev/null || fail "$1 is missing from release $version"; }
else
  command -v curl >/dev/null 2>&1 || fail "curl is required"
  if [ -z "$version" ]; then
    fetch "https://api.github.com/repos/$repository/releases/latest" "$work/latest.json" || fail "could not reach GitHub to find the latest release"
    version="$(sed -n 's/.*"tag_name": *"v\([^"]*\)".*/\1/p' "$work/latest.json" | head -n 1)"
    [ -n "$version" ] || fail "could not find the latest release"
  fi
  get() { fetch "https://github.com/$repository/releases/download/v$version/$1" "$work/$1" || fail "could not download $1 of release $version"; }
fi
printf '%s\n' "$version" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-rc\.[0-9]+)?$' || fail "'$version' is not a version like 0.2.1"
base="${version%%-*}" # file names carry X.Y.Z, also for release candidates

# Asset names: BUILD.md "Release assets" (platform: osx-arm64, osx-x64, linux-x64).
if [ "$mode" = cli ]; then package="jsonfmt-cli-$base-$platform.tar.gz"
elif [ "$os" = macos ]; then package="jsonfmt-$base-$platform.dmg"
else package="jsonfmt-$base-$platform-portable.tar.gz"; fi

installed_mode="$(receipt_mode)"
if [ -n "$installed_mode" ] && [ "$installed_mode" != "$mode" ]; then
  fail "JSON Formatter $(receipt_version) is installed as '$installed_mode'; run with --uninstall first to switch to '$mode'"
fi

say "JSON Formatter $version for $target"
if [ "$mode" = app ]; then say "  program:  $program"; fi
say "  commands: $bin_dir/jsonfmt$([ "$mode" = app ] && printf ' and jsonfmt-gui')"
if [ -n "$(receipt_version)" ]; then say "  replaces: version $(receipt_version) installed by this script"; fi
ask "Install?" y || fail "cancelled; nothing was installed"

# ---- download and verify (nothing is changed before this succeeds) -------------------------
get SHA256SUMS
get SHA256SUMS.sig
get "$package"

key="$work/release-key.pem"
if [ -n "${JSONFMT_INSTALL_PUBLIC_KEY_FILE:-}" ]; then
  say "WARNING: trusting the key in $JSONFMT_INSTALL_PUBLIC_KEY_FILE instead of the release key (testing only)"
  cp "$JSONFMT_INSTALL_PUBLIC_KEY_FILE" "$key"
else
  [ "$release_key" != "NOT CONFIGURED" ] || fail "this copy of install.sh has no release key; download it again from the repository"
  printf '%s\n' "$release_key" >"$key"
fi
openssl dgst -sha256 -verify "$key" -signature "$work/SHA256SUMS.sig" "$work/SHA256SUMS" >/dev/null 2>&1 ||
  fail "SHA256SUMS of release $version is not signed with the JSON Formatter release key; nothing was installed"
expected="$(awk -v name="$package" '{ f = $2; sub(/^\*/, "", f); if (f == name) print $1 }' "$work/SHA256SUMS")"
[ -n "$expected" ] || fail "$package is not listed in the signed SHA256SUMS"
[ "$(sha256 "$work/$package")" = "$expected" ] || fail "$package does not match the signed SHA256SUMS; nothing was installed"
say "Verified: release signature and SHA-256 of $package"

check_version() { # <binary> <name>
  out="$("$1" --version 2>/dev/null)" || fail "the downloaded $2 does not run on this system; nothing was installed"
  [ "$out" = "$2 $base" ] || fail "the downloaded $2 reports '$out', expected '$2 $base'; nothing was installed"
}

# ---- unpack and check into a staging folder ------------------------------------------------
stage="$work/stage"; mkdir -p "$stage"
case "$package" in
  *.dmg)
    mounted="$work/mnt"; mkdir -p "$mounted"
    hdiutil attach -nobrowse -readonly -noautoopen -mountpoint "$mounted" "$work/$package" >"$work/attach.log" 2>&1 </dev/null ||
      { mounted=""; cat "$work/attach.log" >&2; fail "could not open $package"; }
    if [ ! -d "$mounted/$app_name" ] && [ -d "$mounted/JSON Formatter.app" ]; then # a v0.2.x release
      app_name="JSON Formatter.app"; program="$app_dir/$app_name"
    fi
    [ -d "$mounted/$app_name" ] || fail "$package does not contain $app_name"
    ditto "$mounted/$app_name" "$stage/$app_name"
    hdiutil detach "$mounted" -quiet 2>/dev/null || hdiutil detach "$mounted" -force -quiet || true
    mounted=""
    new_bin="$stage/$app_name/Contents/MacOS"
    ;;
  *.tar.gz)
    # Only plain files and folders under one top-level folder: no absolute paths, no "..", no
    # links or special files, so extraction cannot write outside the staging folder.
    top_name="${package%.tar.gz}"
    tar -tzf "$work/$package" >"$work/entries" 2>/dev/null || fail "cannot read $package"
    awk -v top="$top_name" '{ if ($0 != top && $0 != top "/" && index($0, top "/") != 1) bad = 1
      n = split($0, part, "/"); for (i = 1; i <= n; i++) if (part[i] == "..") bad = 1 } END { exit bad }' "$work/entries" ||
      fail "$package contains paths outside $top_name/; nothing was installed"
    if tar -tvzf "$work/$package" 2>/dev/null | grep -Eq '^[^-d]| link to | -> '; then
      fail "$package contains links or special files; nothing was installed"
    fi
    tar -xzf "$work/$package" -C "$stage"
    top="$stage/$top_name"
    [ -d "$top" ] || fail "$package has an unexpected layout"
    new_bin="$top"
    ;;
esac
check_version "$new_bin/jsonfmt" jsonfmt
if [ "$mode" = app ]; then check_version "$new_bin/jsonfmt-gui" jsonfmt-gui; fi

# ---- install (replace the previous copy only after everything above passed) ----------------
claim_command "$bin_dir/jsonfmt"
if [ "$mode" = app ]; then
  claim_command "$bin_dir/jsonfmt-gui"
  if [ -e "$program" ] && { ! in_receipt dir "$program" || ! is_program_dir "$program"; }; then
    fail "$program already exists and was not installed by this script (installed by hand or from the .deb?); remove it or choose another --app-dir"
  fi
fi
mkdir -p "$bin_dir" "$state_dir"
new_receipt="$work/receipt"
{ echo "mode $mode"; echo "version $base"; } >"$new_receipt"

replace_dir() { # <staged dir> <destination>
  mkdir -p "$(dirname "$2")"
  rm -rf "$2.jsonfmt-new" "$2.jsonfmt-old"
  cp -R "$1" "$2.jsonfmt-new" 2>/dev/null || ditto "$1" "$2.jsonfmt-new"
  if [ -e "$2" ]; then mv "$2" "$2.jsonfmt-old"; fi
  mv "$2.jsonfmt-new" "$2" || { [ -e "$2.jsonfmt-old" ] && mv "$2.jsonfmt-old" "$2"; fail "could not write $2"; }
  rm -rf "$2.jsonfmt-old"
}

if [ "$mode" = cli ]; then
  # Copy next to the destination, then rename over it: the old copy stays until the new one is
  # complete, and a failure leaves it working.
  next="$bin_dir/.jsonfmt.new.$$"
  { cp "$new_bin/jsonfmt" "$next" && chmod 755 "$next" && mv -f "$next" "$bin_dir/jsonfmt"; } ||
    { rm -f "$next"; fail "could not write $bin_dir (choose a folder you own with --bin-dir); the previous jsonfmt, if any, is unchanged"; }
  echo "file $bin_dir/jsonfmt" >>"$new_receipt"
  installed_files="$bin_dir/jsonfmt"
else
  if [ "$os" = macos ]; then
    # ditto keeps the bundle's code signature intact.
    mkdir -p "$app_dir"
    rm -rf "$program.jsonfmt-new" "$program.jsonfmt-old"
    ditto "$stage/$app_name" "$program.jsonfmt-new"
    if [ -e "$program" ]; then mv "$program" "$program.jsonfmt-old"; fi
    mv "$program.jsonfmt-new" "$program" || { [ -e "$program.jsonfmt-old" ] && mv "$program.jsonfmt-old" "$program"; fail "could not write $program"; }
    rm -rf "$program.jsonfmt-old"
    target_bin="$program/Contents/MacOS"
  else
    echo "SyntaxDesk $base installed by install.sh; removed by install.sh --uninstall" >"$new_bin/.jsonfmt-install"
    replace_dir "$new_bin" "$program"
    target_bin="$program"
  fi
  echo "dir $program" >>"$new_receipt"
  for b in jsonfmt jsonfmt-gui; do
    ln -sf "$target_bin/$b" "$bin_dir/$b" || fail "could not write $bin_dir/$b"
    echo "link $bin_dir/$b" >>"$new_receipt"
  done
  if [ "$os" = linux ]; then
    mkdir -p "$(dirname "$desktop_file")"
    # Archives from v0.3.0 on carry the SyntaxDesk icon; older ones fall back to a theme icon.
    # An absolute path is a valid Icon value (freedesktop Desktop Entry spec) and keeps the
    # icon inside the program folder, so uninstalling removes it with the program.
    icon=accessories-text-editor
    [ -f "$program/jsonfmt-gui.png" ] && icon="$program/jsonfmt-gui.png"
    cat >"$desktop_file" <<EOF
[Desktop Entry]
Type=Application
Name=SyntaxDesk
Comment=Format, minify, validate and convert JSON
Exec="$program/jsonfmt-gui" %f
Icon=$icon
Terminal=false
Categories=Development;Utility;
MimeType=application/json;
EOF
    echo "desktop $desktop_file" >>"$new_receipt"
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$(dirname "$desktop_file")" >/dev/null 2>&1 || true
  fi
  installed_files="$program"
fi
# Program folders the previous receipt lists (an upgrade from v0.2.x on macOS moves the app
# from "JSON Formatter.app" to SyntaxDesk.app); the old one is removed once the new one is in.
previous_dirs="$( [ -f "$receipt" ] && sed -n 's/^dir //p' "$receipt" || true)"
mv "$new_receipt" "$receipt"
if [ -n "$previous_dirs" ]; then
  printf '%s\n' "$previous_dirs" | while IFS= read -r old; do
    if [ -n "$old" ] && [ "$old" != "$program" ] && [ -d "$old" ] && [ ! -L "$old" ] && is_program_dir "$old"; then
      rm -rf "$old" && say "Removed the previous copy $old"
    fi
  done
fi

# ---- macOS quarantine: only on the files just installed and verified, only with consent -----
if [ "$os" = macos ]; then
  if xattr -r "$installed_files" 2>/dev/null | grep -q 'com.apple.quarantine'; then
    remove=0
    case "$quarantine" in
      remove) remove=1 ;;
      keep) remove=0 ;;
      ask)
        say "macOS marked $installed_files as downloaded from the internet (quarantine)."
        say "Removing the mark from these verified files lets them open without the Gatekeeper prompt."
        say "Gatekeeper itself stays on for everything else."
        if [ "$interactive" = 1 ] && ask "Remove the quarantine attribute from $installed_files?" n; then remove=1; fi
        ;;
    esac
    if [ "$remove" = 1 ]; then
      xattr -dr com.apple.quarantine "$installed_files"
      say "Removed the quarantine attribute from $installed_files."
    else
      say "Kept the quarantine attribute. On first launch use System Settings → Privacy & Security → Open Anyway (docs/INSTALL.md), or rerun with --remove-quarantine."
    fi
  fi
fi

# ---- done ----------------------------------------------------------------------------------
say "Installed JSON Formatter $base:"
say "  $("$bin_dir/jsonfmt" --version) at $bin_dir/jsonfmt"
if [ "$mode" = app ]; then say "  desktop app: $program"; fi
case ":$PATH:" in
  *":$bin_dir:"*) ;;
  *) say "$bin_dir is not on your PATH. Add this line to ~/.zshrc or ~/.bashrc (once), then open a new terminal:"
     say "  export PATH=\"$bin_dir:\$PATH\"" ;;
esac
found="$(command -v jsonfmt 2>/dev/null || true)"
if [ -n "$found" ] && [ "$found" != "$bin_dir/jsonfmt" ]; then
  say "Note: 'jsonfmt' currently resolves to $found, which comes first on your PATH."
fi
say "Upgrade: run this script again. Remove: sh install.sh --uninstall"
