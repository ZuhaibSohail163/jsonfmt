# 0009. Dependency management and supply chain

- **Status:** Accepted (v0.1.0 and Phase 2, merged; recorded retroactively)
- **Date:** 2026-11-21
- **Related:** task 1069; [BUILD.md](../../../BUILD.md); `deny.toml`; `.github/dependabot.yml`

## Context

The application ships binaries to end users. Builds must be reproducible, and vulnerable or
incompatibly licensed dependencies must be caught.

## Decision

- `Cargo.lock` is committed, and every build and CI command uses `--locked`.
- `cargo deny` (advisories, bans, licenses, sources) runs in CI, and the license allow-list
  matches `about.toml`.
- Dependabot proposes weekly updates for Cargo and GitHub Actions. Actions are pinned to full
  commit SHAs.
- New dependencies need a real need: conversions use none (ADR 0004), and format parsers are
  dev-only.
- The MSRV is 1.92, set by rfd 0.18 and checked in CI.

## Consequences

- Updates are deliberate, reviewable PRs.
- `cargo deny` caught two `quick-xml` advisories and two yanked crates during v0.1.0; they
  were fixed before merge.
