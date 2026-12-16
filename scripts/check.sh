#!/usr/bin/env bash
# Local quality gate: the same four checks CI runs (Task 1116).
# Usage: scripts/check.sh          (Linux, macOS, Git Bash on Windows)
#        scripts/check.sh --full   closer to CI (Task 1127): also warnings as errors in a separate
#                                  target folder, CI's property-test budget, strict rustdoc, the
#                                  MSRV build, cargo deny, the release/install script suites and,
#                                  when JSONFMT_CTS names a cts.json, the pinned JSONPath suite.
# Stops at the first failing step and exits with that step's status. In --full mode a step
# whose tool is not installed is reported as SKIPPED (never as passed) and listed at the end.
set -euo pipefail
cd "$(dirname "$0")/.."

full=0
case "${1:-}" in
  --full) full=1 ;;
  "") ;;
  *) echo "usage: scripts/check.sh [--full]" >&2; exit 2 ;;
esac

run() { # <description> <command...>
  echo "==> $1"
  shift
  local status=0
  "$@" || status=$?
  if [ "$status" -ne 0 ]; then
    echo "FAILED: $*" >&2
    exit "$status"
  fi
}
skipped=()
skip() { echo "==> SKIPPED: $1"; skipped+=("$1"); }

run "cargo fmt --all -- --check" cargo fmt --all -- --check
run "cargo clippy --workspace --all-targets --locked -- -D warnings" \
  cargo clippy --workspace --all-targets --locked -- -D warnings
run "cargo test --workspace --locked" cargo test --workspace --locked
run "cargo build --workspace --locked" cargo build --workspace --locked

if [ "$full" -eq 1 ]; then
  # CI builds and tests with RUSTFLAGS=-D warnings; a separate target folder keeps the normal
  # build cache intact (RUSTFLAGS changes invalidate it).
  run "CI test (RUSTFLAGS=-D warnings, PROPTEST_CASES=2048)" \
    env RUSTFLAGS="-D warnings" PROPTEST_CASES=2048 CARGO_TARGET_DIR=target/full-check \
    cargo test --workspace --locked
  run "rustdoc (RUSTDOCFLAGS=-D warnings)" \
    env RUSTDOCFLAGS="-D warnings" CARGO_TARGET_DIR=target/full-check \
    cargo doc --workspace --no-deps --locked
  if rustup toolchain list 2>/dev/null | grep -q '^1\.92'; then
    run "MSRV build (cargo +1.92)" \
      env CARGO_TARGET_DIR=target/full-check-msrv cargo +1.92 build --workspace --locked
  else
    skip "MSRV build: toolchain 1.92 not installed (rustup toolchain install 1.92)"
  fi
  if command -v cargo-deny >/dev/null 2>&1; then
    run "cargo deny --locked check" cargo deny --locked check
  else
    skip "cargo deny: not installed (cargo install cargo-deny --locked)"
  fi
  run "release verification helpers" bash scripts/test-release-verify.sh
  run "release tag and draft checks" bash scripts/test-release-tag.sh
  run "install script (fake tools)" bash scripts/test-install.sh
  run "release signing (throwaway keys)" bash scripts/test-release-signing.sh
  run "CI path filter and CI result rules" bash -c 'bash scripts/test-ci-changes.sh && bash scripts/test-ci-result.sh'
  if [ -n "${JSONFMT_CTS:-}" ]; then
    run "JSONPath Compliance Test Suite (pinned)" bash scripts/jsonpath-cts.sh "$JSONFMT_CTS"
  else
    skip "JSONPath Compliance Test Suite: set JSONFMT_CTS to a downloaded cts.json (see scripts/jsonpath-cts.sh)"
  fi
fi

if [ "${#skipped[@]}" -gt 0 ]; then
  echo "All run checks passed; ${#skipped[@]} skipped (not verified):"
  printf '  - %s\n' "${skipped[@]}"
else
  echo "All checks passed."
fi
