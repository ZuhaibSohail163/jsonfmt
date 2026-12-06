#!/usr/bin/env bash
# Regression tests for scripts/release-tag.sh (resolve, check, release-absent, on-main,
# ci-passed, rc-validated), run by
# the CI job "release scripts".
# A fake `gh` replays responses shaped exactly like the real CLI's (cli/cli
# pkg/cmd/api/api.go): with --include it prints "HTTP/2.0 <status>", headers and a
# blank line; on success the --jq result follows, on an HTTP error the raw JSON error
# body follows (the filter is skipped), "gh: <message> (HTTP <n>)" goes to stderr and
# the exit status is 1. No network access, no real gh, no jq needed.
# Usage: bash scripts/test-release-tag.sh
set -euo pipefail
cd "$(dirname "$0")/.."

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
fake="$work/gh"
cat >"$fake" <<'FAKE'
#!/usr/bin/env bash
# Fake gh: answers from files in $FAKE_GH_DIR named after the request.
set -u
include=0; key=""
if [[ "${1:-}" == "release" && "${2:-}" == "view" ]]; then
  key="release-view-${3:-}"
else
  for a in "$@"; do
    case "$a" in
      --include|-i) include=1 ;;
      repos/*) key="$(printf '%s' "$a" | tr '/?&' '_~+')" ;;
    esac
  done
fi
f="$FAKE_GH_DIR/$key"
if [[ ! -f "$f.rc" ]]; then echo "fake gh: unexpected request '$*'" >&2; exit 99; fi
if [[ -f "$f.out" ]]; then
  if [[ "$include" -eq 1 ]]; then cat "$f.out"; else sed '1,/^\r\{0,1\}$/d' "$f.out"; fi
fi
if [[ -f "$f.err" ]]; then cat "$f.err" >&2; fi
exit "$(cat "$f.rc")"
FAKE
chmod +x "$fake"
export GH="$fake" FAKE_GH_DIR="$work/responses"
unset GITHUB_ACTIONS

REPO="ZuhaibSohail163/jsonfmt"
TAG="v0.2.0-rc.1"
C1="1111111111111111111111111111111111111111" # expected commit
C2="2222222222222222222222222222222222222222" # another commit
T1="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" # annotated tag object
T2="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" # tag object pointing at a tag object
NOT_FOUND='{"message":"Not Found","documentation_url":"https://docs.github.com/rest/git/refs#get-a-reference","status":"404"}'

reset() { rm -rf "$FAKE_GH_DIR"; mkdir -p "$FAKE_GH_DIR"; }
key() { printf '%s' "$1" | tr '/?&' '_~+'; } # query strings: no "?" in Windows file names
# ok <path> <filtered output>: HTTP 200, exit 0.
ok() {
  local k; k="$(key "$1")"
  printf 'HTTP/2.0 200 OK\r\nContent-Type: application/json; charset=utf-8\r\n\r\n%s\n' "$2" >"$FAKE_GH_DIR/$k.out"
  echo 0 >"$FAKE_GH_DIR/$k.rc"
}
# http_error <path> <status> <reason> <body> <stderr message>: exit 1.
http_error() {
  local k; k="$(key "$1")"
  printf 'HTTP/2.0 %s %s\r\nContent-Type: application/json; charset=utf-8\r\n\r\n%s\n' "$2" "$3" "$4" >"$FAKE_GH_DIR/$k.out"
  printf 'gh: %s\n' "$5" >"$FAKE_GH_DIR/$k.err"
  echo 1 >"$FAKE_GH_DIR/$k.rc"
}
# network_error <path>: no HTTP response at all.
network_error() {
  local k; k="$(key "$1")"
  echo 'error connecting to api.github.com' >"$FAKE_GH_DIR/$k.err"
  echo 1 >"$FAKE_GH_DIR/$k.rc"
}
tag_ref() { echo "repos/$REPO/git/ref/tags/$TAG"; }
repo_ok() { ok "repos/$REPO" "$REPO"; }
tag_missing() { http_error "$(tag_ref)" 404 "Not Found" "$NOT_FOUND" "Not Found (HTTP 404)"; repo_ok; }
lightweight() { ok "$(tag_ref)" "$(printf 'refs/tags/%s\tcommit\t%s' "$TAG" "$1")"; }
annotated() {
  ok "$(tag_ref)" "$(printf 'refs/tags/%s\ttag\t%s' "$TAG" "$T1")"
  ok "repos/$REPO/git/tags/$T1" "$(printf 'commit\t%s' "$1")"
}

passed=0; failed=0
# expect <exit status> <description> -- <release-tag.sh arguments>
expect() {
  local want="$1" what="$2" got=0 out
  shift 3
  out="$(bash scripts/release-tag.sh "$@" 2>&1)" || got=$?
  if [[ "$got" -eq "$want" ]]; then
    passed=$((passed + 1)); echo "  PASS  $what"
  else
    failed=$((failed + 1)); echo "  FAIL  $what: exit $got, expected $want"; printf '%s\n' "$out" | sed 's/^/        /'
  fi
}
# expect_output <text> <description> -- <arguments>: exit 0 and stdout equal to <text>.
expect_output() {
  local want="$1" what="$2" out rc=0
  shift 3
  out="$(bash scripts/release-tag.sh "$@" 2>/dev/null)" || rc=$?
  if [[ "$rc" -eq 0 && "$out" == "$want" ]]; then
    passed=$((passed + 1)); echo "  PASS  $what"
  else
    failed=$((failed + 1)); echo "  FAIL  $what: exit $rc, output '$out', expected '$want'"
  fi
}

echo "tag absent (HTTP 404 with the JSON error body on stdout, repository readable)"
reset; tag_missing
expect 3 "resolve reports a missing tag" -- resolve "$REPO" "$TAG"
expect 0 "release.yml / pre-publish check allows a missing tag" -- check "$REPO" "$TAG" "$C1" --allow-missing
expect 1 "post-publication check fails when the tag is missing" -- check "$REPO" "$TAG" "$C1" --require
reset; http_error "$(tag_ref)" 404 "Not Found" "$NOT_FOUND" "Not Found (HTTP 404)"
http_error "repos/$REPO" 404 "Not Found" '{"message":"Not Found","status":"404"}' "Not Found (HTTP 404)"
expect 1 "404 without access to the repository is not 'tag absent'" -- check "$REPO" "$TAG" "$C1" --allow-missing
reset; http_error "$(tag_ref)" 404 "Not Found" "$NOT_FOUND" "Not Found (HTTP 404)"; network_error "repos/$REPO"
expect 1 "404, then the repository check fails on the network" -- check "$REPO" "$TAG" "$C1" --allow-missing
reset; http_error "$(tag_ref)" 404 "Not Found" "$NOT_FOUND" "Not Found (HTTP 404)"; ok "repos/$REPO" "someone/else"
expect 1 "404, repository lookup names another repository" -- check "$REPO" "$TAG" "$C1" --allow-missing

echo "lightweight tag"
reset; lightweight "$C1"
expect_output "$C1" "resolve prints the commit" -- resolve "$REPO" "$TAG"
expect 0 "tag at the expected commit (pre-publish)" -- check "$REPO" "$TAG" "$C1" --allow-missing
expect 0 "tag at the expected commit (post-publication)" -- check "$REPO" "$TAG" "$C1" --require
reset; lightweight "$C2"
expect 1 "tag at another commit (pre-publish)" -- check "$REPO" "$TAG" "$C1" --allow-missing
expect 1 "tag at another commit (post-publication)" -- check "$REPO" "$TAG" "$C1" --require

echo "annotated tag"
reset; annotated "$C1"
expect_output "$C1" "resolve dereferences the tag object" -- resolve "$REPO" "$TAG"
expect 0 "annotated tag at the expected commit" -- check "$REPO" "$TAG" "$C1" --require
expect 1 "the tag object's own id is not accepted as the commit" -- check "$REPO" "$TAG" "$T1" --require
reset; annotated "$C2"
expect 1 "annotated tag at another commit" -- check "$REPO" "$TAG" "$C1" --allow-missing
reset; ok "$(tag_ref)" "$(printf 'refs/tags/%s\ttag\t%s' "$TAG" "$T2")"
ok "repos/$REPO/git/tags/$T2" "$(printf 'tag\t%s' "$T1")"; ok "repos/$REPO/git/tags/$T1" "$(printf 'commit\t%s' "$C1")"
expect 0 "tag of a tag is followed to the commit" -- check "$REPO" "$TAG" "$C1" --require
reset; ok "$(tag_ref)" "$(printf 'refs/tags/%s\ttag\t%s' "$TAG" "$T1")"; ok "repos/$REPO/git/tags/$T1" "$(printf 'tree\t%s' "$C1")"
expect 1 "tag pointing at a tree is rejected" -- check "$REPO" "$TAG" "$C1" --require
reset; ok "$(tag_ref)" "$(printf 'refs/tags/%s\ttag\t%s' "$TAG" "$T1")"
http_error "repos/$REPO/git/tags/$T1" 500 "Internal Server Error" '{"message":"Server Error"}' "Server Error (HTTP 500)"
expect 1 "error while dereferencing the tag object" -- check "$REPO" "$TAG" "$C1" --allow-missing
reset; ok "$(tag_ref)" "$(printf 'refs/tags/%s\ttag\t%s' "$TAG" "$T1")"; ok "repos/$REPO/git/tags/$T1" "$(printf 'tag\t%s' "$T1")"
expect 1 "a tag object that points at itself does not loop forever" -- check "$REPO" "$TAG" "$C1" --allow-missing

echo "API and network failures (each must fail in both modes)"
for status in "401 Unauthorized:Bad credentials" "403 Forbidden:API rate limit exceeded" \
  "429 Too Many Requests:rate limited" "500 Internal Server Error:Server Error" "502 Bad Gateway:Bad Gateway"; do
  code="${status%% *}"; rest="${status#* }"; reason="${rest%%:*}"; message="${rest#*:}"
  reset; http_error "$(tag_ref)" "$code" "$reason" "{\"message\":\"$message\"}" "$message (HTTP $code)"; repo_ok
  expect 1 "HTTP $code, pre-publish check" -- check "$REPO" "$TAG" "$C1" --allow-missing
  expect 1 "HTTP $code, post-publication check" -- check "$REPO" "$TAG" "$C1" --require
done
reset; network_error "$(tag_ref)"; repo_ok
expect 1 "network failure (no HTTP response)" -- check "$REPO" "$TAG" "$C1" --allow-missing
expect 1 "network failure, post-publication check" -- check "$REPO" "$TAG" "$C1" --require

echo "malformed responses"
reset; printf 'HTTP/2.0 200 OK\r\nContent-Type: application/json\r\n\r\n' >"$FAKE_GH_DIR/$(key "$(tag_ref)").out"
echo 'failed to parse JSON: invalid character' >"$FAKE_GH_DIR/$(key "$(tag_ref)").err"; echo 1 >"$FAKE_GH_DIR/$(key "$(tag_ref)").rc"
expect 1 "HTTP 200 with invalid JSON (gh's --jq fails)" -- check "$REPO" "$TAG" "$C1" --allow-missing
reset; ok "$(tag_ref)" "$(printf 'refs/tags/%s\tcommit\t%s' "$TAG" "not-a-sha")"
expect 1 "invalid object id" -- check "$REPO" "$TAG" "$C1" --allow-missing
C3="abcdef0123456789abcdef0123456789abcdef01"
reset; ok "$(tag_ref)" "$(printf 'refs/tags/%s\tcommit\t%s' "$TAG" "${C3^^}")"
expect 1 "object id in the wrong form (upper case)" -- check "$REPO" "$TAG" "$C3" --allow-missing
reset; ok "$(tag_ref)" "$(printf 'refs/tags/v9.9.9\tcommit\t%s' "$C1")"
expect 1 "response for another reference" -- check "$REPO" "$TAG" "$C1" --allow-missing
reset; ok "$(tag_ref)" ""
expect 1 "empty successful response" -- check "$REPO" "$TAG" "$C1" --allow-missing
reset; ok "$(tag_ref)" "$NOT_FOUND"
expect 1 "JSON error text in a 200 response is not a SHA" -- check "$REPO" "$TAG" "$C1" --allow-missing
reset; k="$(key "$(tag_ref)")"; printf 'HTTP/2.0 404 Not Found\r\n\r\n%s\n' "$NOT_FOUND" >"$FAKE_GH_DIR/$k.out"; echo 0 >"$FAKE_GH_DIR/$k.rc"; repo_ok
expect 1 "inconsistent response (HTTP 404 but exit 0)" -- check "$REPO" "$TAG" "$C1" --allow-missing

echo "arguments"
reset
expect 1 "expected commit must be a full SHA" -- check "$REPO" "$TAG" "main" --allow-missing
expect 1 "tag must look like a release tag" -- check "$REPO" "latest" "$C1" --allow-missing
expect 2 "unknown mode is a usage error" -- check "$REPO" "$TAG" "$C1" --maybe
expect 2 "unknown command is a usage error" -- frobnicate

echo "release existence (draft job)"
reset; echo 1 >"$FAKE_GH_DIR/release-view-$TAG.rc"; echo 'release not found' >"$FAKE_GH_DIR/release-view-$TAG.err"
expect 0 "no release yet" -- release-absent "$REPO" "$TAG"
reset; echo 0 >"$FAKE_GH_DIR/release-view-$TAG.rc"
expect 1 "a release (or draft) already exists" -- release-absent "$REPO" "$TAG"
reset; echo 1 >"$FAKE_GH_DIR/release-view-$TAG.rc"; echo 'HTTP 401: Bad credentials (https://api.github.com/graphql)' >"$FAKE_GH_DIR/release-view-$TAG.err"
expect 1 "authentication failure is not 'no release'" -- release-absent "$REPO" "$TAG"
reset; echo 1 >"$FAKE_GH_DIR/release-view-$TAG.rc"; echo 'error connecting to api.github.com' >"$FAKE_GH_DIR/release-view-$TAG.err"
expect 1 "network failure is not 'no release'" -- release-absent "$REPO" "$TAG"

echo "commit on main (release-sign.yml gate, release.yml prepare)"
cmp_path() { echo "repos/$REPO/compare/$1...main"; }
reset; ok "$(cmp_path "$C1")" "$(printf 'ahead\t%s' "$C1")"
expect 0 "main is ahead of the commit (commit is an ancestor of main)" -- on-main "$REPO" "$C1"
reset; ok "$(cmp_path "$C1")" "$(printf 'identical\t%s' "$C1")"
expect 0 "the commit is main's head" -- on-main "$REPO" "$C1"
reset; ok "$(cmp_path "$C1")" "$(printf 'behind\t%s' "$C2")"
expect 1 "the commit is ahead of main (unmerged branch commit)" -- on-main "$REPO" "$C1"
reset; ok "$(cmp_path "$C1")" "$(printf 'diverged\t%s' "$C2")"
expect 1 "the commit has diverged from main" -- on-main "$REPO" "$C1"
reset; ok "$(cmp_path "$C1")" "$(printf 'ahead\t%s' "$C2")"
expect 1 "'ahead' with another merge base is not trusted" -- on-main "$REPO" "$C1"
reset; ok "$(cmp_path "$C1")" "$(printf 'weird\t%s' "$C1")"
expect 1 "unknown comparison status" -- on-main "$REPO" "$C1"
reset; ok "$(cmp_path "$C1")" ""
expect 1 "empty comparison response" -- on-main "$REPO" "$C1"
reset; http_error "$(cmp_path "$C1")" 404 "Not Found" '{"message":"Not Found","status":"404"}' "Not Found (HTTP 404)"
expect 1 "unknown commit (HTTP 404) is not 'on main'" -- on-main "$REPO" "$C1"
reset; http_error "$(cmp_path "$C1")" 500 "Internal Server Error" '{"message":"Server Error"}' "Server Error (HTTP 500)"
expect 1 "server error during the comparison" -- on-main "$REPO" "$C1"
reset; network_error "$(cmp_path "$C1")"
expect 1 "network failure during the comparison" -- on-main "$REPO" "$C1"
reset
expect 1 "commit must be a full SHA" -- on-main "$REPO" "main"
expect 1 "repository must look like owner/name" -- on-main "not a repo" "$C1"
expect 2 "missing argument is a usage error" -- on-main "$REPO"

echo "required CI results of the tagged commit (ci-passed)"
ci_runs() { echo "repos/$REPO/actions/workflows/ci.yml/runs?head_sha=$1&event=push&branch=main&per_page=100"; }
ci_jobs() { echo "repos/$REPO/actions/runs/$1/jobs?filter=latest&per_page=100"; }
REQUIRED=("fmt + clippy" "test (ubuntu-24.04)" "test (windows-latest)" "test (macos-latest)" "headless CLI smoke (Linux)" "release scripts (Linux CLI archive)" "MSRV (1.92) build" "cargo-deny")
# jobs_out [name=conclusion overrides...] [+extra name] [-omitted name]
jobs_out() {
  local n c out="" o skip
  for n in "${REQUIRED[@]}"; do
    c=success; skip=0
    for o in "$@"; do
      [[ "$o" == "-$n" ]] && skip=1
      [[ "$o" == "$n="* ]] && c="${o#*=}"
    done
    [[ $skip -eq 1 ]] || out+="$(printf '%s\t%s' "$n" "$c")"$'\n'
  done
  for o in "$@"; do [[ "$o" == +* ]] && out+="${o#+}"$'\n'; done
  printf '%s' "$out"
}
reset; ok "$(ci_runs "$C1")" "4711"; ok "$(ci_jobs 4711)" "$(jobs_out "$(printf '+coverage (informational)\tfailure')")"
grep -q 'coverage (informational)' "$FAKE_GH_DIR/$(key "$(ci_jobs 4711)").out" || { failed=$((failed + 1)); echo "  FAIL  test setup: optional job missing"; }
expect 0 "all 8 required jobs green (an optional job may fail)" -- ci-passed "$REPO" "$C1"
reset; ok "$(ci_runs "$C1")" "none"
expect 1 "no successful CI push run on main for the commit" -- ci-passed "$REPO" "$C1"
reset; ok "$(ci_runs "$C1")" ""
expect 1 "empty run list" -- ci-passed "$REPO" "$C1"
reset; ok "$(ci_runs "$C1")" "4711"; ok "$(ci_jobs 4711)" "$(jobs_out "-cargo-deny")"
expect 1 "a required job is missing from the run" -- ci-passed "$REPO" "$C1"
reset; ok "$(ci_runs "$C1")" "4711"; ok "$(ci_jobs 4711)" "$(jobs_out "test (macos-latest)=failure")"
expect 1 "a required job failed" -- ci-passed "$REPO" "$C1"
reset; ok "$(ci_runs "$C1")" "4711"; ok "$(ci_jobs 4711)" "$(jobs_out "cargo-deny=skipped")"
expect 1 "a skipped required job is not a success" -- ci-passed "$REPO" "$C1"
reset; ok "$(ci_runs "$C1")" "4711"; ok "$(ci_jobs 4711)" "$(jobs_out "MSRV (1.92) build=none")"
expect 1 "a required job still running (no conclusion)" -- ci-passed "$REPO" "$C1"
reset; ok "$(ci_runs "$C1")" "4711"; ok "$(ci_jobs 4711)" "$(jobs_out "$(printf '+fmt + clippy\tfailure')")"
expect 1 "a duplicated job name is not trusted" -- ci-passed "$REPO" "$C1"
reset; ok "$(ci_runs "$C1")" "4711"; ok "$(ci_jobs 4711)" "$(jobs_out "-fmt + clippy" "$(printf '+fmt + clippy (old)\tsuccess')")"
expect 1 "a similarly named job does not count" -- ci-passed "$REPO" "$C1"
reset; http_error "$(ci_runs "$C1")" 403 "Forbidden" '{"message":"Resource not accessible by integration"}' "Resource not accessible by integration (HTTP 403)"
expect 1 "no permission to read the CI runs" -- ci-passed "$REPO" "$C1"
reset; ok "$(ci_runs "$C1")" "4711"; network_error "$(ci_jobs 4711)"
expect 1 "network failure while reading the jobs" -- ci-passed "$REPO" "$C1"
reset
expect 1 "ci-passed: commit must be a full SHA" -- ci-passed "$REPO" "main"
expect 2 "ci-passed: missing argument is a usage error" -- ci-passed "$REPO"

echo "final tag at the validated candidate's commit (rc-validated)"
FT="v0.2.1"
rc_refs() { echo "repos/$REPO/git/matching-refs/tags/$FT-rc."; }
rel_runs() { echo "repos/$REPO/actions/workflows/release.yml/runs?head_sha=$1&event=push&per_page=100"; }
tag_at() { ok "repos/$REPO/git/ref/tags/$1" "$(printf 'refs/tags/%s\tcommit\t%s' "$1" "$2")"; }
reset; ok "$(rc_refs)" "refs/tags/$FT-rc.1"; tag_at "$FT-rc.1" "$C1"; ok "$(rel_runs "$C1")" "$FT-rc.1"
expect 0 "rc.1 at the same commit with a successful Release run" -- rc-validated "$REPO" "$FT" "$C1"
reset; ok "$(rc_refs)" "$(printf 'refs/tags/%s\nrefs/tags/%s' "$FT-rc.1" "$FT-rc.2")"; tag_at "$FT-rc.1" "$C2"; tag_at "$FT-rc.2" "$C1"; ok "$(rel_runs "$C1")" "$FT-rc.2"
expect 0 "the later candidate rc.2 is at the commit" -- rc-validated "$REPO" "$FT" "$C1"
reset; ok "$(rc_refs)" "refs/tags/$FT-rc.1"; ok "repos/$REPO/git/ref/tags/$FT-rc.1" "$(printf 'refs/tags/%s\ttag\t%s' "$FT-rc.1" "$T1")"
ok "repos/$REPO/git/tags/$T1" "$(printf 'commit\t%s' "$C1")"; ok "$(rel_runs "$C1")" "$FT-rc.1"
expect 0 "annotated candidate tag is followed to its commit" -- rc-validated "$REPO" "$FT" "$C1"
reset; ok "$(rc_refs)" "refs/tags/$FT-rc.1"; tag_at "$FT-rc.1" "$C2"
expect 1 "the only candidate is at another commit" -- rc-validated "$REPO" "$FT" "$C1"
reset; ok "$(rc_refs)" ""
expect 1 "no candidate tag at all" -- rc-validated "$REPO" "$FT" "$C1"
reset; ok "$(rc_refs)" "refs/tags/$FT-rc.1x"
expect 1 "a tag that only looks like a candidate is ignored" -- rc-validated "$REPO" "$FT" "$C1"
reset; ok "$(rc_refs)" "$(printf 'refs/tags/%s\nrefs/tags/%s' "$FT-rc.1" "$FT-rc.2")"; tag_at "$FT-rc.1" "$C1"; tag_at "$FT-rc.2" "$C2"; ok "$(rel_runs "$C1")" "$FT-rc.2"
expect 1 "a successful run of another candidate does not count" -- rc-validated "$REPO" "$FT" "$C1"
reset; ok "$(rc_refs)" "refs/tags/$FT-rc.1"; tag_at "$FT-rc.1" "$C1"; ok "$(rel_runs "$C1")" ""
expect 1 "candidate at the commit but its Release run did not succeed" -- rc-validated "$REPO" "$FT" "$C1"
reset; http_error "$(rc_refs)" 500 "Internal Server Error" '{"message":"Server Error"}' "Server Error (HTTP 500)"
expect 1 "server error while listing candidate tags" -- rc-validated "$REPO" "$FT" "$C1"
reset; ok "$(rc_refs)" "refs/tags/$FT-rc.1"; tag_at "$FT-rc.1" "$C1"; network_error "$(rel_runs "$C1")"
expect 1 "network failure while reading Release runs" -- rc-validated "$REPO" "$FT" "$C1"
reset
expect 1 "a candidate tag is not a final tag" -- rc-validated "$REPO" "$FT-rc.1" "$C1"
expect 1 "rc-validated: commit must be a full SHA" -- rc-validated "$REPO" "$FT" "main"
expect 2 "rc-validated: missing argument is a usage error" -- rc-validated "$REPO" "$FT"

echo
echo "release-tag tests: $passed passed, $failed failed"
[[ "$failed" -eq 0 ]]
