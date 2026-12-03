# 0006. JSON value model and data-preservation policy

- **Status:** Accepted (v0.1.0, PR #2; recorded retroactively)
- **Date:** 2026-11-21
- **Related:** tasks 1022–1024, 1068, 1070; [SPEC.md §2, §7](../../SPEC.md)

## Context

Formatting and minifying must not silently change data (task 1016): number precision, key order
and duplicate keys are the usual ways JSON tools lose information.

## Decision

- The domain value model is `serde_json::Value`, built with `arbitrary_precision` (every digit
  kept; only the exponent marker is normalized) and `preserve_order` (input key order).
- Duplicate keys are rejected with a location instead of last-wins.
- Depth (100) and size (64 MiB) limits are checked before recursive parsing.

## Consequences

- Output preserves values exactly, and `sort_keys` is an explicit option.
- The domain depends on one external crate for its data model, accepted for maturity and speed.
- Memory is about 11–13× the input size (BENCHMARKS.md); streaming is future work.
