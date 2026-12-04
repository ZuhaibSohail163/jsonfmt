#!/usr/bin/env bash
# Regression tests for scripts/release-tag.sh, run by the CI job "release scripts".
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
      repos/*) key="$(printf '%s' "$a" | tr '/' '_')" ;;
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
key() { printf '%s' "$1" | tr '/' '_'; }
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

echo
echo "release-tag tests: $passed passed, $failed failed"
[[ "$failed" -eq 0 ]]
