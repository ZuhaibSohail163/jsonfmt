#!/usr/bin/env bash
# Verifies release assets before they are attached to a draft GitHub release.
#
# Usage: bash scripts/verify-release-assets.sh <dist-dir> <version> [options]
#   --target <triple>  check only this target's assets (repeatable); all of them must exist
#   --complete         require exactly the full asset set of every supported target,
#                      plus SHA256SUMS, manifest.json, SHA256SUMS.sig and
#                      jsonfmt-release-signing.pub.pem, and nothing else
#   --unsigned         with --complete: the set before signing (release.yml `assemble`), without
#                      SHA256SUMS.sig and the public key, which must not be present yet
#   --run              also run the binaries of assets built for this host:
#                      `--version` (both binaries) and the CLI smoke test
#   --cli-only         expect only the CLI archives (used by CI, which builds no packages)
#   --gui              with --run, also start the GUI for 8 s and require it to keep
#                      running (Linux: set GUI_LAUNCH_WRAPPER="xvfb-run -a" without a display)
#
# Per asset it checks: the name carries the version and a supported target;
# archives have exactly the expected files under one top-level directory, safe
# entry names and (tar) executable bits; archives extract; binaries have the
# expected architecture (`file`, if installed); Windows executables have the
# expected PE subsystem (jsonfmt-gui: GUI, no console window; jsonfmt: console);
# .deb metadata, contents and modes (needs dpkg-deb); .dmg app bundle, Info.plist
# version and binary architectures (needs hdiutil, i.e. macOS); NSIS installer
# contents (needs 7z). SHA256SUMS is verified strictly if present, and its
# signature (SHA256SUMS.sig) against the committed release public key (ADR 0013). Checks whose
# tool is missing are reported as SKIP, never as passed. Exits 1 if any check failed.
set -uo pipefail

dist="${1:?usage: verify-release-assets.sh <dist-dir> <version> [options]}"
version="${2:?version required}"; shift 2
dist="$(cd "$dist" && pwd)" || exit 1
targets=(); complete=0; run=0; gui=0; cli_only=0; unsigned=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --target) targets+=("$2"); shift 2 ;;
    --complete) complete=1; shift ;;
    --run) run=1; shift ;;
    --gui) gui=1; shift ;;
    --cli-only) cli_only=1; shift ;;
    --unsigned) unsigned=1; shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
repo="$(cd "$(dirname "$0")/.." && pwd)"

# ---- supported targets (decision D3) and their assets ----------------------
# Every supported target ships the desktop app. CLI_ONLY_TARGETS is empty in
# v0.2.0; a target listed there would ship only the CLI archive.
GUI_TARGETS=(x86_64-pc-windows-msvc x86_64-unknown-linux-gnu aarch64-apple-darwin x86_64-apple-darwin)
CLI_ONLY_TARGETS=()
ALL_TARGETS=("${GUI_TARGETS[@]}" "${CLI_ONLY_TARGETS[@]+"${CLI_ONLY_TARGETS[@]}"}")

is_gui_target() { local t; for t in "${GUI_TARGETS[@]}"; do [[ "$t" == "$1" ]] && return 0; done; return 1; }
archive_ext() { [[ "$1" == *windows* ]] && echo zip || echo tar.gz; }
exe() { [[ "$1" == *windows* ]] && echo "$2.exe" || echo "$2"; }
assets_for() { # target -> expected asset file names (BUILD.md "Release assets")
  local t="$1" v="$version" p; p="$(platform_id "$t")"
  echo "jsonfmt-cli-$v-$p.$(archive_ext "$t")"
  [[ $cli_only -eq 0 ]] && is_gui_target "$t" || return 0
  case "$t" in
    *windows*) echo "jsonfmt-$v-$p-portable.zip"; echo "jsonfmt-$v-$p-setup.exe" ;;
    *linux*)   echo "jsonfmt-$v-$p-portable.tar.gz"; echo "jsonfmt-$v-$p.deb" ;;
    *darwin*)  echo "jsonfmt-$v-$p.dmg" ;;
  esac
}
file_pattern() { # target -> regex for `file` output of its executables
  case "$1" in
    x86_64-pc-windows-msvc) echo 'PE32\+ executable.*x86-64' ;;
    aarch64-pc-windows-msvc) echo 'PE32\+ executable.*Aarch64' ;;
    x86_64-unknown-linux-gnu) echo 'ELF 64-bit.*x86-64' ;;
    aarch64-unknown-linux-gnu) echo 'ELF 64-bit.*(aarch64|ARM aarch64)' ;;
    x86_64-apple-darwin) echo 'Mach-O 64-bit.*x86_64' ;;
    aarch64-apple-darwin) echo 'Mach-O 64-bit.*arm64' ;;
  esac
}

# ---- reporting --------------------------------------------------------------
npass=0; nskip=0; nfail=0
pass() { npass=$((npass+1)); echo "  PASS  $*"; }
skip() { nskip=$((nskip+1)); echo "  SKIP  $*"; }
bad()  { nfail=$((nfail+1)); echo "  FAIL  $*"; }
# shellcheck source=scripts/release-verify-lib.sh
source "$repo/scripts/release-verify-lib.sh" # run_check, launch_gui, tar listings, disk images
# shellcheck source=scripts/archive-lib.sh
source "$repo/scripts/archive-lib.sh" # platform_id
# Git Bash on Windows cannot keep Unix permission bits on extracted files; there the stored
# modes in the archive listing are checked instead (the check on extracted files is skipped).
case "$(uname -s)" in MINGW* | MSYS* | CYGWIN*) unix_modes=0 ;; *) unix_modes=1 ;; esac
check() { run_check "$@"; } # shows the command's output when it fails

sha256() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }
host="${HOST_TARGET:-$(rustc -vV 2>/dev/null | sed -n 's/^host: //p')}"
tmp="$(mktemp -d)"; trap 'detach_all; rm -rf "$tmp"' EXIT

# ---- binary checks ----------------------------------------------------------
pe_subsystem() { # PE file -> subsystem number (2 = GUI, 3 = console)
  local off; off=$(od -An -t u4 -j 60 -N 4 "$1" | tr -d ' ')
  od -An -t u2 -j $((off + 92)) -N 2 "$1" | tr -d ' '
}
check_binary() { # path target label
  local f="$1" t="$2" label="$3" pat
  pat="$(file_pattern "$t")"
  if command -v file >/dev/null 2>&1; then
    if file -b "$f" | grep -Eq "$pat"; then pass "$label: architecture $t ($(file -b "$f" | cut -c1-60))"
    else bad "$label: architecture is '$(file -b "$f")', expected /$pat/"; fi
  else skip "$label: architecture (no 'file' command)"; fi
  if [[ "$t" == *windows* ]]; then
    local want=3 kind=console; [[ "$(basename "$f")" == jsonfmt-gui.exe ]] && { want=2; kind="GUI (no console window)"; }
    [[ "$(pe_subsystem "$f")" == "$want" ]] && pass "$label: PE subsystem $kind" || bad "$label: PE subsystem $(pe_subsystem "$f"), expected $want"
  fi
}
run_binaries() { # dir-with-binaries target label [gui]
  local d="$1" t="$2" label="$3" withgui="${4:-}"
  if [[ $run -eq 0 ]]; then return; fi
  if [[ "$t" != "$host" ]]; then skip "$label: run (built for $t, host is ${host:-unknown})"; return; fi
  local cli; cli="$d/$(exe "$t" jsonfmt)"
  local out; out="$("$cli" --version 2>&1 | tr -d '\r')"
  [[ "$out" == "jsonfmt $version" ]] && pass "$label: jsonfmt --version = $out" || bad "$label: jsonfmt --version = '$out'"
  if [[ "$t" == *windows* ]] && command -v pwsh >/dev/null 2>&1; then
    check "$label: CLI smoke test (scripts/smoke-cli.ps1)" pwsh -NoProfile -File "$repo/scripts/smoke-cli.ps1" -Bin "$cli"
  else
    check "$label: CLI smoke test (scripts/smoke-cli.sh)" env RUN_WITHOUT_DISPLAY=1 bash "$repo/scripts/smoke-cli.sh" "$cli"
  fi
  [[ -n "$withgui" ]] || return 0
  local g; g="$d/$(exe "$t" jsonfmt-gui)"
  out="$("$g" --version 2>&1 | tr -d '\r')"
  [[ "$out" == "jsonfmt-gui $version" ]] && pass "$label: jsonfmt-gui --version = $out" || bad "$label: jsonfmt-gui --version = '$out'"
  [[ $gui -eq 1 ]] || return 0
  launch_gui "$g" "$label"
}

# ---- archive checks ---------------------------------------------------------
# Zip archives are read with Info-ZIP unzip where it is installed, otherwise with bsdtar, which
# reads zip too: built into Windows 10+ (System32\tar.exe) and macOS. Git for Windows 2.56, on
# the GitHub Windows runners, no longer ships unzip. Without either tool the archive checks fail.
zip_bsdtar=""
if ! command -v unzip >/dev/null 2>&1; then
  if command -v bsdtar >/dev/null 2>&1; then zip_bsdtar=bsdtar
  elif [[ -n "${SYSTEMROOT:-}" ]] && command -v cygpath >/dev/null 2>&1 \
    && [[ -x "$(cygpath -u "$SYSTEMROOT")/System32/tar.exe" ]]; then
    zip_bsdtar="$(cygpath -u "$SYSTEMROOT")/System32/tar.exe"
  fi
fi
zip_list() { if [[ -n "$zip_bsdtar" ]]; then "$zip_bsdtar" -tf "$1"; else unzip -Z1 "$1"; fi; }
zip_members_long() { # one line per member, starting with its mode (ls style)
  if [[ -n "$zip_bsdtar" ]]; then "$zip_bsdtar" -tvf "$1"; else unzip -Z "$1" | tail -n +2; fi
}
zip_extract() { if [[ -n "$zip_bsdtar" ]]; then "$zip_bsdtar" -xf "$1" -C "$2"; else unzip -q "$1" -d "$2"; fi; }
list_archive() { # archive -> file entries (directories removed), sorted
  case "$1" in
    *.zip) zip_list "$1" ;;
    *.tar.gz) tar -tzf "$1" ;;
  esac | grep -v '/$' | sort
}
check_archive() { # asset target kind(cli|portable)
  local a="$1" t="$2" kind="$3" top="${1%.zip}"; top="${top%.tar.gz}"
  local label="$a"
  local expected=("$(exe "$t" jsonfmt)" LICENSE README.md CLI.md THIRD-PARTY-NOTICES.html)
  [[ "$kind" == portable ]] && expected+=("$(exe "$t" jsonfmt-gui)" GUI.md)
  # Linux portable archives also carry the desktop-entry icon (package-portable.sh).
  [[ "$kind" == portable && "$t" == *linux* ]] && expected+=(jsonfmt-gui.png)
  # The archive is extracted only if its listing passes every check below (listing_ok): an
  # unexpected entry, an unsafe name, a link or another non-regular member is never written.
  local want got listing_ok=1
  want="$(printf "$top/%s\n" "${expected[@]}" | sort)"
  got="$(list_archive "$dist/$a")" || { bad "$label: cannot list archive"; return; }
  if [[ "$got" == "$want" ]]; then pass "$label: contents = ${expected[*]}"
  else listing_ok=0; bad "$label: unexpected contents: $(diff <(echo "$want") <(echo "$got") | grep '^[<>]' | tr '\n' ' ')"; fi
  if grep -Eq '(^/|\\|(^|/)\.\.(/|$))' <<<"$got"; then listing_ok=0; bad "$label: unsafe entry names"; else pass "$label: entry names are relative, '/'-separated, no '..'"; fi
  if [[ "$a" == *.tar.gz ]]; then
    local modes; modes="$(tar -tvzf "$dist/$a" | awk '$1 !~ /^d/ {print $1, $NF}')"
    local ok=1 m n base
    while read -r m n; do
      base="$(basename "$n")"
      case "$base" in
        jsonfmt|jsonfmt-gui) [[ "$m" == -rwxr-xr-x ]] || { ok=0; bad "$label: $base mode $m, expected -rwxr-xr-x"; } ;;
        *) [[ "$m" == -rw-r--r-- ]] || { ok=0; bad "$label: $base mode $m, expected -rw-r--r--"; } ;;
      esac
    done <<<"$modes"
    if [[ $ok -eq 1 ]]; then pass "$label: permissions (binaries 755, documents 644)"; else listing_ok=0; fi
  else
    # Each member line starts with its mode; accept files and directories only.
    if zip_members_long "$dist/$a" | awk '/^[a-z?-][r-][w-][xsStT-]/ && !/^[-d]/ { found = 1 } END { exit !found }'; then
      listing_ok=0; bad "$label: contains links or other non-regular members"
    fi
  fi
  if [[ $listing_ok -eq 0 ]]; then bad "$label: not extracted (its listing failed the checks above)"; return; fi
  local x="$tmp/x-$a"; mkdir -p "$x"
  if case "$a" in *.zip) zip_extract "$dist/$a" "$x" ;; *) tar -xzf "$dist/$a" -C "$x" ;; esac; then
    pass "$label: extracts"
  else bad "$label: extraction failed"; return; fi
  local b
  for b in jsonfmt jsonfmt-gui; do
    [[ "$kind" == cli && "$b" == jsonfmt-gui ]] && continue
    local p; p="$x/$top/$(exe "$t" "$b")"
    if [[ "$t" == *windows* ]]; then :
    elif [[ $unix_modes -eq 0 ]]; then skip "$label: extracted $b executable bit (this filesystem keeps no Unix modes; the archive listing mode was checked)"
    elif [[ -x "$p" ]]; then pass "$label: extracted $b is executable"
    else bad "$label: extracted $b is not executable"; fi
    check_binary "$p" "$t" "$label: $b"
  done
  if [[ "$kind" == portable ]]; then run_binaries "$x/$top" "$t" "$label" gui; else run_binaries "$x/$top" "$t" "$label"; fi
}
check_deb() { # asset target
  local a="$1" t="$2"
  if ! command -v dpkg-deb >/dev/null 2>&1; then skip "$a: .deb metadata and contents (no dpkg-deb)"; return; fi
  local v arch; v="$(dpkg-deb -f "$dist/$a" Version)"; arch="$(dpkg-deb -f "$dist/$a" Architecture)"
  [[ "$v" == "$version" ]] && pass "$a: package version $v" || bad "$a: package version '$v'"
  [[ "$arch" == amd64 ]] && pass "$a: architecture $arch" || bad "$a: architecture '$arch', expected amd64"
  # Modes as stored in the package. cargo-packager writes member names without the
  # "./" prefix that dpkg-deb's own packages use, so names are compared normalized.
  local c; c="$(dpkg-deb -c "$dist/$a")" || { bad "$a: cannot list the package"; return; }
  local b
  for b in jsonfmt jsonfmt-gui; do check_listed_executable "$c" "usr/bin/$b" "$a"; done
  if awk '{ print $6 }' <<<"$c" | grep -Eq '(^/|(^|/)\.\.(/|$))'; then
    bad "$a: unsafe member names; not extracted"; return
  fi
  local x="$tmp/deb"; mkdir -p "$x"
  dpkg-deb -x "$dist/$a" "$x" || { bad "$a: cannot extract the package"; return; }
  for b in jsonfmt jsonfmt-gui; do
    [[ -f "$x/usr/bin/$b" && ! -L "$x/usr/bin/$b" && -x "$x/usr/bin/$b" ]] \
      && pass "$a: extracted /usr/bin/$b is an executable regular file" \
      || bad "$a: extracted /usr/bin/$b is missing, not a regular file or not executable"
    check_binary "$x/usr/bin/$b" "$t" "$a: $b"
  done
  run_binaries "$x/usr/bin" "$t" "$a" gui
}
check_dmg() { # asset target
  local a="$1" t="$2"
  if ! command -v hdiutil >/dev/null 2>&1; then skip "$a: disk image contents (needs macOS hdiutil)"; return; fi
  local mnt="$tmp/dmg-$t" work="$tmp/dmg-work-$t"
  dmg_verify "$dist/$a" "$work" "$a"
  dmg_attach "$dist/$a" "$mnt" "$work" "$a" || return
  local app; app="$(ls -d "$mnt"/*.app 2>/dev/null | head -1)"
  if [[ -z "$app" ]]; then bad "$a: no .app bundle"; dmg_detach "$mnt"; return; fi
  pass "$a: contains $(basename "$app")"
  local pv; pv="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist" 2>/dev/null)"
  [[ "$pv" == "$version" ]] && pass "$a: Info.plist CFBundleShortVersionString $pv" || bad "$a: Info.plist version '$pv'"
  local b
  for b in jsonfmt jsonfmt-gui; do
    [[ -x "$app/Contents/MacOS/$b" ]] && pass "$a: Contents/MacOS/$b is executable" || bad "$a: Contents/MacOS/$b missing or not executable"
    check_binary "$app/Contents/MacOS/$b" "$t" "$a: $b"
  done
  # The bundle carries a valid ad-hoc code signature (scripts/package-dmg.sh), so Gatekeeper
  # reports an unnotarized app rather than a damaged one.
  if command -v codesign >/dev/null 2>&1; then
    local cs
    if cs="$(codesign --verify --deep --strict --verbose=2 "$app" 2>&1)"; then
      pass "$a: code signature of $(basename "$app") is valid (codesign --verify --deep --strict)"
    else
      bad "$a: code signature of $(basename "$app") is missing or invalid"; printf '%s\n' "$cs" | tail -10 | sed 's/^/    /'
    fi
  else skip "$a: code signature (no codesign)"; fi
  [[ -f "$app/Contents/Resources/THIRD-PARTY-NOTICES.html" ]] && pass "$a: THIRD-PARTY-NOTICES.html in Resources" || bad "$a: THIRD-PARTY-NOTICES.html missing from Resources"
  run_binaries "$app/Contents/MacOS" "$t" "$a" gui
  dmg_detach "$mnt" || bad "$a: could not detach $mnt"
}
check_setup() { # asset target
  local a="$1"
  [[ "$(head -c 2 "$dist/$a")" == MZ ]] && pass "$a: Windows executable (MZ header)" || bad "$a: not a Windows executable"
  if command -v 7z >/dev/null 2>&1; then
    local l rc=0; l="$(7z l "$dist/$a" 2>&1 | tr -d '\r')" || rc=$?
    if [[ $rc -ne 0 ]]; then
      bad "$a: 7z cannot list the installer (exit $rc)"; printf '%s\n' "$l" | tail -15 | sed 's/^/    /'; return
    fi
    local b; for b in jsonfmt.exe jsonfmt-gui.exe; do
      if grep -Eq "(^| |/|\\\\)$b\$" <<<"$l"; then pass "$a: contains $b"
      else bad "$a: $b not found in installer"; printf '%s\n' "$l" | grep -E '^[0-9-]+ ' | tail -20 | sed 's/^/    /'; fi
    done
  else skip "$a: installer contents (no 7z); install/PATH/uninstall: scripts/smoke-installer-windows.ps1"; fi
}

# ---- main -------------------------------------------------------------------
[[ ${#targets[@]} -gt 0 ]] || targets=("${ALL_TARGETS[@]}")
echo "Verifying release assets for $version in $dist (host: ${host:-unknown})"
expected=(); expected_targets=()
for t in "${targets[@]}"; do
  printf '%s\n' "${ALL_TARGETS[@]}" | grep -qx "$t" || { bad "target $t is not a supported release target"; continue; }
  while IFS= read -r a; do expected+=("$a"); expected_targets+=("$t"); done < <(assets_for "$t")
done
for i in "${!expected[@]}"; do
  a="${expected[$i]}"; t="${expected_targets[$i]}"
  [[ -f "$dist/$a" ]] || { bad "missing asset $a"; continue; }
  echo "== $a ($(wc -c <"$dist/$a" | tr -d ' ') bytes)"
  case "$a" in
    jsonfmt-cli-*) check_archive "$a" "$t" cli ;;
    *-portable.*) check_archive "$a" "$t" portable ;;
    *.deb) check_deb "$a" "$t" ;;
    *.dmg) check_dmg "$a" "$t" ;;
    *-setup.exe) check_setup "$a" "$t" ;;
  esac
done

echo "== set and checksums"
if [[ $complete -eq 1 ]]; then
  extra=(SHA256SUMS manifest.json SHA256SUMS.sig jsonfmt-release-signing.pub.pem)
  [[ $unsigned -eq 1 ]] && extra=(SHA256SUMS manifest.json)
  want="$(printf '%s\n' "${expected[@]}" "${extra[@]}" | sort)"
  have="$(cd "$dist" && find . -maxdepth 1 -type f | sed 's|^\./||' | sort)"
  [[ "$want" == "$have" ]] && pass "exactly the ${#expected[@]} expected assets plus ${extra[*]}" \
    || bad "asset set differs: $(diff <(echo "$want") <(echo "$have") | grep '^[<>]' | tr '\n' ' ')"
fi
if [[ -f "$dist/SHA256SUMS" ]]; then
  # Every line must be "<64 hex>  <name>" or "<64 hex> *<name>" with a plain file name, so no
  # entry can be skipped, point into a subfolder or hide behind unusual spacing.
  if grep -Evq '^[0-9a-f]{64} [ *][A-Za-z0-9._+-]+$' "$dist/SHA256SUMS" || [[ ! -s "$dist/SHA256SUMS" ]]; then
    bad "SHA256SUMS has malformed lines: $(grep -Evn '^[0-9a-f]{64} [ *][A-Za-z0-9._+-]+$' "$dist/SHA256SUMS" | head -3 | tr '\n' ' ')"
  else pass "SHA256SUMS lines are well formed"; fi
  ( cd "$dist" && sha256 --check --strict SHA256SUMS >/dev/null 2>&1 ) && pass "SHA256SUMS verifies ($(wc -l <"$dist/SHA256SUMS" | tr -d ' ') files)" || bad "SHA256SUMS does not verify"
  listed="$(awk '{sub(/^\*/, "", $2); print $2}' "$dist/SHA256SUMS" | sort)"
  dupes="$(printf '%s\n' "$listed" | uniq -d)"
  [[ -z "$dupes" ]] && pass "SHA256SUMS has no duplicate entries" || bad "SHA256SUMS lists files more than once: $(tr '\n' ' ' <<<"$dupes")"
  if [[ $complete -eq 1 ]]; then
    [[ "$listed" == "$(printf '%s\n' "${expected[@]}" | sort)" ]] && pass "SHA256SUMS lists exactly the ${#expected[@]} release packages" \
      || bad "SHA256SUMS does not list exactly the expected packages: $(diff <(printf '%s\n' "${expected[@]}" | sort) <(echo "$listed") | grep '^[<>]' | tr '\n' ' ')"
  fi
  present="$(cd "$dist" && find . -maxdepth 1 -type f ! -name SHA256SUMS ! -name manifest.json ! -name SHA256SUMS.sig ! -name jsonfmt-release-signing.pub.pem | sed 's|^\./||' | sort)"
  [[ "$listed" == "$present" ]] && pass "SHA256SUMS lists every asset exactly once" || bad "SHA256SUMS and the directory differ"
  if [[ -f "$dist/manifest.json" ]]; then
    ok=1; while read -r sum name; do name="${name#\*}"; grep -q "\"name\": \"$name\".*\"sha256\": \"$sum\"" "$dist/manifest.json" || ok=0; done <"$dist/SHA256SUMS"
    [[ $ok -eq 1 ]] && pass "manifest.json matches SHA256SUMS" || bad "manifest.json does not match SHA256SUMS"
    [[ "$(grep -c "\"name\": " "$dist/manifest.json")" -eq "$(wc -l <"$dist/SHA256SUMS" | tr -d " ")" ]] \
      && pass "manifest.json has one entry per SHA256SUMS line" || bad "manifest.json and SHA256SUMS list a different number of files"
  fi
elif [[ $complete -eq 1 ]]; then bad "SHA256SUMS missing"
else skip "SHA256SUMS (not generated yet; scripts/checksums.sh)"; fi

# Release signature (ADR 0013): SHA256SUMS.sig must verify with the committed public key, and
# the attached public key must be that key.
committed_pub="$repo/packaging/release-signing/jsonfmt-release-signing.pub.pem"
# CI only (ci.yml `release scripts`, which has no access to the release key): trust a throwaway
# test key instead. The release and publish workflows never set this.
if [[ -n "${RELEASE_PUBLIC_KEY_FILE:-}" ]]; then
  echo "  NOTE  checking the signature against the test key $RELEASE_PUBLIC_KEY_FILE, not the release key"
  committed_pub="$RELEASE_PUBLIC_KEY_FILE"
fi
if [[ $unsigned -eq 1 ]]; then skip "release signature (--unsigned: added by the sign job)"
elif [[ -f "$dist/SHA256SUMS.sig" || $complete -eq 1 ]]; then
  if [[ ! -f "$dist/SHA256SUMS.sig" ]]; then bad "SHA256SUMS.sig missing"
  elif [[ ! -f "$committed_pub" ]]; then bad "no committed release public key (packaging/release-signing/)"
  elif ! command -v openssl >/dev/null 2>&1; then
    if [[ $complete -eq 1 ]]; then bad "release signature cannot be checked (no openssl)"; else skip "release signature (no openssl)"; fi
  else
    openssl dgst -sha256 -verify "$committed_pub" -signature "$dist/SHA256SUMS.sig" "$dist/SHA256SUMS" >/dev/null 2>&1 \
      && pass "SHA256SUMS.sig verifies with the committed release public key" \
      || bad "SHA256SUMS.sig does not verify with the committed release public key"
    if [[ -f "$dist/jsonfmt-release-signing.pub.pem" ]]; then
      cmp -s "$dist/jsonfmt-release-signing.pub.pem" "$committed_pub" \
        && pass "jsonfmt-release-signing.pub.pem is the committed public key" \
        || bad "jsonfmt-release-signing.pub.pem differs from the committed public key"
    else bad "jsonfmt-release-signing.pub.pem missing"; fi
  fi
else skip "release signature (not signed yet; scripts/sign-release.sh)"; fi

echo "Result: $npass passed, $nskip skipped, $nfail failed"
[[ $nfail -eq 0 ]]
