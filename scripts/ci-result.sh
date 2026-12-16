#!/usr/bin/env bash
# The aggregate result of a CI run (job `ci-ok`, "CI result", task 1127): every job must have
# the result this run expects. A skip is accepted only where it is intended:
#   - installer-windows, packages, packages-linux, packages-linux-host: skipped only when the
#     `changes` job succeeded and answered packaging=false (a pull request with documentation
#     only, scripts/ci-changes.sh); otherwise they must succeed;
#   - coverage: skipped on pull requests, must succeed otherwise;
#   - jsonpath-cts: must succeed on weekly and manual runs, skipped otherwise;
#   - every other job must succeed.
# Anything else fails: a failure, a cancellation, an unexpected skip (for example a job skipped
# because a job it needs failed), and a missing or unknown job.
#
# Needs bash 4 (associative arrays): it runs on the Linux runner only.
# Usage: EVENT=<github.event_name> CHANGES=<needs.changes.result> PACKAGING=<packaging output> \
#        bash scripts/ci-result.sh <job>=<result>...
set -uo pipefail

ALWAYS=(lint test changes headless release-scripts msrv supply-chain)
PACKAGING_JOBS=(installer-windows packages packages-linux packages-linux-host)
ALL=("${ALWAYS[@]}" "${PACKAGING_JOBS[@]}" coverage jsonpath-cts)

event="${EVENT:-}"
packaging_skip=false
[[ "${CHANGES:-}" == success && "${PACKAGING:-}" == false ]] && packaging_skip=true

expected() { # <job> -> success | skipped
  case "$1" in
    installer-windows | packages | packages-linux | packages-linux-host)
      if [[ "$packaging_skip" == true ]]; then echo skipped; else echo success; fi ;;
    coverage) if [[ "$event" == pull_request ]]; then echo skipped; else echo success; fi ;;
    jsonpath-cts)
      if [[ "$event" == schedule || "$event" == workflow_dispatch ]]; then echo success; else echo skipped; fi ;;
    *) echo success ;;
  esac
}

declare -A got=()
bad=()
for arg in "$@"; do
  [[ "$arg" == *=* ]] || { echo "::error::malformed argument '$arg' (expected job=result)"; exit 2; }
  name="${arg%%=*}"
  known=false
  for j in "${ALL[@]}"; do [[ "$j" == "$name" ]] && known=true; done
  if [[ "$known" != true ]]; then bad+=("$name: unknown job"); continue; fi
  got[$name]="${arg#*=}"
done

printf '%-22s %-10s %-10s\n' job result expected
for j in "${ALL[@]}"; do
  want="$(expected "$j")"
  have="${got[$j]-missing}"
  printf '%-22s %-10s %-10s\n' "$j" "$have" "$want"
  [[ "$have" == "$want" ]] || bad+=("$j: $have (expected $want)")
done
echo "event: ${event:-unknown}; changes: ${CHANGES:-unknown}; packaging: ${PACKAGING:-unknown}"

if [[ ${#bad[@]} -gt 0 ]]; then
  printf '::error::%s\n' "${bad[@]}"
  exit 1
fi
echo "CI result: every job has its expected result"
