#!/usr/bin/env bash
# Verifies release assets before they are attached to a draft GitHub release.
#
# Usage: bash scripts/verify-release-assets.sh <dist-dir> <version> [options]
#   --target <triple>  check only this target's assets (repeatable); all of them must exist
#   --complete         require exactly the full asset set of every supported target,
#                      plus SHA256SUMS and manifest.json, and nothing else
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
# contents (needs 7z). SHA256SUMS is verified strictly if present. Checks whose
# tool is missing are reported as SKIP, never as passed. Exits 1 if any check failed.
set -uo pipefail

dist="${1:?usage: verify-release-assets.sh <dist-dir> <version> [options]}"
version="${2:?version required}"; shift 2
dist="$(cd "$dist" && pwd)" || exit 1
targets=(); complete=0; run=0; gui=0; cli_only=0
while [[ $# -gt 0 ]]; do
  case "$1" in
    --target) targets+=("$2"); shift 2 ;;
    --complete) complete=1; shift ;;
    --run) run=1; shift ;;
    --gui) gui=1; shift ;;
    --cli-only) cli_only=1; shift ;;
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
assets_for() { # target -> expected asset file names
  local t="$1" v="$version"
  echo "jsonfmt-cli-$v-$t.$(archive_ext "$t")"
  [[ $cli_only -eq 0 ]] && is_gui_target "$t" || return 0
  case "$t" in
    *windows*) echo "jsonfmt-gui-$v-$t-portable.zip"; echo "jsonfmt-gui-$v-$t-setup.exe" ;;
    *linux*)   echo "jsonfmt-gui-$v-$t-portable.tar.gz"; echo "jsonfmt-gui-$v-$t.deb" ;;
    *darwin*)  echo "jsonfmt-gui-$v-$t.dmg" ;;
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
check() { local msg="$1"; shift; if "$@" >/dev/null 2>&1; then pass "$msg"; else bad "$msg"; fi; }

sha256() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }
host="${HOST_TARGET:-$(rustc -vV 2>/dev/null | sed -n 's/^host: //p')}"
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT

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
launch_gui() { # path label
  local g="$1" label="$2"
  if [[ "$(uname -s)" == Linux ]]; then
    if [[ -z "${GUI_LAUNCH_WRAPPER:-}" && -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]]; then
      skip "$label: GUI launch (no display; set GUI_LAUNCH_WRAPPER=\"xvfb-run -a\")"; return
    fi
    local code=0; ${GUI_LAUNCH_WRAPPER:-} timeout 8 "$g" >/dev/null 2>&1 || code=$?
    [[ $code -eq 124 ]] && pass "$label: GUI started and kept running for 8 s" || bad "$label: GUI exited with code $code within 8 s"
  else
    "$g" >/dev/null 2>&1 & local pid=$!
    sleep 8
    if kill -0 "$pid" 2>/dev/null; then pass "$label: GUI started and kept running for 8 s"; kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null
    else wait "$pid"; bad "$label: GUI exited with code $? within 8 s"; fi
  fi
}

# ---- archive checks ---------------------------------------------------------
list_archive() { # archive -> file entries (directories removed), sorted
  case "$1" in
    *.zip) unzip -Z1 "$1" ;;
    *.tar.gz) tar -tzf "$1" ;;
  esac | grep -v '/$' | sort
}
check_archive() { # asset target kind(cli|portable)
  local a="$1" t="$2" kind="$3" top="${1%.zip}"; top="${top%.tar.gz}"
  local label="$a"
  local expected=("$(exe "$t" jsonfmt)" LICENSE README.md CLI.md THIRD-PARTY-NOTICES.html)
  [[ "$kind" == portable ]] && expected+=("$(exe "$t" jsonfmt-gui)" GUI.md)
  local want got
  want="$(printf "$top/%s\n" "${expected[@]}" | sort)"
  got="$(list_archive "$dist/$a")" || { bad "$label: cannot list archive"; return; }
  if [[ "$got" == "$want" ]]; then pass "$label: contents = ${expected[*]}"
  else bad "$label: unexpected contents: $(diff <(echo "$want") <(echo "$got") | grep '^[<>]' | tr '\n' ' ')"; fi
  if grep -Eq '(^/|\\|(^|/)\.\.(/|$))' <<<"$got"; then bad "$label: unsafe entry names"; else pass "$label: entry names are relative, '/'-separated, no '..'"; fi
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
    [[ $ok -eq 1 ]] && pass "$label: permissions (binaries 755, documents 644)"
  fi
  local x="$tmp/x-$a"; mkdir -p "$x"
  if case "$a" in *.zip) unzip -q "$dist/$a" -d "$x" ;; *) tar -xzf "$dist/$a" -C "$x" ;; esac; then
    pass "$label: extracts"
  else bad "$label: extraction failed"; return; fi
  local b
  for b in jsonfmt jsonfmt-gui; do
    [[ "$kind" == cli && "$b" == jsonfmt-gui ]] && continue
    local p; p="$x/$top/$(exe "$t" "$b")"
    [[ "$t" == *windows* || -x "$p" ]] && pass "$label: extracted $b is executable" || bad "$label: extracted $b is not executable"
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
  local c; c="$(dpkg-deb -c "$dist/$a")"
  local b
  for b in jsonfmt jsonfmt-gui; do
    grep -Eq "^-rwxr-xr-x .* \./usr/bin/$b$" <<<"$c" && pass "$a: /usr/bin/$b (755)" || bad "$a: /usr/bin/$b missing or not 755"
  done
  local x="$tmp/deb"; mkdir -p "$x"; dpkg-deb -x "$dist/$a" "$x"
  for b in jsonfmt jsonfmt-gui; do check_binary "$x/usr/bin/$b" "$t" "$a: $b"; done
  run_binaries "$x/usr/bin" "$t" "$a" gui
}
check_dmg() { # asset target
  local a="$1" t="$2"
  if ! command -v hdiutil >/dev/null 2>&1; then skip "$a: disk image contents (needs macOS hdiutil)"; return; fi
  local mnt="$tmp/dmg"; mkdir -p "$mnt"
  if ! hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$dist/$a" >/dev/null; then bad "$a: cannot mount"; return; fi
  pass "$a: mounts"
  local app; app="$(ls -d "$mnt"/*.app 2>/dev/null | head -1)"
  if [[ -z "$app" ]]; then bad "$a: no .app bundle"; hdiutil detach "$mnt" >/dev/null; return; fi
  pass "$a: contains $(basename "$app")"
  local pv; pv="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist" 2>/dev/null)"
  [[ "$pv" == "$version" ]] && pass "$a: Info.plist CFBundleShortVersionString $pv" || bad "$a: Info.plist version '$pv'"
  local b
  for b in jsonfmt jsonfmt-gui; do
    [[ -x "$app/Contents/MacOS/$b" ]] && pass "$a: Contents/MacOS/$b is executable" || bad "$a: Contents/MacOS/$b missing or not executable"
    check_binary "$app/Contents/MacOS/$b" "$t" "$a: $b"
  done
  [[ -f "$app/Contents/Resources/THIRD-PARTY-NOTICES.html" ]] && pass "$a: THIRD-PARTY-NOTICES.html in Resources" || bad "$a: THIRD-PARTY-NOTICES.html missing from Resources"
  run_binaries "$app/Contents/MacOS" "$t" "$a" gui
  hdiutil detach "$mnt" >/dev/null || hdiutil detach -force "$mnt" >/dev/null
}
check_setup() { # asset target
  local a="$1"
  [[ "$(head -c 2 "$dist/$a")" == MZ ]] && pass "$a: Windows executable (MZ header)" || bad "$a: not a Windows executable"
  if command -v 7z >/dev/null 2>&1; then
    local l; l="$(7z l "$dist/$a" 2>/dev/null | tr -d '\r')"
    local b; for b in jsonfmt.exe jsonfmt-gui.exe; do
      grep -Eq "(^| |/|\\\\)$b\$" <<<"$l" && pass "$a: contains $b" || bad "$a: $b not found in installer"
    done
  else skip "$a: installer contents (no 7z); install/PATH/uninstall: scripts/smoke-installer-windows.ps1"; fi
}

# ---- main -------------------------------------------------------------------
[[ ${#targets[@]} -gt 0 ]] || targets=("${ALL_TARGETS[@]}")
echo "Verifying release assets for $version in $dist (host: ${host:-unknown})"
expected=()
for t in "${targets[@]}"; do
  printf '%s\n' "${ALL_TARGETS[@]}" | grep -qx "$t" || { bad "target $t is not a supported release target"; continue; }
  while IFS= read -r a; do expected+=("$a"); done < <(assets_for "$t")
done
for a in "${expected[@]}"; do
  [[ -f "$dist/$a" ]] || { bad "missing asset $a"; continue; }
  t="$(grep -oE '(x86_64|aarch64)-(unknown-linux-gnu|apple-darwin|pc-windows-msvc)' <<<"$a")"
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
  want="$(printf '%s\n' "${expected[@]}" SHA256SUMS manifest.json | sort)"
  have="$(cd "$dist" && find . -maxdepth 1 -type f | sed 's|^\./||' | sort)"
  [[ "$want" == "$have" ]] && pass "exactly the ${#expected[@]} expected assets plus SHA256SUMS and manifest.json" \
    || bad "asset set differs: $(diff <(echo "$want") <(echo "$have") | grep '^[<>]' | tr '\n' ' ')"
fi
if [[ -f "$dist/SHA256SUMS" ]]; then
  ( cd "$dist" && sha256 --check --strict SHA256SUMS >/dev/null 2>&1 ) && pass "SHA256SUMS verifies ($(wc -l <"$dist/SHA256SUMS" | tr -d ' ') files)" || bad "SHA256SUMS does not verify"
  listed="$(awk '{sub(/^\*/, "", $2); print $2}' "$dist/SHA256SUMS" | sort)"
  present="$(cd "$dist" && find . -maxdepth 1 -type f ! -name SHA256SUMS ! -name manifest.json | sed 's|^\./||' | sort)"
  [[ "$listed" == "$present" ]] && pass "SHA256SUMS lists every asset exactly once" || bad "SHA256SUMS and the directory differ"
  if [[ -f "$dist/manifest.json" ]]; then
    ok=1; while read -r sum name; do name="${name#\*}"; grep -q "\"name\": \"$name\".*\"sha256\": \"$sum\"" "$dist/manifest.json" || ok=0; done <"$dist/SHA256SUMS"
    [[ $ok -eq 1 ]] && pass "manifest.json matches SHA256SUMS" || bad "manifest.json does not match SHA256SUMS"
  fi
elif [[ $complete -eq 1 ]]; then bad "SHA256SUMS missing"
else skip "SHA256SUMS (not generated yet; scripts/checksums.sh)"; fi

echo "Result: $npass passed, $nskip skipped, $nfail failed"
[[ $nfail -eq 0 ]]
