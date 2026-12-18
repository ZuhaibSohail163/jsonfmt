#!/usr/bin/env bash
# Regression tests for scripts/clean-target.sh and the --clean-after / storage summary of
# scripts/check.sh. Every case runs against a fake repository in a temporary folder (a copy of the
# scripts and a small fake target/ tree), never against this repository's target/. GitHub, Git
# and the release verifier are replaced by fakes: no network, no commits, no real builds.
# Usage: bash scripts/test-clean-target.sh
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
src="$(pwd -P)"
export LC_ALL=C

work="$(mktemp -d)"
bgpids=()
cleanup() {
  local p; for p in "${bgpids[@]}"; do kill "$p" 2>/dev/null; done
  wait 2>/dev/null
  # Remove links first, so that no removal can follow one out of the temporary folder.
  find "$work" -type l -exec rm -f {} + 2>/dev/null
  rm -rf "$work"
}
trap cleanup EXIT
npass=0; nfail=0
ok() { npass=$((npass + 1)); echo "  ok    $1"; }
no() { nfail=$((nfail + 1)); echo "  FAIL  $1"; [[ -n "${out:-}" ]] && sed 's/^/        | /' <<<"$out" | head -20; }
check() { local d="$1"; shift; if "$@"; then ok "$d"; else no "$d"; fi; }

windows_bash() { case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) return 0 ;; esac; return 1; }
mklink_dir() { # <link> <existing folder>: a junction on Windows, a symbolic link elsewhere
  if windows_bash; then MSYS_NO_PATHCONV=1 cmd /c mklink /J "$(cygpath -w "$1")" "$(cygpath -w "$2")" >/dev/null
  else ln -s "$2" "$1"; fi
}

n=0
new_repo() { # creates a fake repository; sets $R and $T
  n=$((n + 1)); R="$work/repo$n"; T="$R/target"
  mkdir -p "$R/scripts" "$R/src" "$R/packaging/release-signing"
  cp "$src/scripts/clean-target.sh" "$R/scripts/"
  echo 'fn main() {}' >"$R/src/main.rs"; echo secret >"$R/secret.pem"; echo report >"$R/lcov.info"
  local d
  for d in debug/deps debug/incremental/s1 debug/build full-check/debug/deps full-check/debug/incremental/s2 \
    full-check-msrv/debug/deps llvm-cov-target/debug/deps release/incremental/s3 packager/x \
    msrv/debug/deps docs-check doc tmp x86_64-unknown-linux-gnu/release/.fingerprint notes old-build/debug; do
    mkdir -p "$T/$d"
  done
  echo a >"$T/debug/deps/a.rlib"; echo i >"$T/debug/incremental/s1/f"; : >"$T/debug/.cargo-lock"
  echo b >"$T/full-check/debug/deps/b.rlib"; echo i >"$T/full-check/debug/incremental/s2/f"; : >"$T/full-check/debug/.cargo-lock"
  echo c >"$T/full-check-msrv/debug/deps/c.rlib"; echo d >"$T/llvm-cov-target/debug/deps/d.rlib"; echo p >"$T/llvm-cov-target/x.profraw"
  echo e >"$T/release/e.exe"; echo i >"$T/release/incremental/s3/f"; echo n >"$T/packager/x/installer.nsi"
  echo f >"$T/msrv/debug/deps/f.rlib"; echo tag >"$T/docs-check/CACHEDIR.TAG"; echo h >"$T/doc/index.html"
  echo x >"$T/x86_64-unknown-linux-gnu/release/.fingerprint/x"
  echo keep >"$T/notes/notes.txt"; echo tag >"$T/old-build/CACHEDIR.TAG"; echo o >"$T/old-build/debug/o"
  echo tag >"$T/CACHEDIR.TAG"; echo '{}' >"$T/.rustc_info.json"
  mkdir -p "$work/outside$n"; echo keep >"$work/outside$n/keep"
}
snapshot() { (cd "$R" && find . | sort); }
ct() { out="$(bash "$R/scripts/clean-target.sh" "$@" </dev/null 2>&1)"; rc=$?; }
gone() { local p; for p in "$@"; do [[ ! -e "$T/$p" ]] || return 1; done; }
present() { local p; for p in "$@"; do [[ -e "$T/$p" ]] || return 1; done; }
preserved() { # files outside target/, target/'s own files and the unknown folders
  [[ -f "$R/src/main.rs" && -f "$R/secret.pem" && -f "$R/lcov.info" && -f "$T/CACHEDIR.TAG" && -f "$T/.rustc_info.json" \
    && -f "$T/notes/notes.txt" && -f "$work/outside$n/keep" ]]
}
has() { grep -q -- "$1" <<<"$out"; }
export CLEAN_TARGET_PROCESS_NAMES="ctfake-build-tool" # the real build tools must not influence the tests

echo "clean-target.sh tests ($(uname -s), bash $BASH_VERSION)"

echo "== report and summary (read-only)"
new_repo; before="$(snapshot)"
ct; check "report exits 0" [ "$rc" -eq 0 ]
check "report lists every category" bash -c 'for c in debug gate coverage release oneoff cross unknown; do grep -q "^  $c " <<<"$1" || exit 1; done' _ "$out"
check "report marks unknown folders as reported only" has "not a known category: reported only"
check "report shows logical and allocated totals" has "GiB logical (each hard-link name counted)"
ct --summary; check "summary is one line plus no warning under the threshold" bash -c '[[ $(wc -l <<<"$1") -eq 1 ]] && grep -q "^Build storage: target/ uses" <<<"$1"' _ "$out"
ct --summary --warn-gib 0.00000001; check "summary warns above the threshold and says nothing was deleted" bash -c 'grep -q "^WARNING: target/ uses" <<<"$1" && grep -q "Nothing was deleted" <<<"$1"' _ "$out"
JSONFMT_TARGET_WARN_GIB=0.00000001 ct --summary; check "JSONFMT_TARGET_WARN_GIB sets the threshold" has "^WARNING"
check "report and summary changed nothing" [ "$before" == "$(snapshot)" ]

echo "== usage errors (exit 2, nothing changed)"
for args in "--clean bogus" "--clean debug,nope" "--unknown ../x" "--unknown a/b" "--unknown .." "--unknown ." "--unknown /abs" \
  "--warn-gib 0" "--warn-gib abc" "--summary --clean debug" "--post-release v1.0.0 --clean debug" "--frobnicate"; do
  # shellcheck disable=SC2086 # split the argument list on purpose
  ct $args; check "rejects: $args" [ "$rc" -eq 2 ]
done
check "usage errors changed nothing" [ "$before" == "$(snapshot)" ]

echo "== dry run and confirmation"
ct --clean all --dry-run
check "dry run exits 0 and plans every known folder" bash -c '[[ $2 -eq 0 ]] && for p in debug full-check full-check-msrv llvm-cov-target release packager msrv docs-check doc tmp x86_64-unknown-linux-gnu; do grep -q "  plan  .* target/$p  (" <<<"$1" || exit 1; done' _ "$out" "$rc"
check "dry run plans no unknown folder" bash -c '! grep -q "target/notes\|target/old-build" <<<"$1"' _ "$out"
check "dry run changed nothing" [ "$before" == "$(snapshot)" ]
ct --clean debug; check "without --yes and without a terminal: exit 2" [ "$rc" -eq 2 ]
check "no confirmation changed nothing" [ "$before" == "$(snapshot)" ]

echo "== selective cleanup and repeated runs"
ct --clean debug --yes; check "--clean debug exits 0" [ "$rc" -eq 0 ]
check "only target/debug was removed" bash -c 'gone() { [[ ! -e $1/debug ]]; }; gone "$1" && [[ -d $1/full-check && -d $1/release && -d $1/msrv ]]' _ "$T"
check "unrelated files are preserved" preserved
check "before/after storage is reported" bash -c 'grep -q "^free space: .* GiB -> .* GiB (observed change" <<<"$1" && grep -q "^target/ allocated:" <<<"$1"' _ "$out"
ct --clean debug --yes; check "repeating it is safe (exit 0, nothing to remove)" bash -c '[[ $2 -eq 0 ]] && grep -q "Nothing to remove" <<<"$1"' _ "$out" "$rc"
ct --clean incremental --yes
check "--clean incremental removes only incremental caches" bash -c '[[ ! -e $1/full-check/debug/incremental && ! -e $1/release/incremental && -f $1/full-check/debug/deps/b.rlib && -f $1/release/e.exe ]]' _ "$T"
ct --clean gate,coverage --yes; check "a category list removes each listed category" bash -c '[[ $2 -eq 0 && ! -e $1/full-check && ! -e $1/full-check-msrv && ! -e $1/llvm-cov-target && -d $1/msrv ]]' _ "$T" "$rc"
ct --clean all --yes; check "--clean all removes the remaining known folders" gone release packager msrv docs-check doc tmp x86_64-unknown-linux-gnu
check "--clean all keeps unknown folders and target/'s own files" bash -c '[[ -d $1/notes && -d $1/old-build ]]' _ "$T"
check "everything outside the categories is preserved" preserved
check "no trash or lock is left behind" bash -c '[[ ! -e $1/.clean-target-trash && ! -e $1/.clean-target.lock ]]' _ "$T"

echo "== unknown folders"
new_repo
ct --unknown notes --yes; check "an unknown folder that is not Cargo output is refused (exit 2)" bash -c '[[ $2 -eq 2 && -f $1/notes/notes.txt ]]' _ "$T" "$rc"
ct --unknown debug --yes; check "--unknown refuses a folder of a known category" bash -c '[[ $2 -eq 2 && -d $1/debug ]] && grep -q "use --clean debug" <<<"$3"' _ "$T" "$rc" "$out"
ct --unknown missing --yes; check "--unknown refuses a missing folder" [ "$rc" -eq 2 ]
ct --unknown old-build --yes; check "--unknown removes a recognised Cargo folder" bash -c '[[ $2 -eq 0 && ! -e $1/old-build && -d $1/notes && -d $1/debug ]]' _ "$T" "$rc"

echo "== links and junctions"
new_repo
if mklink_dir "$T/debug/deps/escape" "$work/outside$n" && [[ -L "$T/debug/deps/escape" ]]; then
  ct --clean debug --yes
  check "a link inside a candidate refuses the cleanup (exit 1)" bash -c '[[ $2 -eq 1 ]] && grep -q "contains links" <<<"$3" && [[ -f $1/debug/deps/a.rlib ]]' _ "$T" "$rc" "$out"
  check "the link's target outside target/ is untouched" [ -f "$work/outside$n/keep" ]
  rm -f "$T/debug/deps/escape"
  mklink_dir "$T/linked" "$work/outside$n"
  ct; check "a top-level link is reported as a link" bash -c 'grep -q "^  link  *target/linked" <<<"$1"' _ "$out"
  ct --unknown linked --yes; check "--unknown refuses a link" bash -c '[[ $2 -eq 2 && -f $1/keep ]]' _ "$work/outside$n" "$rc"
  rm -rf "$T/release"; mklink_dir "$T/release" "$work/outside$n"
  ct --clean release --yes; check "a known name that is a link is never removed or followed" bash -c '[[ -L $1/release && -f $2/keep ]]' _ "$T" "$work/outside$n"
  check "everything else is preserved" preserved
else
  no "could not create a link or junction for the tests"
fi

echo "== concurrency protection"
new_repo; before="$(snapshot)"
mkdir "$T/.clean-target.lock"; printf 'tool=bash pid=%s host=%s started=x\n' "$$" "$(hostname 2>/dev/null || echo unknown)" >"$T/.clean-target.lock/owner"
ct --clean debug --yes; check "a running cleanup's lock refuses the cleanup (exit 3)" bash -c '[[ $2 -eq 3 && -d $1/debug ]]' _ "$T" "$rc"
ct --clean debug --dry-run; check "the dry run reports the lock too (exit 3)" [ "$rc" -eq 3 ]
printf 'tool=bash pid=999999 host=%s started=x\n' "$(hostname 2>/dev/null || echo unknown)" >"$T/.clean-target.lock/owner"
ct --clean msrv --yes 2>/dev/null; ct --clean oneoff --yes
check "a stale lock (its process ended) is replaced" bash -c '[[ $2 -eq 0 && ! -e $1/msrv ]] && grep -q "stale cleanup lock" <<<"$3"' _ "$T" "$rc" "$out"
check "the lock is released afterwards" [ ! -e "$T/.clean-target.lock" ]
fake_tool="$work/ctfake-build-tool"; windows_bash && fake_tool="$fake_tool.exe"
cp "$(command -v sleep)" "$fake_tool" && { "$fake_tool" 30 & bgpids+=($!); }
sleep 1
ct --clean debug --yes; check "a running build tool refuses the cleanup (exit 3)" bash -c '[[ $2 -eq 3 && -d $1/debug ]] && grep -q "build tools are running" <<<"$3"' _ "$T" "$rc" "$out"
kill "${bgpids[@]}" 2>/dev/null; wait 2>/dev/null; bgpids=()
if command -v flock >/dev/null 2>&1 || command -v perl >/dev/null 2>&1; then
  if command -v flock >/dev/null 2>&1; then flock -x "$T/debug/.cargo-lock" sleep 30 & else perl -MFcntl=:flock -e 'open(my $f, "<", $ARGV[0]) or die; flock($f, LOCK_EX) or die; sleep 30' "$T/debug/.cargo-lock" & fi
  bgpids+=($!); sleep 1
  ct --clean debug --yes; check "a held Cargo lock file refuses the cleanup (exit 3)" bash -c '[[ $2 -eq 3 && -d $1/debug ]] && grep -q "Cargo lock files are held" <<<"$3"' _ "$T" "$rc" "$out"
  kill "${bgpids[@]}" 2>/dev/null; wait 2>/dev/null; bgpids=()
  ct --clean debug --yes; check "after the build ends, the cleanup proceeds" bash -c '[[ $2 -eq 0 && ! -e $1/debug ]]' _ "$T" "$rc"
else
  echo "  skip  Cargo lock probe (no flock or perl)"
fi

echo "== partial failures and leftovers"
new_repo
mkdir -p "$T/.clean-target-trash/debug-old/x"; echo t >"$T/.clean-target-trash/debug-old/x/f"
ct; check "the report shows a leftover trash folder" has "left by an interrupted or failed cleanup"
if windows_bash; then
  # A Windows process holding a file open without delete sharing makes the move fail.
  held="$(cygpath -w "$T/full-check/debug/deps/b.rlib")"
  powershell.exe -NoProfile -Command "\$f = [IO.File]::Open('$held', 'Open', 'Read', 'Read'); Start-Sleep 20" & bgpids+=($!)
  sleep 3
  ct --clean debug,gate --yes
  check "a folder in use is kept, the others are removed (exit 1)" bash -c '[[ $2 -eq 1 && -f $1/full-check/debug/deps/b.rlib && ! -e $1/debug && ! -e $1/full-check-msrv ]] && grep -q "could not move target/full-check aside" <<<"$3"' _ "$T" "$rc" "$out"
  kill "${bgpids[@]}" 2>/dev/null; wait 2>/dev/null; bgpids=(); sleep 1
else
  chmod 555 "$T/full-check/debug/deps"
  ct --clean debug,gate --yes
  check "a folder that cannot be fully deleted stays in the trash (exit 1)" bash -c '[[ $2 -eq 1 && ! -e $1/debug ]] && grep -q "only partly removed" <<<"$3"' _ "$T" "$rc" "$out"
  find "$T/.clean-target-trash" -type d -exec chmod 755 {} + 2>/dev/null
fi
check "the leftover trash was removed by the cleaning run" bash -c '[[ ! -e $1/.clean-target-trash/debug-old ]]' _ "$T"
ct --clean gate --yes; check "the next run finishes the cleanup (exit 0)" bash -c '[[ $2 -eq 0 && ! -e $1/full-check && ! -e $1/.clean-target-trash ]]' _ "$T" "$rc"
check "unrelated files are preserved" preserved
rm -rf "$T"; ct; check "a missing target/ folder is reported, exit 0" bash -c '[[ $2 -eq 0 ]] && grep -q "no target/ folder" <<<"$1"' _ "$out" "$rc"
ct --clean all --yes; check "cleaning without target/ is a no-op, exit 0" [ "$rc" -eq 0 ]

echo "== --post-release (mocked GitHub, Git and verifier)"
SHA="1111111111111111111111111111111111111111"
fakes="$work/fakes"; mkdir -p "$fakes/assets"
printf '%s  pkg-a.tar.gz\n%s  pkg-b.zip\n' "$(printf 'a%.0s' {1..64})" "$(printf 'b%.0s' {1..64})" >"$fakes/assets/SHA256SUMS"
echo a >"$fakes/assets/pkg-a.tar.gz"; echo b >"$fakes/assets/pkg-b.zip"
cat >"$fakes/gh" <<'EOF'
#!/usr/bin/env bash
# Fake gh. FAKE_VIEW: the tab-separated "isDraft tagName targetCommitish" line, or "fail".
case "$1 $2" in
  "release view") [[ "${FAKE_VIEW:-}" == fail ]] && exit 1; printf '%s\n' "$FAKE_VIEW" ;;
  "release download")
    [[ "${FAKE_DOWNLOAD:-ok}" == fail ]] && exit 1
    while [[ $# -gt 0 ]]; do [[ "$1" == --dir ]] && dir="$2"; shift; done
    mkdir -p "$dir" && cp "$FAKE_ASSETS"/* "$dir/" ;;
  "attestation verify") [[ "$3" == *"${FAKE_ATTEST_FAIL:-none}"* ]] && exit 1; echo "$*" >>"$FAKE_LOG" ;;
  *) echo "fake gh: unexpected $*" >&2; exit 99 ;;
esac
EOF
cat >"$fakes/git" <<'EOF'
#!/usr/bin/env bash
# Fake git (read-only commands only). FAKE_GIT_MISSING / FAKE_GIT_DIFFERS change the answers.
[[ "$1" == -C ]] && shift 2
case "$1" in
  remote) echo "https://github.com/example/project.git" ;;
  cat-file) [[ -z "${FAKE_GIT_MISSING:-}" ]] ;;
  diff) [[ -z "${FAKE_GIT_DIFFERS:-}" ]] ;;
  *) echo "fake git: unexpected $*" >&2; exit 99 ;;
esac
EOF
chmod +x "$fakes/gh" "$fakes/git"
stub_release_scripts() {
  cat >"$R/scripts/release-tag.sh" <<'EOF'
#!/usr/bin/env bash
[[ "$1 $2 $3 $4 $5" == "check example/project v9.8.7 1111111111111111111111111111111111111111 --require" ]] || exit 98
exit "${FAKE_TAG_RC:-0}"
EOF
  cat >"$R/scripts/verify-release-assets.sh" <<'EOF'
#!/usr/bin/env bash
[[ "$2 $3" == "9.8.7 --complete" && -z "${RELEASE_PUBLIC_KEY_FILE:-}" ]] || { echo "  FAIL  wrong arguments: $*"; exit 97; }
echo "  PASS  exactly the 2 expected assets plus SHA256SUMS"
echo "  PASS  SHA256SUMS verifies (2 files)"
[[ -z "${FAKE_NO_SIG:-}" ]] && echo "  PASS  SHA256SUMS.sig verifies with the committed release public key"
echo "  SKIP  pkg-b.zip: contents (no tool)"
[[ "${FAKE_VERIFY_RC:-0}" -ne 0 ]] && echo "  FAIL  something"
echo "Result: x"; exit "${FAKE_VERIFY_RC:-0}"
EOF
}
export GH="$fakes/gh" GIT="$fakes/git" FAKE_ASSETS="$fakes/assets" FAKE_LOG="$work/attest.log"
good=$'false\tv9.8.7\t'"$SHA"
post_case() { # <description> <env assignments...>: the verification must fail and nothing may change
  local d="$1"; shift
  new_repo; stub_release_scripts; local b; b="$(snapshot)"
  out="$(env FAKE_VIEW="$good" "$@" bash "$R/scripts/clean-target.sh" --post-release v9.8.7 --yes </dev/null 2>&1)"; rc=$?
  check "$d: exit 1, nothing removed" bash -c '[[ $1 -eq 1 && "$2" == "$3" ]] && grep -q "post-release cleanup NOT performed" <<<"$4"' _ "$rc" "$b" "$(snapshot)" "$out"
}
post_case "a draft release" FAKE_VIEW=$'true\tv9.8.7\t'"$SHA"
post_case "a release of another tag" FAKE_VIEW=$'false\tv9.8.6\t'"$SHA"
post_case "a target that is not a commit SHA" FAKE_VIEW=$'false\tv9.8.7\tmain'
post_case "a failed GitHub request" FAKE_VIEW=fail
post_case "a tag that does not point at the commit" FAKE_TAG_RC=1
post_case "a released commit missing locally" FAKE_GIT_MISSING=1
post_case "a verifier that differs from the release's" FAKE_GIT_DIFFERS=1
post_case "a failed download" FAKE_DOWNLOAD=fail
post_case "a failed asset verification" FAKE_VERIFY_RC=1
post_case "an unconfirmed signature" FAKE_NO_SIG=1
post_case "a package without provenance" FAKE_ATTEST_FAIL=pkg-b.zip
new_repo; stub_release_scripts
out="$(FAKE_VIEW="$good" bash "$R/scripts/clean-target.sh" --post-release v1.0 --yes </dev/null 2>&1)"; rc=$?
check "a malformed tag is refused (exit 1)" [ "$rc" -eq 1 ]
: >"$FAKE_LOG"
out="$(FAKE_VIEW="$good" bash "$R/scripts/clean-target.sh" --post-release v9.8.7 --dry-run </dev/null 2>&1)"; rc=$?
check "post-release dry run verifies and plans, removes nothing" bash -c '[[ $2 -eq 0 && -d $1/debug ]] && grep -q "Release v9.8.7 verified" <<<"$3" && grep -q "Dry run" <<<"$3"' _ "$T" "$rc" "$out"
out="$(FAKE_VIEW="$good" bash "$R/scripts/clean-target.sh" --post-release v9.8.7 --yes </dev/null 2>&1)"; rc=$?
check "a verified release is cleaned up (exit 0)" bash -c '[[ $2 -eq 0 ]] && for p in debug full-check full-check-msrv llvm-cov-target release packager msrv docs-check doc tmp x86_64-unknown-linux-gnu; do [[ ! -e $1/$p ]] || exit 1; done' _ "$T" "$rc"
check "post-release keeps unknown folders and unrelated files" bash -c '[[ -d $1/old-build ]]' _ "$T"
check "post-release preserves files outside target/" preserved
check "the verification output separates publication, verifier, assets, signature and provenance" bash -c 'for k in "ok    publication:" "ok    verifier:" "ok    assets:" "ok    signature:" "ok    provenance: all 2 packages"; do grep -q "$k" <<<"$1" || exit 1; done' _ "$out"
check "packages the host could not inspect are listed as not inspected" has "not inspected on this host"
check "the verification output has no shell errors" bash -c '! grep -qi "command not found\|syntax error\|unbound variable" <<<"$1"' _ "$out"
check "provenance used the release workflow, tag and commit" bash -c 'grep -q -- "--signer-workflow example/project/.github/workflows/release.yml --source-ref refs/tags/v9.8.7 --source-digest 1111111111111111111111111111111111111111" "$1"' _ "$FAKE_LOG"
unset GH GIT

echo "== check.sh --clean-after and storage summary (fake cargo)"
gate_repo() {
  new_repo
  cp "$src/scripts/check.sh" "$R/scripts/"
  local s
  for s in test-release-verify.sh test-release-tag.sh test-install.sh test-release-signing.sh test-ci-changes.sh \
    test-ci-result.sh test-clean-target.sh jsonpath-cts.sh; do printf '#!/usr/bin/env bash\nexit 0\n' >"$R/scripts/$s"; done
  mkdir -p "$R/bin"
  cat >"$R/bin/cargo" <<'EOF'
#!/usr/bin/env bash
[[ -n "${FAKE_SLOW:-}" && "$*" == *"$FAKE_SLOW"* ]] && sleep 20
[[ -n "${FAKE_FAIL:-}" && "$*" == *"$FAKE_FAIL"* ]] && exit 1
exit 0
EOF
  printf '#!/usr/bin/env bash\necho "1.92-x86_64-unknown-linux-gnu (default)"\n' >"$R/bin/rustup"
  printf '#!/usr/bin/env bash\nexit 0\n' >"$R/bin/cargo-deny"
  chmod +x "$R/bin"/*
}
gate() { out="$(cd "$R" && PATH="$R/bin:$PATH" JSONFMT_CTS=x bash scripts/check.sh "$@" </dev/null 2>&1)"; rc=$?; }
gate_repo; gate --full --clean-after
check "after a passing full run, --clean-after removes only the gate folders" bash -c '[[ $2 -eq 0 && ! -e $1/full-check && ! -e $1/full-check-msrv && -d $1/debug && -d $1/llvm-cov-target ]]' _ "$T" "$rc"
check "the run ends with the storage summary" bash -c 'tail -1 <<<"$1" | grep -q "^Build storage: target/ uses"' _ "$out"
gate_repo; gate --full
check "without --clean-after nothing is removed" bash -c '[[ $2 -eq 0 && -d $1/full-check && -d $1/full-check-msrv ]]' _ "$T" "$rc"
gate_repo; FAKE_FAIL="doc --workspace" gate --full --clean-after
check "a failed run removes nothing and keeps its exit status" bash -c '[[ $2 -ne 0 && -d $1/full-check && -d $1/full-check-msrv ]]' _ "$T" "$rc"
check "a failed run still ends with the storage summary" bash -c 'grep -q "^Build storage: target/ uses" <<<"$1"' _ "$out"
gate_repo; rm "$R/bin/cargo-deny"; out="$(cd "$R" && PATH="$R/bin:$(sed 's#[^:]*cargo[^:]*:##g' <<<"$PATH")" JSONFMT_CTS=x bash scripts/check.sh --full --clean-after </dev/null 2>&1)"; rc=$?
if grep -q "SKIPPED: cargo deny" <<<"$out"; then
  check "a run with skipped steps removes nothing" bash -c '[[ -d $1/full-check ]] && grep -q "nothing removed, because 1 step(s) were skipped" <<<"$2"' _ "$T" "$out"
else echo "  skip  skipped-step case (a real cargo-deny is on PATH)"; fi
gate_repo; gate --clean-after; check "--clean-after without --full is a usage error" bash -c '[[ $2 -eq 2 && -d $1/full-check ]]' _ "$T" "$rc"
gate_repo
(cd "$R" && PATH="$R/bin:$PATH" JSONFMT_CTS=x FAKE_SLOW="doc --workspace" exec bash scripts/check.sh --full --clean-after </dev/null >/dev/null 2>&1) &
gp=$!; sleep 3; kill -INT "$gp" 2>/dev/null; kill "$gp" 2>/dev/null; wait "$gp" 2>/dev/null
pkill -f "$R/bin/cargo" 2>/dev/null
check "an interrupted run removes nothing" bash -c '[[ -d $1/full-check && -d $1/full-check-msrv ]]' _ "$T"

echo "clean-target tests: $npass passed, $nfail failed"
[[ $nfail -eq 0 ]]
