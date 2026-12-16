#!/usr/bin/env bash
# Decides whether a CI run needs the expensive packaging jobs (task 1127): the Windows installer
# test and the Linux/macOS desktop packages. Used by the `changes` job in .github/workflows/ci.yml.
#
# Pushes to main, the weekly run and manual runs always need them ("true"). A pull request skips
# them only when EVERY changed file is a document that never reaches a build, a package or the
# release process (DOC_ONLY_PATHS: plan documents, the workbook, design records). Everything
# else runs them, including the core library (it is linked into both binaries), any new or
# unknown file, and the documents that are packaged or used by release scripts (README.md,
# LICENSE, CHANGELOG.md, docs/CLI.md, docs/GUI.md, THIRD-PARTY-NOTICES.html,
# assets/fonts/lucide/README.md). The decision fails safe: when the changed files cannot be
# determined, or the list is empty, the answer is "true", so a mistake can only cost CI time,
# never skip a check. These jobs are not required status checks; the required checks run on
# every pull request regardless of this answer.
#
# Usage (CI):   EVENT=<github.event_name> BASE=<base commit sha> bash scripts/ci-changes.sh
#               prints packaging=true|false (appended to $GITHUB_OUTPUT when it is set)
# Usage (test): bash scripts/ci-changes.sh --classify < file-list    prints true|false
set -uo pipefail

# Documents that are never built, packaged or read by a release script (extended regex, whole
# path). Listed one by one on purpose: a new document runs the packaging jobs until it is added.
DOC_ONLY_PATHS='^(BUILD\.md|CLAUDE\.md|CONTRIBUTING\.md|JSON_Formatter_Revised_Project_Release_Plan\.xlsx|jsonfmt-airtable\.csv|docs/(ARCHITECTURE|BENCHMARKS|DESIGN_SYSTEM|DEVELOPMENT|IMPLEMENTATION_STATUS|INSTALL|MANUAL_QA|PRIVACY|RC_TEST_RECORD|RELEASE_CHECKLIST|SPEC|TESTING|TROUBLESHOOTING)\.md|docs/architecture/.*\.md)$'

classify() { # stdin: one path per line -> "false" only when there are paths and all are DOC_ONLY
  local list
  list="$(grep -v '^$')" || { echo true; return; }        # no paths at all: run everything
  if grep -Evq "$DOC_ONLY_PATHS" <<<"$list"; then echo true; else echo false; fi
}

if [[ "${1:-}" == --classify ]]; then classify; exit 0; fi

answer=true
reason="event ${EVENT:-unknown}: always run"
if [[ "${EVENT:-}" == pull_request ]]; then
  # --no-renames: a renamed file is listed under its old and its new path.
  if [[ "${BASE:-}" =~ ^[0-9a-f]{40}$ ]] && files="$(git diff --name-only --no-renames "$BASE" HEAD 2>/dev/null)"; then
    answer="$(classify <<<"$files")"
    first="$(grep -Ev "$DOC_ONLY_PATHS" <<<"$files" | grep -m1 .)"
    reason="pull request: $(grep -c . <<<"$files") changed file(s); packaging needed: $answer${first:+ (for example $first)}"
  else
    reason="pull request: changed files unknown (base '${BASE:-}'), running everything"
  fi
fi
echo "packaging=$answer"
echo "$reason" >&2
if [[ -n "${GITHUB_OUTPUT:-}" ]]; then echo "packaging=$answer" >>"$GITHUB_OUTPUT"; fi
if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
  echo "Packaging jobs (installer, desktop packages): **$answer**. $reason" >>"$GITHUB_STEP_SUMMARY"
fi
