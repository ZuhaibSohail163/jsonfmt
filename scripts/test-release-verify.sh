#!/usr/bin/env bash
# Regression tests for scripts/release-verify-lib.sh (used by verify-release-assets.sh),
# run by the CI job "release scripts". Fake hdiutil and fake GUI programs stand in for
# the real ones, so this runs on any OS without packages, disk images or a display.
# Usage: bash scripts/test-release-verify.sh
set -uo pipefail
cd "$(dirname "$0")/.."
work="$(mktemp -d)"; trap 'rm -rf "$work"' EXIT
tmp="$work/tmp"; mkdir -p "$tmp"
# shellcheck source=scripts/release-verify-lib.sh
source scripts/release-verify-lib.sh

# Reporting functions the library calls. They print, and every scenario captures
# its output (the library runs in a subshell there), so RESULTS holds its lines.
RESULTS=""
pass() { echo "PASS $*"; }
skip() { echo "SKIP $*"; }
bad()  { echo "FAIL $*"; }

passed=0; failed=0; skipped=0
ok()  { passed=$((passed + 1)); echo "  PASS  $1"; }
nok() { failed=$((failed + 1)); echo "  FAIL  $1"; [[ -n "${2:-}" ]] && printf '%s\n' "$2" | sed 's/^/        /'; }
# expect <description> <regex that RESULTS must match> [<regex it must not match>]
expect() {
  if grep -Eq -- "$2" <<<"$RESULTS" && { [[ -z "${3:-}" ]] || ! grep -Eq -- "$3" <<<"$RESULTS"; }; then ok "$1"
  else nok "$1" "results: $RESULTS"; fi
}

echo "tar listings (.deb contents)"
GNU_DOT='drwxr-xr-x root/root         0 2026-12-04 21:40 ./usr/bin/
-rwxr-xr-x root/root   8123456 2026-12-04 21:40 ./usr/bin/jsonfmt
-rwxr-xr-x root/root  21234567 2026-12-04 21:40 ./usr/bin/jsonfmt-gui'
GNU_PLAIN='drwxr-xr-x 0/0               0 2026-12-04 21:40 usr/
drwxr-xr-x 0/0               0 2026-12-04 21:40 usr/bin/
-rwxr-xr-x 0/0         8123456 2026-12-04 21:40 usr/bin/jsonfmt
-rwxr-xr-x 0/0        21234567 2026-12-04 21:40 usr/bin/jsonfmt-gui'
BSD='-rwxr-xr-x  0 root   root  8123456 Dec  4 21:40 usr/bin/jsonfmt
-rwxr-xr-x  0 root   root 21234567 Dec  4 21:40 usr/bin/jsonfmt-gui'
[[ "$(tar_entry_mode "$GNU_DOT" usr/bin/jsonfmt)" == -rwxr-xr-x ]] && ok "GNU listing with ./ prefix (dpkg-deb style)" || nok "GNU listing with ./ prefix"
[[ "$(tar_entry_mode "$GNU_PLAIN" usr/bin/jsonfmt)" == -rwxr-xr-x ]] && ok "GNU listing without ./ (cargo-packager style; the CI false failure)" || nok "GNU listing without ./"
[[ "$(tar_entry_mode "$BSD" usr/bin/jsonfmt-gui)" == -rwxr-xr-x ]] && ok "BSD tar listing layout" || nok "BSD tar listing layout"
[[ -z "$(tar_entry_mode "$GNU_PLAIN" usr/bin/jsonfmt-g)" ]] && ok "no partial-name match" || nok "no partial-name match"
for listing in "$GNU_DOT" "$GNU_PLAIN" "$BSD"; do
  RESULTS="$(check_listed_executable "$listing" usr/bin/jsonfmt pkg; check_listed_executable "$listing" usr/bin/jsonfmt-gui pkg)"
  expect "valid package passes ($(head -c 12 <<<"$listing")…)" '^PASS pkg: /usr/bin/jsonfmt-gui is a regular file with mode 0755' '^FAIL'
done
RESULTS="$(check_listed_executable "$(grep -v 'jsonfmt-gui' <<<"$GNU_PLAIN")" usr/bin/jsonfmt-gui pkg)"
expect "missing executable fails" '^FAIL pkg: /usr/bin/jsonfmt-gui is missing'
RESULTS="$(check_listed_executable "$(sed 's|^-rwxr-xr-x\(.*usr/bin/jsonfmt\)$|-rw-r--r--\1|' <<<"$GNU_PLAIN")" usr/bin/jsonfmt pkg)"
expect "mode 0644 fails" '^FAIL pkg: /usr/bin/jsonfmt has mode -rw-r--r--'
RESULTS="$(check_listed_executable "$(sed 's|^-rwxr-xr-x\(.*usr/bin/jsonfmt\)$|-rwxrwxrwx\1|' <<<"$GNU_PLAIN")" usr/bin/jsonfmt pkg)"
expect "mode 0777 fails" '^FAIL pkg: /usr/bin/jsonfmt has mode -rwxrwxrwx'
RESULTS="$(check_listed_executable 'lrwxrwxrwx 0/0 0 2026-12-04 21:40 usr/bin/jsonfmt -> ../lib/jsonfmt/jsonfmt' usr/bin/jsonfmt pkg)"
expect "symlink instead of a file fails" '^FAIL pkg: /usr/bin/jsonfmt is not a regular file'
RESULTS="$(check_listed_executable 'drwxr-xr-x 0/0 0 2026-12-04 21:40 usr/bin/jsonfmt/' usr/bin/jsonfmt pkg)"
expect "directory listed with a trailing slash is not the file" '^FAIL pkg: /usr/bin/jsonfmt is missing'

echo "disk images (fake hdiutil)"
fake_hdiutil="$work/hdiutil"
cat >"$fake_hdiutil" <<'FAKE'
#!/usr/bin/env bash
# Fake hdiutil. FAKE_DMG selects the scenario; every call is appended to $FAKE_LOG.
echo "$*" >>"$FAKE_LOG"
cmd="$1"; shift
last="${*: -1}"
case "$cmd" in
  verify) [[ "$FAKE_DMG" == corrupt-checksum ]] && { echo "hdiutil: verify failed - corrupt image"; exit 1; }; echo "verified CRC32"; exit 0 ;;
  attach)
    input="$(cat)"
    case "$FAKE_DMG" in
      plain) exit 0 ;;
      eula|eula-cdr-fails|eula-convert-fails)
        if [[ "$last" == *.cdr ]]; then [[ "$FAKE_DMG" == eula-cdr-fails ]] && { echo "hdiutil: attach failed - no mountable file systems" >&2; exit 1; }; exit 0; fi
        echo "MIT License ... Copyright (c) 2026"   # the agreement text, shown by the pager
        [[ "$input" == "qn" ]] || { echo "unexpected answer '$input'" >&2; exit 9; }
        echo "hdiutil: attach canceled" >&2; exit 1 ;;
      corrupt) echo "hdiutil: attach failed - image not recognized" >&2; exit 1 ;;
    esac ;;
  convert) [[ "$FAKE_DMG" == eula-convert-fails ]] && { echo "hdiutil: convert failed" >&2; exit 1; }; exit 0 ;;
  detach) [[ "$1" == -force || "${FAKE_DETACH:-ok}" == ok ]] && exit 0; exit 1 ;;
  imageinfo) echo "Format: UDZO"; echo "Software License Agreement: true"; exit 0 ;;
esac
exit 2
FAKE
chmod +x "$fake_hdiutil"
export HDIUTIL="$fake_hdiutil" FAKE_LOG="$work/hdiutil.calls" DETACH_RETRY_SECONDS=0
dmg_case() { # scenario -> runs verify + attach; output in OUT, calls in CALLS
  export FAKE_DMG="$1"; : >"$FAKE_LOG"; RESULTS=""; MOUNTED=()
  OUT="$(dmg_verify x.dmg "$work/w-$1" x.dmg; dmg_attach x.dmg "$work/m-$1" "$work/w-$1" x.dmg; echo "attach=$?"; echo "mounted=${MOUNTED[*]-}")"
  CALLS="$(cat "$FAKE_LOG")"
}
dmg_case plain
RESULTS="$OUT"; expect "plain image: verifies and mounts" '^PASS x.dmg: mounts$' '^FAIL'
grep -q '^convert' <<<"$CALLS" && nok "plain image is not converted" || ok "plain image is not converted"
dmg_case eula
RESULTS="$OUT"; expect "image with a licence agreement mounts via a plain copy (the CI 'attach canceled')" 'PASS x.dmg: mounts \(it carries a licence agreement' '^FAIL'
grep -q '^convert -quiet -format UDTO' <<<"$CALLS" && ok "…converted with -format UDTO" || nok "converted with UDTO" "$CALLS"
grep -q 'attach=0' <<<"$OUT" && grep -q "mounted=$work/m-eula" <<<"$OUT" && ok "…and recorded for detaching" || nok "recorded mount" "$OUT"
dmg_case eula-convert-fails
RESULTS="$OUT"; expect "licence agreement + failed conversion fails, with diagnostics" '^FAIL x.dmg: cannot mount' '^PASS x.dmg: mounts'
grep -q 'hdiutil: convert failed' <<<"$OUT" && grep -q 'Software License Agreement: true' <<<"$OUT" && ok "…shows hdiutil output and imageinfo" || nok "diagnostics" "$OUT"
dmg_case eula-cdr-fails
RESULTS="$OUT"; expect "plain copy that does not mount fails" '^FAIL x.dmg: cannot mount' '^PASS x.dmg: mounts'
dmg_case corrupt
RESULTS="$OUT"; expect "other attach errors fail without a conversion attempt" '^FAIL x.dmg: cannot mount' '^PASS x.dmg: mounts'
grep -q '^convert' <<<"$CALLS" && nok "no conversion for a non-licence failure" "$CALLS" || ok "no conversion for a non-licence failure"
grep -q 'attach=1' <<<"$OUT" && grep -q 'mounted=$' <<<"$OUT" && ok "…and nothing is recorded as mounted" || nok "nothing mounted" "$OUT"
dmg_case corrupt-checksum
RESULTS="$OUT"; expect "a failed hdiutil verify is a failure" '^FAIL x.dmg: hdiutil verify failed'
export FAKE_DMG=plain; : >"$FAKE_LOG"; MOUNTED=("$work/a" "$work/b")
dmg_detach "$work/a" >/dev/null; [[ "${MOUNTED[*]}" == "$work/b" ]] && ok "detach forgets the mount point" || nok "detach forgets" "${MOUNTED[*]}"
detach_all >/dev/null; [[ ${#MOUNTED[@]} -eq 0 ]] && grep -q "^detach $work/b" "$FAKE_LOG" && ok "cleanup detaches what is still mounted" || nok "cleanup" "$(cat "$FAKE_LOG")"
export FAKE_DETACH=busy; : >"$FAKE_LOG"; MOUNTED=("$work/c")
dmg_detach "$work/c" >/dev/null; grep -q '^detach -force' "$FAKE_LOG" && [[ ${#MOUNTED[@]} -eq 0 ]] && ok "busy image: retried, then forced" || nok "forced detach" "$(cat "$FAKE_LOG")"
unset FAKE_DETACH

echo "GUI start check (fake GUI programs)"
mkgui() { printf '#!/usr/bin/env bash\n%s\n' "$2" >"$work/$1"; chmod +x "$work/$1"; }
mkgui stays 'echo "window open"; sleep 30'
mkgui panics 'echo "thread '"'"'main'"'"' panicked at winit/src/platform_impl/linux/x11/mod.rs:282:
Library libxkbcommon-x11.so could not be loaded." >&2; echo "stack backtrace: (RUST_BACKTRACE=$RUST_BACKTRACE)" >&2; exit 101'
mkgui quits 'exit 0'
export GUI_LAUNCH_SECONDS=1
for mode in background timeout; do
  # The timeout mode is the Linux path and needs coreutils `timeout`, which macOS
  # does not have (there launch_gui uses the background mode). Skip it visibly.
  if [[ "$mode" == timeout ]] && ! command -v timeout >/dev/null 2>&1; then
    skipped=$((skipped + 1)); echo "  SKIP  timeout mode: no 'timeout' command on this OS (Linux-only path; CI runs it on Linux)"
    continue
  fi
  export GUI_LAUNCH_MODE=$mode DISPLAY=:99 GUI_LAUNCH_WRAPPER=""
  RESULTS="$(launch_gui "$work/stays" gui)"
  expect "$mode: a GUI that keeps running passes" '^PASS gui: GUI started and kept running' '^FAIL'
  OUT="$(launch_gui "$work/panics" gui)"; RESULTS="$OUT"
  expect "$mode: exit 101 fails" '^FAIL gui: GUI exited with code 101 \(Rust panic\)'
  grep -q 'libxkbcommon-x11.so could not be loaded' <<<"$OUT" && grep -q 'RUST_BACKTRACE=1' <<<"$OUT" && grep -q 'DISPLAY=:99' <<<"$OUT" \
    && ok "$mode: …panic message, backtrace setting and display are shown" || nok "$mode: diagnostics" "$OUT"
  RESULTS="$(launch_gui "$work/quits" gui)"
  expect "$mode: a GUI that exits at once (code 0) still fails" '^FAIL gui: GUI exited with code 0'
done
export GUI_LAUNCH_MODE=timeout DISPLAY="" WAYLAND_DISPLAY="" GUI_LAUNCH_WRAPPER=""
RESULTS="$(launch_gui "$work/stays" gui)"
expect "no display and no wrapper: reported as SKIP, not as a pass" '^SKIP gui: GUI launch \(no display' '^PASS'
unset GUI_LAUNCH_MODE GUI_LAUNCH_SECONDS

echo "disk image creation (scripts/package-dmg.sh, fake codesign, ditto and hdiutil)"
dmgbin="$work/dmgbin"; mkdir -p "$dmgbin"
cat >"$dmgbin/hdiutil" <<'FAKE'
#!/usr/bin/env bash
# Fake hdiutil for package-dmg.sh. `create` fails while $DMG_FAILS_LEFT (a counter file) holds
# a number above 0, after writing a partial image as a real failure might; then it succeeds.
echo "hdiutil $*" >>"$DMG_LOG"
out="${*: -1}"
case "$1" in
  create)
    left="$(cat "$DMG_FAILS_LEFT")"
    if [[ "$left" == always || "$left" -gt 0 ]]; then
      [[ "$left" == always ]] || echo $((left - 1)) >"$DMG_FAILS_LEFT"
      echo partial >"$out"
      echo "hdiutil: create failed - Fake failure for the test" >&2
      exit 1
    fi
    [[ ! -e "$out" ]] || { echo "hdiutil: create: $out already exists (partial file kept)" >&2; exit 1; }
    echo complete >"$out" ;;
  verify) [[ "$(cat "$out")" == complete ]] || { echo "hdiutil: verify failed - corrupt image" >&2; exit 1; } ;;
esac
FAKE
cat >"$dmgbin/codesign" <<'FAKE'
#!/usr/bin/env bash
[[ "$1" == --display ]] && echo "Identifier=io.github.zuhaibsohail163.jsonfmt"
exit 0
FAKE
cat >"$dmgbin/ditto" <<'FAKE'
#!/usr/bin/env bash
cp -R "${@: -2:1}" "${@: -1}"
FAKE
# Git Bash on Windows cannot link to the missing /Applications; there a stand-in records it.
if ! ln -s /nonexistent-link-target "$work/ln-probe" 2>/dev/null; then
  printf '#!/usr/bin/env bash\necho "link to $2" >"${@: -1}"\n' >"$dmgbin/ln"
fi
chmod +x "$dmgbin"/*
app="$work/SyntaxDesk.app"; mkdir -p "$app/Contents/MacOS"
printf '#!/bin/sh\n' >"$app/Contents/MacOS/jsonfmt-gui"; printf '#!/bin/sh\n' >"$app/Contents/MacOS/jsonfmt"
dmg_out="$work/dmg-out"; mkdir -p "$dmg_out"; echo keep >"$dmg_out/unrelated.txt"
dmg_file="$dmg_out/jsonfmt-$(sed -n '/^\[workspace.package\]/,/^\[/{s/^version = "\(.*\)"/\1/p;}' Cargo.toml)-osx-arm64.dmg"
# package_dmg <failures before success, or "always"> [extra environment...]: sets OUT, CODE, CREATES.
package_dmg() {
  echo "$1" >"$work/fails-left"; : >"$work/dmg.calls"; rm -f "$dmg_file"; shift
  OUT="$(env PATH="$dmgbin:$PATH" DMG_LOG="$work/dmg.calls" DMG_FAILS_LEFT="$work/fails-left" \
    DMG_CREATE_RETRY_SECONDS=0 "$@" bash scripts/package-dmg.sh aarch64-apple-darwin "$app" "$dmg_out" 2>&1)"; CODE=$?
  CREATES="$(grep -c '^hdiutil create' "$work/dmg.calls")"
}
package_dmg 0
[[ $CODE -eq 0 && $CREATES -eq 1 && "$(cat "$dmg_file")" == complete ]] && ok "first attempt succeeds: one hdiutil create, release file name kept" || nok "first attempt" "$OUT"
grep -q '::warning::' <<<"$OUT" && nok "no warning without a retry" "$OUT" || ok "no warning without a retry"
grep -q '^hdiutil verify' "$work/dmg.calls" && ok "…and the image is verified" || nok "verify called" "$(cat "$work/dmg.calls")"
package_dmg 2
[[ $CODE -eq 0 && $CREATES -eq 3 && "$(cat "$dmg_file")" == complete ]] && ok "two failures, then success on the third attempt (partial image removed before retrying)" || nok "retry then success" "$OUT"
[[ "$(grep -c 'hdiutil: create failed - Fake failure' <<<"$OUT")" -eq 2 && "$(grep -c '::warning::hdiutil create failed' <<<"$OUT")" -eq 2 ]] \
  && ok "…every failure shows hdiutil's own message and a warning" || nok "retry diagnostics" "$OUT"
package_dmg always
[[ $CODE -ne 0 && $CREATES -eq 3 ]] && ok "a permanent failure still fails, after exactly 3 attempts" || nok "permanent failure" "code $CODE, creates $CREATES: $OUT"
grep -q '::error::hdiutil create failed 3 times' <<<"$OUT" && ok "…with an error naming the attempts" || nok "final error" "$OUT"
[[ ! -e "$dmg_file" ]] && ok "…and leaves no partial image behind" || nok "partial image left" "$(ls -la "$dmg_out")"
package_dmg 1 DMG_CREATE_ATTEMPTS=1
[[ $CODE -ne 0 && $CREATES -eq 1 ]] && ok "DMG_CREATE_ATTEMPTS bounds the attempts" || nok "attempt bound" "code $CODE, creates $CREATES"
[[ "$(cat "$dmg_out/unrelated.txt")" == keep ]] && ok "other files in the output folder are untouched" || nok "unrelated file changed"

echo "commands"
RESULTS="$(run_check "succeeds" true)"; expect "run_check: success passes" '^PASS succeeds'
OUT="$(run_check "smoke" bash -c 'echo "SMOKE FAIL: csv conversion"; exit 1')"; RESULTS="$OUT"
expect "run_check: failure fails" '^FAIL smoke'
grep -q 'SMOKE FAIL: csv conversion' <<<"$OUT" && ok "run_check: …and shows the command's output" || nok "run_check output" "$OUT"

echo "glibc floor (scripts/check-glibc.sh, fake objdump)"
# The fake prints the dynamic symbol table of the file it is given: the file's own content.
cat >"$work/objdump" <<'FAKE'
#!/usr/bin/env bash
[[ "$1" == -T ]] || exit 9
[[ "$(cat "$2")" == unreadable ]] && { echo "objdump: $2: file format not recognized" >&2; exit 1; }
cat "$2"
FAKE
chmod +x "$work/objdump"
sym() { printf '0000000000000000      DF *UND*  0000000000000000 (%s) %s\n' "$1" "$2"; }
{ sym GLIBC_2.2.5 memcpy; sym GLIBC_2.34 __libc_start_main; sym GLIBC_2.35 __rseq_offset; sym GLIBC_2.17 clock_gettime; } >"$work/ok.bin"
{ sym GLIBC_2.2.5 memcpy; sym GLIBC_2.38 __isoc23_strtol; sym GLIBC_2.36 arc4random; } >"$work/new.bin"
{ sym GLIBC_2.9 pipe2; sym GLIBC_2.10 accept4; } >"$work/minor.bin"
sym GCC_3.0 _Unwind_Resume >"$work/none.bin"
echo unreadable >"$work/bad.bin"
glibc() { OUT="$(OBJDUMP="$work/objdump" bash scripts/check-glibc.sh "$@" 2>&1)"; CODE=$?; }
glibc 2.35 "$work/ok.bin"
[[ $CODE -eq 0 ]] && grep -q 'highest glibc symbol version 2.35' <<<"$OUT" && ok "glibc: up to the floor passes and reports the highest version (2.35)" || nok "glibc floor pass" "$OUT"
glibc 2.35 "$work/new.bin"
[[ $CODE -ne 0 ]] && grep -q 'needs glibc 2.38; newer than the 2.35 floor: 2.36 2.38' <<<"$OUT" && ok "glibc: a newer symbol fails and names every newer version" || nok "glibc newer" "$OUT"
glibc 2.35 "$work/minor.bin"
[[ $CODE -eq 0 ]] && grep -q 'version 2.10 ' <<<"$OUT" && ok "glibc: versions compare numerically (2.10 > 2.9, both <= 2.35)" || nok "glibc numeric compare" "$OUT"
glibc 2.9 "$work/minor.bin"
[[ $CODE -ne 0 ]] && ok "glibc: 2.10 is newer than a 2.9 floor (not a string comparison)" || nok "glibc 2.10 vs 2.9" "$OUT"
glibc 2.35 "$work/none.bin"
[[ $CODE -ne 0 ]] && grep -q 'no GLIBC_ symbol versions found' <<<"$OUT" && ok "glibc: no GLIBC_ reference at all fails (never a silent pass)" || nok "glibc none" "$OUT"
glibc 2.35 "$work/bad.bin"
[[ $CODE -ne 0 ]] && grep -q 'objdump -T failed' <<<"$OUT" && ok "glibc: an unreadable binary fails" || nok "glibc unreadable" "$OUT"
glibc 2.35 "$work/ok.bin" "$work/new.bin"
[[ $CODE -ne 0 ]] && grep -q '^ok .*ok.bin' <<<"$OUT" && grep -q '^FAIL .*new.bin' <<<"$OUT" && ok "glibc: every binary is checked; one failure fails the run" || nok "glibc several" "$OUT"
glibc 2.35 "$work/missing.bin"
[[ $CODE -ne 0 ]] && ok "glibc: a missing file fails" || nok "glibc missing" "$OUT"
glibc 2.35
[[ $CODE -eq 2 ]] && ok "glibc: no binary is a usage error" || nok "glibc usage" "code $CODE: $OUT"
glibc 2.x "$work/ok.bin"
[[ $CODE -eq 2 ]] && ok "glibc: an invalid floor is a usage error" || nok "glibc invalid floor" "code $CODE: $OUT"

echo
echo "release-verify tests: $passed passed, $failed failed, $skipped skipped"
[[ "$failed" -eq 0 ]]
