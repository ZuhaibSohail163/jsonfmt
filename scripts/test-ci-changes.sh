#!/usr/bin/env bash
# Tests for scripts/ci-changes.sh (task 1127): pull requests skip the packaging jobs only when every
# changed file is a document that never reaches a build or package; every other event, and every
# failure to read the changes, runs them.
# Usage: bash scripts/test-ci-changes.sh
set -uo pipefail
cd "$(dirname "$0")/.." || exit 1
passed=0; failed=0
check() { # <description> <expected> <actual>
  if [[ "$2" == "$3" ]]; then passed=$((passed + 1)); echo "  PASS  $1"
  else failed=$((failed + 1)); echo "  FAIL  $1 (expected $2, got $3)"; fi
}
classify() { printf '%s\n' "$@" | bash scripts/ci-changes.sh --classify; }

echo "pull request paths that run the packaging jobs"
for p in Cargo.lock Cargo.toml crates/jsonfmt-core/Cargo.toml \
  crates/jsonfmt-core/src/domain/query/parse.rs crates/jsonfmt-core/src/infrastructure/update.rs \
  crates/jsonfmt-core/tests/engine.rs crates/jsonfmt-gui/src/app/mod.rs crates/jsonfmt-gui/build.rs \
  crates/jsonfmt-cli/src/main.rs crates/jsonfmt-cli/tests/cli.rs assets/icons/icon.ico \
  assets/brand/syntaxdesk.svg assets/fonts/lucide/lucide.ttf assets/fonts/lucide/README.md \
  assets/design/README.md packaging/nsis/installer.nsi packaging/nsis/README.md \
  scripts/package-dmg.sh install.sh install.ps1 .github/workflows/ci.yml .github/CODEOWNERS \
  .cargo/config.toml rust-toolchain.toml deny.toml clippy.toml rustfmt.toml \
  tools/icon-gen/src/main.rs about.hbs about.toml THIRD-PARTY-NOTICES.html LICENSE README.md \
  CHANGELOG.md docs/CLI.md docs/GUI.md fixtures/valid/a.json fixtures/README.md \
  docs/NEW_DOCUMENT.md docs/images/screenshot.png NEWFILE.md my-Cargo.lock; do
  check "$p runs them" true "$(classify "$p")"
done
echo "documentation-only and workbook-only pull requests"
for p in JSON_Formatter_Revised_Project_Release_Plan.xlsx jsonfmt-airtable.csv BUILD.md CLAUDE.md \
  CONTRIBUTING.md docs/SPEC.md docs/TESTING.md docs/IMPLEMENTATION_STATUS.md \
  docs/RELEASE_CHECKLIST.md docs/DEVELOPMENT.md docs/INSTALL.md \
  docs/architecture/decisions/0016-syntaxdesk-installed-branding-and-migration.md; do
  check "$p alone skips them" false "$(classify "$p")"
done
check "several documents and the workbook skip them" false \
  "$(classify docs/SPEC.md docs/TESTING.md JSON_Formatter_Revised_Project_Release_Plan.xlsx)"
check "documents plus one core source file run them" true \
  "$(classify docs/SPEC.md docs/TESTING.md crates/jsonfmt-core/src/lib.rs)"
check "documents plus README.md (packaged) run them" true "$(classify docs/SPEC.md README.md)"
check "look-alike paths are not documents (docs/SPEC.md.bak, xdocs/SPEC.md)" true \
  "$(classify docs/SPEC.md.bak xdocs/SPEC.md)"
check "an empty change runs them (fail safe)" true "$(printf '' | bash scripts/ci-changes.sh --classify)"
check "blank lines only run them (fail safe)" true "$(printf '\n\n' | bash scripts/ci-changes.sh --classify)"

echo "events"
run() { env -u GITHUB_OUTPUT -u GITHUB_STEP_SUMMARY "$@" bash scripts/ci-changes.sh 2>/dev/null; }
for e in push schedule workflow_dispatch; do
  check "$e always runs them" packaging=true "$(run EVENT=$e)"
done
check "a pull request without a valid base runs them (fails open)" packaging=true "$(run EVENT=pull_request BASE=nope)"
check "a pull request whose base is unknown to git runs them" packaging=true \
  "$(run EVENT=pull_request BASE=0000000000000000000000000000000000000000)"
head="$(git rev-parse HEAD 2>/dev/null)"
if [[ -n "$head" ]]; then
  check "a pull request with no changes against its base runs them (fail safe)" packaging=true \
    "$(run EVENT=pull_request BASE="$head")"
fi
# A fake `git` that prints a fixed list of changed files: tests the pull-request path without any
# repository or commit. It records its arguments, so --no-renames can be checked.
fake="$(mktemp -d)"
cat >"$fake/git" <<'FAKE'
#!/usr/bin/env bash
echo "$*" >>"$FAKE_DIR/args"
[[ "$1" == diff ]] || exit 1
printf '%s\n' $FAKE_FILES
FAKE
chmod +x "$fake/git"
base=1111111111111111111111111111111111111111
pr() { FAKE_DIR="$fake" FAKE_FILES="$1" PATH="$fake:$PATH" run EVENT=pull_request BASE="$base"; }
check "a pull request that changes only docs/SPEC.md skips them" packaging=false "$(pr docs/SPEC.md)"
check "a pull request with docs and the workbook skips them" packaging=false \
  "$(pr "docs/TESTING.md JSON_Formatter_Revised_Project_Release_Plan.xlsx")"
check "a pull request that also changes core source runs them" packaging=true \
  "$(pr "docs/SPEC.md crates/jsonfmt-core/src/lib.rs")"
check "the diff is taken against the base with renames split (--no-renames)" yes \
  "$(grep -q -- "diff --name-only --no-renames $base HEAD" "$fake/args" && echo yes || echo no)"
cat >"$fake/git" <<'FAKE'
#!/usr/bin/env bash
exit 128
FAKE
check "a pull request whose diff fails runs them (fail safe)" packaging=true "$(pr docs/SPEC.md)"
rm -rf "$fake"
out="$(mktemp)"; trap 'rm -f "$out"' EXIT
EVENT=push GITHUB_OUTPUT="$out" bash scripts/ci-changes.sh >/dev/null 2>&1
check "the answer is written to GITHUB_OUTPUT" packaging=true "$(cat "$out")"

echo
echo "ci-changes tests: $passed passed, $failed failed"
[[ "$failed" -eq 0 ]]
