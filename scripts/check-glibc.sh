#!/usr/bin/env bash
# Fails when a Linux binary needs a glibc newer than the supported floor (task 1126; decision
# D3: Ubuntu 22.04, glibc 2.35). Reads the versioned symbols with `objdump -T` (binutils) and
# compares the highest GLIBC_x.y[.z] version each binary references with the floor.
# A binary without any GLIBC_ reference fails too: every jsonfmt binary links glibc
# dynamically, so an empty list means the check could not read it.
# Bash 3.2 compatible (no sort -V), so its tests also run on macOS.
# Usage: bash scripts/check-glibc.sh <max-version, e.g. 2.35> <binary>...
#        OBJDUMP=<program> overrides objdump (tests use a fake).
set -euo pipefail
max="${1:?usage: check-glibc.sh <max-version> <binary>...}"; shift
[[ $# -gt 0 ]] || { echo "usage: check-glibc.sh <max-version> <binary>..." >&2; exit 2; }
[[ "$max" =~ ^[0-9]+(\.[0-9]+){1,2}$ ]] || { echo "invalid version '$max'" >&2; exit 2; }
objdump="${OBJDUMP:-objdump}"
command -v "$objdump" >/dev/null 2>&1 || { echo "check-glibc: $objdump not found (install binutils)" >&2; exit 2; }

# version_gt A B: true when version A is newer than B (numeric, missing parts are 0).
version_gt() {
  local IFS=. i a b
  # shellcheck disable=SC2206 # splitting on dots is the point
  local x=($1) y=($2)
  for i in 0 1 2; do
    a="${x[$i]:-0}"; b="${y[$i]:-0}"
    if ((10#$a > 10#$b)); then return 0; fi
    if ((10#$a < 10#$b)); then return 1; fi
  done
  return 1
}

status=0
for bin in "$@"; do
  [[ -f "$bin" ]] || { echo "FAIL $bin: no such file"; status=1; continue; }
  if ! symbols="$("$objdump" -T "$bin" 2>&1)"; then
    echo "FAIL $bin: $objdump -T failed: $symbols"; status=1; continue
  fi
  highest=""; newer=""
  while read -r v; do
    [[ -n "$v" ]] || continue
    if [[ -z "$highest" ]] || version_gt "$v" "$highest"; then highest="$v"; fi
    if version_gt "$v" "$max"; then newer="$newer $v"; fi
  done < <(grep -oE 'GLIBC_[0-9]+(\.[0-9]+){1,2}' <<<"$symbols" | sed 's/^GLIBC_//' | sort -u)
  if [[ -z "$highest" ]]; then
    echo "FAIL $bin: no GLIBC_ symbol versions found (not a dynamically linked glibc binary?)"; status=1
  elif [[ -n "$newer" ]]; then
    echo "FAIL $bin: needs glibc $highest; newer than the $max floor:$newer"; status=1
  else
    echo "ok   $bin: highest glibc symbol version $highest (floor $max)"
  fi
done
exit "$status"
