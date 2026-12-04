#!/usr/bin/env bash
# Tag and release checks for the release workflows (release.yml, publish-release.yml).
#
#   release-tag.sh resolve <owner/repo> <tag>
#       Prints the commit SHA the tag points at (annotated tags are dereferenced) and
#       exits 0; exits 3 if the tag does not exist.
#   release-tag.sh check <owner/repo> <tag> <commit-sha> --allow-missing|--require
#       Exits 0 if the tag points at <commit-sha>, or (with --allow-missing) does not
#       exist; exits 1 otherwise.
#   release-tag.sh release-absent <owner/repo> <tag>
#       Exits 0 if no release (draft or published) exists for <tag>; exits 1 if one
#       exists or the check itself failed.
#
# Every lookup failure is a failure: only an HTTP 404 for the tag, with the repository
# itself confirmed readable, counts as "no such tag", and only gh's own "release not
# found" counts as "no such release". Authentication, permission, rate-limit, server and
# network errors, and malformed responses all exit 1. (`gh api` prints the JSON error body
# of a failed request to stdout and skips --jq, so its output must never be trusted
# without the HTTP status; this script reads the status line from --include.)
#
# GH names the gh executable (tests substitute a fake one). Usage errors exit 2.
set -euo pipefail

GH="${GH:-gh}"
SHA_RE='^[0-9a-f]{40}$'
TAG_RE='^v[0-9]+\.[0-9]+\.[0-9]+(-rc\.[1-9][0-9]*)?$'
REPO_RE='^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$'
MAX_TAG_DEPTH=5

ERRF="$(mktemp)"
trap 'rm -f "$ERRF"' EXIT

die() {
  echo "release-tag: $*" >&2
  if [[ "${GITHUB_ACTIONS:-}" == "true" ]]; then echo "::error::$*"; fi
  exit 1
}
usage() { echo "usage: release-tag.sh resolve|check|release-absent … (see the header)" >&2; exit 2; }

# api <path> <jq filter>: runs `gh api --include`; sets API_RC, API_STATUS (empty when
# no HTTP response arrived) and API_BODY (the filtered output on success, the raw error
# body otherwise).
api() {
  local out
  API_RC=0
  out="$("$GH" api --include "$1" --jq "$2" 2>"$ERRF")" || API_RC=$?
  out="${out//$'\r'/}"
  API_STATUS="$(printf '%s\n' "$out" | sed -n '1s#^HTTP/[0-9.]* \([0-9][0-9][0-9]\)\( .*\)\{0,1\}$#\1#p')"
  API_BODY="$(printf '%s\n' "$out" | sed '1,/^$/d')"
}

api_ok() { [[ "$API_RC" -eq 0 && "$API_STATUS" == "200" ]]; }

# fail_api <what>: exits 1 with a message describing the failed request.
fail_api() {
  local detail
  detail="$(tr '\n' ' ' <"$ERRF" | cut -c1-200)"
  case "$API_STATUS" in
    "") die "$1: no HTTP response (network failure?) ${detail}" ;;
    200) die "$1: unusable response (exit $API_RC) ${detail}" ;;
    401) die "$1: HTTP 401, authentication failed" ;;
    403) die "$1: HTTP 403, forbidden or rate limited ${detail}" ;;
    429) die "$1: HTTP 429, rate limited" ;;
    5[0-9][0-9]) die "$1: HTTP $API_STATUS, GitHub server error" ;;
    *) die "$1: HTTP $API_STATUS ${detail}" ;;
  esac
}

lower() { printf '%s' "$1" | tr 'A-Z' 'a-z'; }

check_args() {
  [[ "$1" =~ $REPO_RE ]] || die "invalid repository '$1'"
  [[ "$2" =~ $TAG_RE ]] || die "invalid tag '$2' (expected vX.Y.Z or vX.Y.Z-rc.N)"
}

# resolve <repo> <tag>: sets RESOLVED_SHA and returns 0, or returns 3 if the tag does
# not exist; any failure exits 1. Runs in the caller's shell (no subshell), so its
# error annotations reach the workflow log.
resolve() {
  local repo="$1" tag="$2" ref type sha depth
  RESOLVED_SHA=""
  check_args "$repo" "$tag"
  api "repos/$repo/git/ref/tags/$tag" '[.ref, .object.type, .object.sha] | @tsv'
  if [[ "$API_STATUS" == "404" && "$API_RC" -ne 0 ]]; then
    # GitHub also answers 404 for a repository the token cannot read: confirm access.
    api "repos/$repo" '.full_name'
    api_ok || fail_api "repository $repo (needed to confirm that tag $tag is absent)"
    [[ "$(lower "$API_BODY")" == "$(lower "$repo")" ]] \
      || die "repository lookup returned '$API_BODY', expected '$repo'"
    return 3
  fi
  api_ok || fail_api "tag $tag"
  IFS=$'\t' read -r ref type sha <<<"$API_BODY" || true
  [[ "$ref" == "refs/tags/$tag" ]] || die "tag $tag: unexpected reference '$ref' in the response"
  for ((depth = 0; depth < MAX_TAG_DEPTH; depth++)); do
    [[ "$sha" =~ $SHA_RE ]] || die "tag $tag: invalid object id '$sha'"
    case "$type" in
      commit) RESOLVED_SHA="$sha"; return 0 ;;
      tag)
        # Annotated tag: follow the tag object to what it points at.
        api "repos/$repo/git/tags/$sha" '[.object.type, .object.sha] | @tsv'
        api_ok || fail_api "tag object $sha of $tag"
        IFS=$'\t' read -r type sha <<<"$API_BODY" || true
        ;;
      *) die "tag $tag points at a '$type', not at a commit" ;;
    esac
  done
  die "tag $tag: more than $MAX_TAG_DEPTH nested tag objects"
}

check() {
  local repo="$1" tag="$2" expected="$3" mode="$4" rc=0
  [[ "$mode" == "--allow-missing" || "$mode" == "--require" ]] || usage
  [[ "$expected" =~ $SHA_RE ]] || die "expected commit '$expected' is not a full commit SHA"
  resolve "$repo" "$tag" || rc=$?
  case "$rc" in
    0)
      [[ "$RESOLVED_SHA" == "$expected" ]] \
        || die "tag $tag points at $RESOLVED_SHA, not at the expected commit $expected"
      echo "tag $tag points at the expected commit $expected"
      ;;
    3)
      [[ "$mode" == "--allow-missing" ]] || die "tag $tag does not exist"
      echo "tag $tag does not exist yet"
      ;;
    *) die "tag $tag: unexpected lookup result $rc" ;;
  esac
}

release_absent() {
  local repo="$1" tag="$2" err rc=0
  check_args "$repo" "$tag"
  err="$("$GH" release view "$tag" --repo "$repo" --json tagName 2>&1 >/dev/null)" || rc=$?
  err="${err//$'\r'/}"
  if [[ "$rc" -eq 0 ]]; then
    die "a release $tag already exists; delete the old draft first if it should be replaced"
  fi
  if printf '%s\n' "$err" | grep -qx 'release not found'; then
    echo "no release $tag exists yet"
    return 0
  fi
  die "could not check whether a release $tag exists: $(printf '%s' "$err" | tr '\n' ' ' | cut -c1-200)"
}

cmd="${1:-}"
[[ $# -ge 1 ]] && shift
case "$cmd" in
  resolve)
    [[ $# -eq 2 ]] || usage
    rc=0
    resolve "$@" || rc=$?
    [[ "$rc" -eq 0 ]] || exit "$rc"
    printf '%s\n' "$RESOLVED_SHA"
    ;;
  check) [[ $# -eq 4 ]] || usage; check "$@" ;;
  release-absent) [[ $# -eq 2 ]] || usage; release_absent "$@" ;;
  *) usage ;;
esac
