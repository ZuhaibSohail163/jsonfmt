#!/usr/bin/env bash
# Helpers for scripts/verify-release-assets.sh, sourced by it and by
# scripts/test-release-verify.sh. The caller defines pass/skip/bad (reporting) and
# may set $tmp (a scratch directory). External tools can be replaced through
# HDIUTIL and GUI_LAUNCH_SECONDS / GUI_LAUNCH_MODE (tests).

# ---- tar listings (dpkg-deb -c, tar -tv) --------------------------------------
# tar_entry_mode <listing> <path>: prints the mode string (e.g. -rwxr-xr-x) of the
# entry whose name is <path>, accepting "./usr/bin/x", "usr/bin/x" and "/usr/bin/x"
# and GNU or BSD `tar -tv` column layouts (the name is the last column; a symlink's
# " -> target" is dropped). Prints nothing if there is no such entry.
tar_entry_mode() {
  printf '%s\n' "$1" | awk -v want="$2" '
    { line = $0; sub(/ -> .*$/, "", line); n = split(line, f, /[ \t]+/); name = f[n]
      sub(/^\.\//, "", name); sub(/^\//, "", name)
      if (name == want) { print $1; exit } }'
}

# check_listed_executable <listing> <path> <label>: the entry must exist, be a
# regular file and have mode 0755 (-rwxr-xr-x).
check_listed_executable() {
  local mode; mode="$(tar_entry_mode "$1" "$2")"
  if [[ -z "$mode" ]]; then bad "$3: /$2 is missing from the package"
  elif [[ "${mode:0:1}" != "-" ]]; then bad "$3: /$2 is not a regular file (mode $mode)"
  elif [[ "$mode" != "-rwxr-xr-x" ]]; then bad "$3: /$2 has mode $mode, expected -rwxr-xr-x (0755)"
  else pass "$3: /$2 is a regular file with mode 0755"; fi
}

# ---- disk images (macOS) --------------------------------------------------------
MOUNTED=()
_hdiutil() { "${HDIUTIL:-hdiutil}" "$@"; }

# dmg_attach <dmg> <mountpoint> <workdir> <label>: mounts the image read-only.
# A licence agreement embedded in the image (cargo-packager adds the LICENSE file as
# one) makes `hdiutil attach` wait for an answer, and without one it reports
# "attach canceled". As Homebrew does (unpack_strategy/dmg.rb), attach first while
# declining ("q" leaves the pager, "n" declines), and if that is cancelled convert the
# image to a plain UDTO image, which carries no agreement, and attach that. The
# agreement is never accepted on anyone's behalf. Returns 1 with diagnostics if the
# image cannot be mounted.
dmg_attach() {
  local dmg="$1" mnt="$2" work="$3" label="$4" log="$3/hdiutil.log" cdr="$3/plain.cdr"
  mkdir -p "$mnt" "$work"
  : >"$log"
  if printf 'qn\n' | _hdiutil attach -nobrowse -readonly -noautoopen -mountpoint "$mnt" "$dmg" >>"$log" 2>&1; then
    MOUNTED+=("$mnt"); pass "$label: mounts"; return 0
  fi
  if grep -q 'attach canceled' "$log"; then
    if _hdiutil convert -quiet -format UDTO -o "$cdr" "$dmg" >>"$log" 2>&1 \
      && _hdiutil attach -nobrowse -readonly -noautoopen -mountpoint "$mnt" "$cdr" </dev/null >>"$log" 2>&1; then
      MOUNTED+=("$mnt")
      pass "$label: mounts (it carries a licence agreement; mounted an unchanged plain copy)"
      return 0
    fi
  fi
  bad "$label: cannot mount"
  echo "    --- hdiutil output ---"; sed 's/^/    /' "$log" | tail -40
  echo "    --- hdiutil imageinfo ---"
  _hdiutil imageinfo "$dmg" 2>&1 | grep -E 'Format|Checksum|License|Partition|Size' | head -20 | sed 's/^/    /'
  return 1
}

# dmg_verify <dmg> <workdir> <label>: the image's own checksums must verify
# (`hdiutil verify`). Kept separate from mounting, because the plain copy mounted
# for an image with a licence agreement has no checksums of its own.
dmg_verify() {
  local log="$2/verify.log"
  mkdir -p "$2"
  if _hdiutil verify "$1" </dev/null >"$log" 2>&1; then pass "$3: image checksum verifies (hdiutil verify)"
  else bad "$3: hdiutil verify failed"; tail -20 "$log" | sed 's/^/    /'; fi
}

# dmg_detach <mountpoint>: detaches, retrying and finally forcing it; forgets the
# mount point once it is detached.
dmg_detach() {
  local mnt="$1" i ok=1
  for i in 1 2 3; do
    if _hdiutil detach "$mnt" >/dev/null 2>&1; then ok=0; break; fi
    sleep "${DETACH_RETRY_SECONDS:-2}"
  done
  if [[ $ok -ne 0 ]] && _hdiutil detach -force "$mnt" >/dev/null 2>&1; then ok=0; fi
  if [[ $ok -ne 0 ]]; then echo "    warning: could not detach $mnt"; return 1; fi
  local keep=() m
  for m in "${MOUNTED[@]+"${MOUNTED[@]}"}"; do [[ "$m" == "$mnt" ]] || keep+=("$m"); done
  MOUNTED=("${keep[@]+"${keep[@]}"}")
}

# detach_all: detaches every image still mounted by dmg_attach (cleanup trap, so an
# image is detached even when a check fails or the script is interrupted).
detach_all() {
  local m
  for m in "${MOUNTED[@]+"${MOUNTED[@]}"}"; do dmg_detach "$m" || true; done
}

# ---- GUI start check ----------------------------------------------------------------
# launch_gui <binary> <label>: the GUI must still be running after GUI_LAUNCH_SECONDS
# (default 8). If it exits earlier, prints its exit code (101 = Rust panic), its
# output with RUST_BACKTRACE=1, the display settings and which X11/graphics libraries
# are installed (Linux), so the cause is visible in the log.
launch_gui() {
  local g="$1" label="$2" secs="${GUI_LAUNCH_SECONDS:-8}" log
  log="$(mktemp "${tmp:-/tmp}/gui-launch.XXXXXX")"
  local mode="${GUI_LAUNCH_MODE:-}"
  [[ -n "$mode" ]] || { [[ "$(uname -s)" == Linux ]] && mode=timeout || mode=background; }
  local code=0
  if [[ "$mode" == timeout ]]; then
    if [[ -z "${GUI_LAUNCH_WRAPPER:-}" && -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]]; then
      skip "$label: GUI launch (no display; set GUI_LAUNCH_WRAPPER=\"xvfb-run -a\")"; return
    fi
    # shellcheck disable=SC2086 # GUI_LAUNCH_WRAPPER is a command with arguments
    RUST_BACKTRACE=1 ${GUI_LAUNCH_WRAPPER:-} timeout "$secs" "$g" >"$log" 2>&1 || code=$?
    if [[ $code -eq 124 ]]; then pass "$label: GUI started and kept running for $secs s"; return; fi
  else
    RUST_BACKTRACE=1 "$g" >"$log" 2>&1 &
    local pid=$!
    sleep "$secs"
    if kill -0 "$pid" 2>/dev/null; then
      pass "$label: GUI started and kept running for $secs s"
      kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null
      return
    fi
    wait "$pid"; code=$?
  fi
  local why=""; [[ $code -eq 101 ]] && why=" (Rust panic)"
  bad "$label: GUI exited with code $code$why within $secs s"
  gui_diagnostics "$log"
}

gui_diagnostics() {
  echo "    --- GUI output (last 60 lines) ---"
  if [[ -s "$1" ]]; then tail -60 "$1" | sed 's/^/    /'; else echo "    (no output)"; fi
  echo "    --- display ---"
  echo "    DISPLAY=${DISPLAY:-<unset>} WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-<unset>} XDG_SESSION_TYPE=${XDG_SESSION_TYPE:-<unset>} GUI_LAUNCH_WRAPPER=${GUI_LAUNCH_WRAPPER:-<unset>}"
  if [[ "$(uname -s)" == Linux ]] && command -v ldconfig >/dev/null 2>&1; then
    echo "    --- runtime libraries (loaded at startup by winit/wgpu, not linked) ---"
    local lib cache; cache="$(ldconfig -p 2>/dev/null)"
    for lib in libX11.so.6 libX11-xcb.so.1 libXcursor.so.1 libXrandr.so.2 libXi.so.6 libxcb.so.1 \
      libxkbcommon.so.0 libxkbcommon-x11.so.0 libwayland-client.so.0 libEGL.so.1 libGL.so.1 libvulkan.so.1; do
      if grep -qF "$lib " <<<"$cache"; then echo "    found    $lib"; else echo "    MISSING  $lib"; fi
    done
  fi
}

# ---- commands -------------------------------------------------------------------------
# run_check <label> <command...>: pass if the command succeeds; otherwise fail and
# show its output (it was hidden before, which left failures without a cause).
run_check() {
  local label="$1" out; shift
  if out="$("$@" 2>&1)"; then pass "$label"
  else
    bad "$label"
    printf '%s\n' "$out" | tail -40 | sed 's/^/    /'
  fi
}
