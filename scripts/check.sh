#!/usr/bin/env bash
# Local quality gate: the same four checks CI runs (Task 1116).
# Usage: scripts/check.sh        (Linux, macOS, Git Bash on Windows)
# Stops at the first failing step and exits with that step's status.
set -euo pipefail
cd "$(dirname "$0")/.."

steps=(
  "cargo fmt --all -- --check"
  "cargo clippy --workspace --all-targets --locked -- -D warnings"
  "cargo test --workspace --locked"
  "cargo build --workspace --locked"
)
for step in "${steps[@]}"; do
  echo "==> $step"
  status=0
  $step || status=$?
  if [ "$status" -ne 0 ]; then
    echo "FAILED: $step" >&2
    exit "$status"
  fi
done
echo "All checks passed."
