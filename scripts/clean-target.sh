#!/usr/bin/env bash
# Local build-storage maintenance for this repository's target/ folder (docs/DEVELOPMENT.md,
# "Build storage and cleanup"). Same options and behaviour as scripts/clean-target.ps1, which is
# the variant to use on Windows. It only ever touches the local workstation: GitHub-hosted runners
# start empty for every job, and publishing a release never cleans this machine.
#
# Usage: bash scripts/clean-target.sh [options]
#   (no option)             report only: size per category, free space, warning (read-only)
#   --summary               one line: total size of target/ and the warning, if any (read-only)
#   --clean <list>          remove these categories (comma-separated):
#                             debug        target/debug (everyday builds and tests)
#                             incremental  only the incremental caches inside the known folders
#                             gate         target/full-check, target/full-check-msrv (check --full)
#                             coverage     target/llvm-cov-target (cargo llvm-cov; reports that
#                                          were written outside target/ are never touched)
#                             release      target/release, target/packager
#                             cross        target/<target-triple>/ (cross-target builds)
#                             oneoff       target/msrv, target/docs-check, target/doc, target/tmp
#                             all          every category above
#   --unknown <name>        also remove target/<name>, a folder of none of the categories, after
#                           checking that it is Cargo output (CACHEDIR.TAG or a .fingerprint
#                           folder). Repeatable. Unknown folders are otherwise only reported.
#   --post-release <tag>    after a release has been published: verify it (below), then remove
#                           debug, gate, coverage, release, cross and oneoff
#   --repo <owner/name>     GitHub repository for --post-release (default: from `origin`)
#   --dry-run               run every check and show what would be removed; remove nothing
#   --yes                   do not ask for confirmation (required without a terminal)
#   --warn-gib <n>          warning threshold in GiB (default 30, or JSONFMT_TARGET_WARN_GIB)
#
# The threshold only produces a warning: nothing is ever deleted because of it.
#
# Safety: only folders on the allowlist above (or named with --unknown and recognised as Cargo
# output) directly inside <repo>/target are removed; files in target/ itself, links and anything
# outside target/ never are. A candidate that is a symbolic link or junction, or contains one at
# any depth, or resolves outside target/, is refused. Before removing anything the script takes
# its own lock (target/.clean-target.lock), refuses while a build tool runs (cargo, rustc,
# clippy-driver, rustdoc, cargo-llvm-cov, cargo-packager, makensis; override the list with
# CLEAN_TARGET_PROCESS_NAMES), and refuses while a Cargo lock file inside the candidate is held
# (flock or perl; not possible under Git Bash on Windows). Each folder is then renamed into
# target/.clean-target-trash/ and deleted from there; a folder that could not be deleted stays in
# the trash and is removed by the next cleaning run. These checks narrow, but on Linux and macOS
# cannot close, the window in which a build could start: clean only while no build, test,
# coverage, packaging or release step is running (docs/DEVELOPMENT.md).
#
# --post-release <tag> removes nothing unless ALL of these pass (the checks publish-release.yml
# runs before publishing, now against the published release):
#   publication  GitHub reports <tag> as a published release (not a draft) of that tag, built
#                from a full commit SHA, and release-tag.sh check confirms the tag points at it;
#   verifier     this checkout's release verifier and public key are those of the released
#                commit (otherwise the expected asset set could differ from the release's);
#   assets       every asset is downloaded to a temporary folder and verify-release-assets.sh
#                --complete passes: the exact asset set of the supported targets, SHA256SUMS,
#                manifest.json, archive contents (where this host has the tools; the rest is
#                listed as not inspected);
#   signature    SHA256SUMS.sig verifies with the committed release public key;
#   provenance   gh attestation verify succeeds for every package listed in SHA256SUMS.
#
# Exit status: 0 done (or nothing to do), 1 a check or a removal failed, 2 usage error or no
# confirmation, 3 refused because a build or another cleanup appears to be running.
# Bash 3.2 compatible (macOS): no mapfile, and no `set -u` (empty arrays would be "unbound").
set -o pipefail
export LC_ALL=C

GH="${GH:-gh}"
GIT="${GIT:-git}"
repo="$(cd "$(dirname "$0")/.." && pwd -P)" || exit 1
target="$repo/target"
lockdir="$target/.clean-target.lock"
trash="$target/.clean-target-trash"
categories_all=(debug incremental gate coverage release cross oneoff)
post_release_categories=(debug gate coverage release cross oneoff)
process_names="${CLEAN_TARGET_PROCESS_NAMES:-cargo rustc clippy-driver rustdoc cargo-llvm-cov cargo-packager makensis}"

usage() { echo "usage: clean-target.sh [--summary] [--clean <list>] [--unknown <name>]... [--post-release <tag> [--repo <owner/name>]] [--dry-run] [--yes] [--warn-gib <n>]" >&2; exit 2; }
err() { echo "clean-target: $*" >&2; }

# ---- arguments ----------------------------------------------------------------------------
clean=(); unknown=(); post_release=""; gh_repo=""; dry_run=0; yes=0; summary=0; verify_only=""
warn_gib="${JSONFMT_TARGET_WARN_GIB:-30}"
while [[ $# -gt 0 ]]; do
  case "$1" in
    --clean) [[ $# -ge 2 ]] || usage; IFS=',' read -r -a parts <<<"$2"; clean+=("${parts[@]}"); shift 2 ;;
    --unknown) [[ $# -ge 2 ]] || usage; unknown+=("$2"); shift 2 ;;
    --post-release) [[ $# -ge 2 ]] || usage; post_release="$2"; shift 2 ;;
    --repo) [[ $# -ge 2 ]] || usage; gh_repo="$2"; shift 2 ;;
    --dry-run) dry_run=1; shift ;;
    --yes) yes=1; shift ;;
    --summary) summary=1; shift ;;
    --warn-gib) [[ $# -ge 2 ]] || usage; warn_gib="$2"; shift 2 ;;
    # Used by clean-target.ps1, so that both variants share one release verification.
    --verify-release) [[ $# -ge 2 ]] || usage; verify_only="$2"; shift 2 ;;
    *) usage ;;
  esac
done
[[ "$warn_gib" =~ ^[0-9]+([.][0-9]+)?$ ]] && awk -v w="$warn_gib" 'BEGIN { exit !(w > 0) }' \
  || { err "--warn-gib must be a positive number, not '$warn_gib'"; exit 2; }
for c in "${clean[@]}"; do
  case "$c" in debug|incremental|gate|coverage|release|cross|oneoff) ;; all) clean+=("${categories_all[@]}") ;;
    *) err "unknown category '$c' (debug, incremental, gate, coverage, release, cross, oneoff, all)"; exit 2 ;;
  esac
done
for u in "${unknown[@]}"; do
  [[ "$u" =~ ^[A-Za-z0-9][A-Za-z0-9._-]*$ && "$u" != *..* ]] \
    || { err "--unknown takes one folder name directly inside target/, not '$u'"; exit 2; }
done
if [[ -n "$post_release" && ${#clean[@]} -gt 0 ]]; then err "--post-release chooses its own categories; do not combine it with --clean"; exit 2; fi
if [[ $summary -eq 1 && ( ${#clean[@]} -gt 0 || ${#unknown[@]} -gt 0 || -n "$post_release" ) ]]; then err "--summary is read-only; do not combine it with cleaning options"; exit 2; fi

# ---- sizes and free space -----------------------------------------------------------------
is_windows_bash() { case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) return 0 ;; esac; return 1; }
logical_bytes() { # every file's size; a file with several hard links counts once per name
  if find "$1" -maxdepth 0 -printf '' >/dev/null 2>&1; then
    find "$1" -type f -printf '%s\n' 2>/dev/null | awk '{ s += $1 } END { printf "%.0f\n", s }'
  else
    find "$1" -type f -exec stat -f %z {} + 2>/dev/null | awk '{ s += $1 } END { printf "%.0f\n", s }'
  fi
}
allocated_bytes() { # allocated blocks (du); hard links within one call count once
  du -sk "$@" 2>/dev/null | awk '{ s += $1 } END { printf "%.0f\n", s * 1024 }'
}
free_bytes() { df -Pk "$target" 2>/dev/null | awk 'NR == 2 { printf "%.0f\n", $4 * 1024 }'; }
gib() { awk -v b="$1" 'BEGIN { printf "%.2f", b / 1073741824 }'; }

# ---- classification -----------------------------------------------------------------------
is_link() { [[ -L "$1" ]]; } # symbolic links; Git Bash also reports Windows junctions here
category_of() { # <name> -> category, "unknown", "link", "internal" or "" (not a folder)
  local n="$1" p="$target/$1"
  if is_link "$p"; then echo link; return; fi
  [[ -d "$p" ]] || { echo ""; return; }
  case "$n" in
    .clean-target-trash) echo trash ;;
    .clean-target.lock) echo internal ;;
    debug) echo debug ;;
    full-check|full-check-msrv) echo gate ;;
    llvm-cov-target) echo coverage ;;
    release|packager) echo release ;;
    msrv|docs-check|doc|tmp) echo oneoff ;;
    *)
      if [[ "$n" =~ ^[a-z0-9_]+-[a-z0-9_]+-[a-z0-9_]+(-[a-z0-9_]+)?$ ]] && { [[ -d "$p/debug" ]] || [[ -d "$p/release" ]]; }; then
        echo cross
      else echo unknown; fi ;;
  esac
}
top_entries() { # folders and links directly inside target/, sorted
  [[ -d "$target" ]] || return 0
  local e
  for e in "$target"/* "$target"/.[!.]*; do
    if [[ -L "$e" || -d "$e" ]]; then echo "${e##*/}"; fi
  done | sort
}
incremental_dirs() { # target-relative incremental caches inside folders of known categories
  local n c d
  while read -r n; do
    c="$(category_of "$n")"
    case "$c" in debug|gate|coverage|release|cross|oneoff) ;; *) continue ;; esac
    for d in "$target/$n/incremental" "$target/$n"/*/incremental; do
      [[ -d "$d" && ! -L "$d" && ! -L "$(dirname "$d")" ]] && echo "${d#"$target"/}"
    done
  done < <(top_entries)
}
looks_like_cargo_output() {
  [[ -f "$1/CACHEDIR.TAG" ]] || [[ -n "$(find "$1" -mindepth 1 -maxdepth 3 -type d -name .fingerprint -print -quit 2>/dev/null)" ]]
}

# ---- safety checks ------------------------------------------------------------------------
inside_target() { # <relative path>: resolves to a folder strictly inside target/
  local real troot
  troot="$(cd "$target" && pwd -P)" || return 1
  real="$(cd "$target/$1" 2>/dev/null && pwd -P)" || return 1
  [[ "$real" == "$troot/"* ]]
}
nested_links() { find "$1" -type l -print 2>/dev/null | head -5; }
running_build_tools() { # names of running processes on the list
  local list
  if is_windows_bash; then
    # Windows processes too; the command is the last column and may contain spaces.
    list="$(ps -W 2>/dev/null | awk 'NR > 1' | sed 's#.*[\\/]##; s#\.[Ee][Xx][Ee] *$##')"
  else
    list="$(ps -A -o comm= 2>/dev/null | sed 's#.*/##')"
  fi
  local p found="" lower
  lower="$(tr 'A-Z' 'a-z' <<<"$list")"
  for p in $process_names; do
    grep -qx -- "$(tr 'A-Z' 'a-z' <<<"$p")" <<<"$lower" && found="${found:+$found }$p"
  done
  echo "$found"
}
lock_probe_tool() { if command -v flock >/dev/null 2>&1; then echo flock; elif command -v perl >/dev/null 2>&1; then echo perl; fi; }
lock_is_held() { # <file>: 0 when another process holds an exclusive lock on it
  case "$(lock_probe_tool)" in
    flock) ! flock -n -x "$1" true 2>/dev/null ;;
    perl) ! perl -MFcntl=:flock -e 'open(my $f, "<", $ARGV[0]) or exit 0; flock($f, LOCK_EX | LOCK_NB) or exit 1; exit 0' "$1" ;;
    *) return 1 ;;
  esac
}
held_cargo_locks() { # <absolute folder>: Cargo lock files inside it (or, for incremental, its profile) that are held
  local base="$1"
  [[ "$(basename "$base")" == incremental ]] && base="$(dirname "$base")"
  local f
  while read -r f; do [[ -n "$f" ]] && lock_is_held "$f" && echo "${f#"$target"/}"; done \
    < <(find "$base" -maxdepth 3 -type f \( -name .cargo-lock -o -name .cargo-build-lock -o -name .cargo-artifact-lock \) 2>/dev/null)
}
take_cleanup_lock() {
  mkdir -p "$target" || return 1
  if mkdir "$lockdir" 2>/dev/null; then
    printf 'tool=bash pid=%s host=%s started=%s\n' "$$" "$(hostname 2>/dev/null || echo unknown)" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$lockdir/owner"
    trap 'rm -rf "$lockdir"' EXIT
    return 0
  fi
  local owner pid host
  owner="$(cat "$lockdir/owner" 2>/dev/null || true)"
  pid="$(sed -n 's/.*pid=\([0-9]*\).*/\1/p' <<<"$owner")"; host="$(sed -n 's/.*host=\([^ ]*\).*/\1/p' <<<"$owner")"
  if [[ "$owner" == tool=bash* && -n "$pid" && "$host" == "$(hostname 2>/dev/null || echo unknown)" ]] && ! kill -0 "$pid" 2>/dev/null; then
    echo "  note  removing a stale cleanup lock (process $pid no longer runs)"
    rm -rf "$lockdir" && mkdir "$lockdir" 2>/dev/null || return 1
    printf 'tool=bash pid=%s host=%s started=%s\n' "$$" "$(hostname 2>/dev/null || echo unknown)" "$(date -u +%Y-%m-%dT%H:%M:%SZ)" >"$lockdir/owner"
    trap 'rm -rf "$lockdir"' EXIT
    return 0
  fi
  err "another cleanup appears to be running (target/.clean-target.lock: ${owner:-no owner information}). If none is, remove that folder and try again."
  return 1
}

# ---- release verification (--post-release) ------------------------------------------------
verify_release() { # <tag> [<owner/name>]
  local tag="$1" r="${2:-}"
  [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-rc\.[1-9][0-9]*)?$ ]] || { err "'$tag' is not vX.Y.Z or vX.Y.Z-rc.N"; return 1; }
  if [[ -z "$r" ]]; then
    local url; url="$("$GIT" -C "$repo" remote get-url origin 2>/dev/null)" || { err "no --repo given and no git remote 'origin'"; return 1; }
    r="$(sed -nE 's#^(https://github\.com/|git@github\.com:|ssh://git@github\.com/)([^/]+/[^/]+)$#\2#p' <<<"${url%.git}")"
    [[ -n "$r" ]] || { err "cannot read a GitHub owner/name from origin '$url'; pass --repo"; return 1; }
  fi
  [[ "$r" =~ ^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$ ]] || { err "--repo must be owner/name, not '$r'"; return 1; }
  echo "Verifying the published release $tag of $r (nothing is removed unless every check passes)"

  local info draft name sha
  info="$("$GH" release view "$tag" --repo "$r" --json isDraft,tagName,targetCommitish --jq '[.isDraft, .tagName, .targetCommitish] | @tsv')" \
    || { err "cannot read release $tag of $r (missing, or the GitHub request failed)"; return 1; }
  IFS=$'\t' read -r draft name sha <<<"$info"
  [[ "$draft" == false ]] || { err "release $tag is not published (draft=$draft)"; return 1; }
  [[ "$name" == "$tag" ]] || { err "the release is for tag '$name', not $tag"; return 1; }
  [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || { err "release target '$sha' is not a full commit SHA"; return 1; }
  GH="$GH" bash "$repo/scripts/release-tag.sh" check "$r" "$tag" "$sha" --require >/dev/null \
    || { err "tag $tag does not resolve to the released commit $sha (release-tag.sh check)"; return 1; }
  echo "  ok    publication: $tag is a published release of commit $sha; the tag points at it"

  "$GIT" -C "$repo" cat-file -e "$sha^{commit}" 2>/dev/null \
    || { err "commit $sha is not in this clone; run 'git fetch' first"; return 1; }
  "$GIT" -C "$repo" diff --quiet "$sha" -- scripts/verify-release-assets.sh scripts/release-verify-lib.sh \
    scripts/archive-lib.sh packaging/release-signing/jsonfmt-release-signing.pub.pem \
    || { err "this checkout's release verifier or public key differs from $tag's; run this from a checkout of $tag (or a main where they are unchanged)"; return 1; }
  echo "  ok    verifier: this checkout's verify-release-assets.sh and public key are $tag's"

  local work rc=0
  work="$(mktemp -d)" || return 1
  # shellcheck disable=SC2064 # expand now: the folder is local to this call
  trap "rm -rf '$work'" EXIT # runs before the cleanup lock is taken, so it replaces no other trap
  "$GH" release download "$tag" --repo "$r" --dir "$work/dist" >/dev/null \
    || { err "downloading the assets of $tag failed"; rm -rf "$work"; return 1; }
  local version="${tag#v}" out
  version="${version%%-*}"
  out="$(env -u RELEASE_PUBLIC_KEY_FILE bash "$repo/scripts/verify-release-assets.sh" "$work/dist" "$version" --complete 2>&1)" || rc=$?
  if [[ $rc -ne 0 ]]; then
    err "verify-release-assets.sh --complete failed for $tag:"; grep -E '  FAIL |^Result' <<<"$out" | sed 's/^/    /' >&2
    rm -rf "$work"; return 1
  fi
  grep -q 'PASS  SHA256SUMS verifies' <<<"$out" && grep -q 'PASS  exactly the ' <<<"$out" \
    || { err "the verifier did not confirm the asset set and SHA256SUMS"; rm -rf "$work"; return 1; }
  grep -q 'PASS  SHA256SUMS.sig verifies with the committed release public key' <<<"$out" \
    || { err "the verifier did not confirm the release signature"; rm -rf "$work"; return 1; }
  local nfiles; nfiles="$(wc -l <"$work/dist/SHA256SUMS" | tr -d ' ')"
  echo "  ok    assets: exactly the expected set for this checkout's supported targets; all $nfiles packages match SHA256SUMS and manifest.json ($(grep -c '  PASS ' <<<"$out") checks passed)"
  if grep -q '  SKIP ' <<<"$out"; then
    echo "  note  not inspected on this host (missing tools), integrity still verified above:"
    grep '  SKIP ' <<<"$out" | sed 's/^ *SKIP */          /'
  fi
  echo "  ok    signature: SHA256SUMS.sig verifies with the committed release public key"
  local f n=0
  while read -r f; do
    [[ -n "$f" ]] || continue
    "$GH" attestation verify "$work/dist/$f" --repo "$r" \
      --signer-workflow "$r/.github/workflows/release.yml" \
      --source-ref "refs/tags/$tag" --source-digest "$sha" --deny-self-hosted-runners >/dev/null 2>&1 \
      || { err "no valid build provenance for $f (gh attestation verify)"; rm -rf "$work"; return 1; }
    n=$((n + 1))
  done < <(awk '{ sub(/^\*/, "", $2); print $2 }' "$work/dist/SHA256SUMS")
  [[ $n -gt 0 && $n -eq $nfiles ]] || { err "provenance checked for $n of $nfiles packages"; rm -rf "$work"; return 1; }
  echo "  ok    provenance: all $n packages have an attestation from release.yml for $tag at $sha"
  rm -rf "$work"; trap - EXIT
  echo "Release $tag verified."
}

if [[ -n "$verify_only" ]]; then verify_release "$verify_only" "$gh_repo"; exit $?; fi

# ---- report -------------------------------------------------------------------------------
warn_if_over() { # <bytes> <measure>
  if awk -v b="$1" -v w="$warn_gib" 'BEGIN { exit !(b > w * 1073741824) }'; then
    echo "WARNING: target/ uses $(gib "$1") GiB ($2), above the $warn_gib GiB warning threshold."
    echo "         Nothing was deleted. See docs/DEVELOPMENT.md \"Build storage and cleanup\" (scripts/clean-target.sh --clean ...)."
  fi
}
if [[ $summary -eq 1 ]]; then
  if [[ ! -d "$target" ]]; then echo "Build storage: no target/ folder"; exit 0; fi
  total="$(allocated_bytes "$target")"
  echo "Build storage: target/ uses $(gib "$total") GiB (allocated; warning threshold $warn_gib GiB); $(gib "$(free_bytes)") GiB free"
  warn_if_over "$total" allocated
  exit 0
fi

report() {
  echo "Build storage in $target"
  if [[ ! -d "$target" ]]; then echo "  (no target/ folder)"; return; fi
  printf '  %-12s %-34s %12s %12s\n' category folder "logical GiB" "alloc. GiB"
  local n c
  while read -r n; do
    c="$(category_of "$n")"
    case "$c" in
      internal) continue ;;
      link) printf '  %-12s %-34s %12s %12s\n' link "target/$n" "-" "-"; echo "               (a link: never followed or removed)" ;;
      "") ;;
      *) printf '  %-12s %-34s %12s %12s\n' "$c" "target/$n" "$(gib "$(logical_bytes "$target/$n")")" "$(gib "$(allocated_bytes "$target/$n")")"
         [[ "$c" == unknown ]] && echo "               (not a known category: reported only; see --unknown)"
         [[ "$c" == trash ]] && echo "               (left by an interrupted or failed cleanup; removed by the next cleaning run)" ;;
    esac
  done < <(top_entries)
  local inc; inc="$(incremental_dirs | tr '\n' ' ')"
  # shellcheck disable=SC2086 # word splitting intended: one path per incremental cache
  [[ -n "$inc" ]] && printf '  %-12s %-34s %12s %12s\n' "(incremental" "caches inside the folders above)" \
    "$(gib "$(for d in $inc; do logical_bytes "$target/$d"; done | awk '{ s += $1 } END { printf "%.0f", s }')")" \
    "$(gib "$(cd "$target" && allocated_bytes $inc)")"
  local total logical
  total="$(allocated_bytes "$target")"; logical="$(logical_bytes "$target")"
  echo "  total: $(gib "$logical") GiB logical (each hard-link name counted), $(gib "$total") GiB allocated (hard links once)"
  echo "  free space on this drive: $(gib "$(free_bytes)") GiB"
  warn_if_over "$total" allocated
}
if [[ ${#clean[@]} -eq 0 && ${#unknown[@]} -eq 0 && -z "$post_release" ]]; then report; exit 0; fi

# ---- plan ---------------------------------------------------------------------------------
if [[ -n "$post_release" ]]; then
  verify_release "$post_release" "$gh_repo" || { err "post-release cleanup NOT performed: the release could not be fully verified"; exit 1; }
  clean=("${post_release_categories[@]}")
fi
[[ -d "$target" ]] || { echo "Nothing to remove: no target/ folder."; exit 0; }
wanted() { local w; for w in "${clean[@]}"; do [[ "$w" == "$1" ]] && return 0; done; return 1; }
plan=()   # "category<TAB>relative path"
while read -r n; do
  c="$(category_of "$n")"
  case "$c" in
    debug|gate|coverage|release|cross|oneoff) wanted "$c" && plan+=("$c"$'\t'"$n") ;;
    trash) plan+=("trash"$'\t'"$n") ;; # always finish an earlier, interrupted cleanup
  esac
done < <(top_entries)
if wanted incremental; then
  while read -r d; do
    covered=0; for p in "${plan[@]}"; do [[ "$d" == "${p#*$'\t'}/"* ]] && covered=1; done
    [[ $covered -eq 0 ]] && plan+=("incremental"$'\t'"$d")
  done < <(incremental_dirs)
fi
for u in "${unknown[@]}"; do
  c="$(category_of "$u")"
  case "$c" in
    unknown) ;;
    "") err "--unknown $u: target/$u does not exist or is not a folder"; exit 2 ;;
    link) err "--unknown $u: target/$u is a link; links are never removed"; exit 2 ;;
    *) err "--unknown $u: target/$u belongs to category '$c'; use --clean $c"; exit 2 ;;
  esac
  looks_like_cargo_output "$target/$u" \
    || { err "--unknown $u: target/$u is not recognisable as Cargo output (no CACHEDIR.TAG or .fingerprint); check it and remove it by hand if it is not needed"; exit 2; }
  plan+=("unknown"$'\t'"$u")
done
if [[ ${#plan[@]} -eq 0 ]]; then echo "Nothing to remove for: ${clean[*]:-}${unknown[*]:+ ${unknown[*]}}"; exit 0; fi
sorted=(); while IFS= read -r p; do sorted+=("$p"); done < <(printf '%s\n' "${plan[@]}" | sort -t $'\t' -k2,2)
plan=("${sorted[@]}")

# Path checks: every candidate must be a real folder strictly inside target/ with no link at any depth.
refused=0
for p in "${plan[@]}"; do
  rel="${p#*$'\t'}"
  if [[ "$rel" == *..* ]] || is_link "$target/$rel" || ! inside_target "$rel"; then
    err "refused: target/$rel is a link or does not resolve inside target/"; refused=1; continue
  fi
  links="$(nested_links "$target/$rel")"
  if [[ -n "$links" ]]; then err "refused: target/$rel contains links (never followed or removed):"; sed "s#^$target/#    target/#" <<<"$links" >&2; refused=1; fi
done
[[ $refused -eq 0 ]] || { err "nothing removed: remove or relocate the links above, or clean other categories"; exit 1; }

# Concurrency checks.
busy="$(running_build_tools)"
if [[ -n "$busy" ]]; then err "refused: build tools are running ($busy); wait for them to finish (close the IDE's build) and try again"; exit 3; fi
if [[ -e "$lockdir" && $dry_run -eq 1 ]]; then err "refused: another cleanup appears to be running (target/.clean-target.lock)"; exit 3; fi
probe="$(lock_probe_tool)"
held=""
for p in "${plan[@]}"; do held+="$(held_cargo_locks "$target/${p#*$'\t'}")"$'\n'; done
held="$(sed '/^$/d' <<<"$held")"
if [[ -n "$held" ]]; then err "refused: Cargo lock files are held, a build is using these folders:"; sed 's/^/    target\//' <<<"$held" >&2; exit 3; fi
[[ -z "$probe" ]] && echo "  note  no flock or perl: Cargo's lock files could not be checked"
is_windows_bash && echo "  note  under Git Bash, Windows processes' Cargo locks are not visible; on Windows use scripts/clean-target.ps1"

echo "Plan:"
for p in "${plan[@]}"; do
  printf '  plan  %-12s target/%s  (%s GiB logical)\n' "${p%%$'\t'*}" "${p#*$'\t'}" "$(gib "$(logical_bytes "$target/${p#*$'\t'}")")"
done
if [[ $dry_run -eq 1 ]]; then echo "Dry run: nothing was removed."; exit 0; fi

if [[ $yes -ne 1 ]]; then
  if [[ ! -t 0 ]]; then err "confirmation required: run in a terminal, or pass --yes"; exit 2; fi
  read -r -p "Remove the folders above? Type 'yes' to continue: " answer
  [[ "$answer" == yes ]] || { echo "Cancelled: nothing was removed."; exit 2; }
fi
take_cleanup_lock || exit 3

# ---- remove -------------------------------------------------------------------------------
before_free="$(free_bytes)"; before_alloc="$(allocated_bytes "$target")"
failed=0; i=0
for p in "${plan[@]}"; do
  cat="${p%%$'\t'*}"; rel="${p#*$'\t'}"; i=$((i + 1))
  busy="$(running_build_tools)"
  if [[ -n "$busy" ]]; then err "stopped: build tools started meanwhile ($busy); the remaining folders were kept"; failed=1; break; fi
  if [[ "$cat" == trash ]]; then
    rm -rf -- "${target:?}/$rel" && echo "  removed  trash        target/$rel" || { err "could not finish removing target/$rel"; failed=1; }
    continue
  fi
  mkdir -p "$trash" || { err "cannot create target/.clean-target-trash"; failed=1; break; }
  dest="$trash/$(tr '/' '_' <<<"$rel")-$(date +%Y%m%d%H%M%S)-$$-$i"
  if ! mv -- "$target/$rel" "$dest" 2>/dev/null; then
    err "could not move target/$rel aside (in use?); it was kept"; failed=1; continue
  fi
  if rm -rf -- "$dest"; then echo "  removed  $(printf '%-12s' "$cat") target/$rel"
  else err "target/$rel was only partly removed; the rest is in target/.clean-target-trash (removed by the next cleaning run)"; failed=1; fi
done
rmdir "$trash" 2>/dev/null || true
after_free="$(free_bytes)"; after_alloc="$(allocated_bytes "$target")"
echo "target/ allocated: $(gib "$before_alloc") GiB -> $(gib "$after_alloc") GiB"
echo "free space: $(gib "$before_free") GiB -> $(gib "$after_free") GiB (observed change $(gib $((after_free - before_free))) GiB; other programs can affect it)"
[[ $failed -eq 0 ]] || { err "some folders were not removed (see above)"; exit 1; }
echo "Done."
