#!/usr/bin/env bash
# Headless smoke test for an installed or built `jsonfmt` binary
# (Tasks 1046, 1047, 1087, 1091). Usage: scripts/smoke-cli.sh [path-to-jsonfmt]
# Exits non-zero on the first failed check. Uses no fixtures, so it also works
# against a freshly installed binary on a clean machine.
set -euo pipefail

BIN="${1:-jsonfmt}"
if [[ "${RUN_WITHOUT_DISPLAY:-0}" == "1" ]]; then
  unset DISPLAY WAYLAND_DISPLAY || true
fi
fail() { echo "SMOKE FAIL: $*" >&2; exit 1; }
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT

"$BIN" --version | grep -Eq '^jsonfmt [0-9]+\.[0-9]+\.[0-9]+' || fail "--version"
"$BIN" --help >/dev/null || fail "--help"

out="$(printf '{"b":1,"a":[true,null]}' | "$BIN" format --sort-keys)"
[[ "$out" == $'{\n  "a": [\n    true,\n    null\n  ],\n  "b": 1\n}' ]] || fail "format via pipe: $out"

out="$(printf '{ "a" : 1 }' | "$BIN" minify)"
[[ "$out" == '{"a":1}' ]] || fail "minify via pipe: $out"

printf '[1,2]' | "$BIN" validate -q || fail "validate valid"
set +e; printf '{"a":' | "$BIN" validate -q 2>"$tmp/err"; code=$?; set -e
[[ $code -eq 1 ]] || fail "invalid JSON exit code $code"
grep -q "invalid JSON at line 1" "$tmp/err" || fail "invalid JSON diagnostic"

# Compare with CRs removed (some shells strip them in $(...)); check CRLF separately.
out="$(printf '[{"x":"=1"}]' | "$BIN" convert --to csv | tr -d '\r')"
[[ "$out" == $'x\n\'=1' ]] || fail "csv conversion: $(printf %q "$out")"
[[ "$(printf '[{"x":1}]' | "$BIN" convert --to csv | od -An -c | tr -d ' \n')" == 'x\r\n1\r\n' ]] || fail "csv must use CRLF"
printf '{"a":1}' | "$BIN" convert --to xml | grep -q '<a>1</a>' || fail "xml conversion"
printf '{"a":1}' | "$BIN" convert --to yaml | grep -q '"a": 1' || fail "yaml conversion"

printf '[1]' > "$tmp/in.json"
"$BIN" format "$tmp/in.json" -o "$tmp/out.json" || fail "file output"
set +e; "$BIN" format "$tmp/in.json" -o "$tmp/out.json" 2>/dev/null; code=$?; set -e
[[ $code -eq 3 ]] || fail "overwrite protection exit code $code"

echo "CLI smoke test passed: $("$BIN" --version)"
