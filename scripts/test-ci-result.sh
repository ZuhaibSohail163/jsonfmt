#!/usr/bin/env bash
# Tests for scripts/ci-result.sh (task 1127): intended skips pass; failures, cancellations,
# unexpected skips and missing or unknown jobs fail.
# Usage: bash scripts/test-ci-result.sh
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
passed=0; failed=0
check() { # <description> <expected exit status> <actual exit status>
  if [[ "$2" == "$3" ]]; then passed=$((passed + 1)); echo "  PASS  $1"
  else failed=$((failed + 1)); echo "  FAIL  $1 (expected exit $2, got $3)"; fi
}
# result <event> <changes result> <packaging> <job=result overrides...> -> exit status
result() {
  local event="$1" changes="$2" packaging="$3"; shift 3
  declare -A r=(
    [lint]=success [test]=success [changes]="$changes" [headless]=success
    [release-scripts]=success [msrv]=success [supply-chain]=success
    [installer-windows]=success [packages]=success [packages-linux]=success
    [packages-linux-host]=success [coverage]=success [jsonpath-cts]=skipped
  )
  [[ "$event" == pull_request ]] && r[coverage]=skipped
  [[ "$event" == schedule || "$event" == workflow_dispatch ]] && r[jsonpath-cts]=success
  if [[ "$changes" == success && "$packaging" == false ]]; then
    r[installer-windows]=skipped r[packages]=skipped r[packages-linux]=skipped r[packages-linux-host]=skipped
  fi
  local o args=()
  for o in "$@"; do
    if [[ "$o" == -* ]]; then unset "r[${o#-}]"; else r[${o%%=*}]="${o#*=}"; fi
  done
  for o in "${!r[@]}"; do args+=("$o=${r[$o]}"); done
  EVENT="$event" CHANGES="$changes" PACKAGING="$packaging" bash scripts/ci-result.sh "${args[@]}" >/dev/null 2>&1
  echo $?
}

echo "all jobs succeed"
check "pull request with packaging changes" 0 "$(result pull_request success true)"
check "push to main" 0 "$(result push success true)"
check "weekly run (compliance suite included)" 0 "$(result schedule success true)"
check "manual run" 0 "$(result workflow_dispatch success true)"

echo "intentionally skipped jobs"
check "documentation-only pull request: packaging jobs skipped" 0 "$(result pull_request success false)"
check "coverage skipped on a pull request" 0 "$(result pull_request success true)"
check "compliance suite skipped on a push" 0 "$(result push success true)"

echo "a required job fails"
for j in lint test headless release-scripts msrv supply-chain changes; do
  check "$j failed" 1 "$(result pull_request success true "$j=failure")"
done

echo "a relevant packaging job fails"
for j in installer-windows packages packages-linux packages-linux-host; do
  check "$j failed (pull request)" 1 "$(result pull_request success true "$j=failure")"
  check "$j failed (push to main)" 1 "$(result push success true "$j=failure")"
done
check "coverage failed on main" 1 "$(result push success true coverage=failure)"
check "compliance suite failed on the weekly run" 1 "$(result schedule success true jsonpath-cts=failure)"

echo "a job is cancelled"
check "test cancelled" 1 "$(result pull_request success true test=cancelled)"
check "packages cancelled" 1 "$(result push success true packages=cancelled)"
check "compliance suite cancelled" 1 "$(result workflow_dispatch success true jsonpath-cts=cancelled)"

echo "a prerequisite fails (its dependants are skipped, not intended)"
check "lint failed: packaging and coverage skipped" 1 "$(result push success true lint=failure \
  installer-windows=skipped packages=skipped packages-linux=skipped packages-linux-host=skipped coverage=skipped)"
check "packages-linux failed: packages-linux-host skipped" 1 \
  "$(result push success true packages-linux=failure packages-linux-host=skipped)"
check "changes failed: packaging jobs skipped" 1 "$(result pull_request failure '' \
  installer-windows=skipped packages=skipped packages-linux=skipped packages-linux-host=skipped)"

echo "unexpected skips, missing and unknown jobs"
check "packaging skipped although packaging=true" 1 "$(result pull_request success true packages=skipped)"
check "packaging skipped on a push to main" 1 "$(result push success true packages-linux-host=skipped)"
check "coverage skipped on main" 1 "$(result push success true coverage=skipped)"
check "compliance suite skipped on the weekly run" 1 "$(result schedule success true jsonpath-cts=skipped)"
check "compliance suite ran on a pull request (condition broken)" 1 "$(result pull_request success true jsonpath-cts=success)"
check "a required job skipped" 1 "$(result pull_request success true msrv=skipped)"
check "a job missing from the list" 1 "$(result pull_request success true -headless)"
check "an unknown job" 1 "$(result pull_request success true extra=success)"
check "a malformed argument is a usage error" 2 "$(bash scripts/ci-result.sh lint >/dev/null 2>&1; echo $?)"

echo
echo "ci-result tests: $passed passed, $failed failed"
[[ "$failed" -eq 0 ]]
