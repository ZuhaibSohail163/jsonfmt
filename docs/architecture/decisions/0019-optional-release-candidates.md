# 0019. Release candidates are optional

- **Status:** Accepted (requested by the maintainer 2026-12-17 to simplify releases)
- **Date:** 2026-12-17
- **Related:** ADR 0014 (amends its "final tag at a validated candidate" rule), ADR 0013,
  task 1127; [RELEASE_CHECKLIST.md](../../RELEASE_CHECKLIST.md#per-release),
  [BUILD.md](../../../BUILD.md#release-pipeline-task-1045-adr-0014)

## Context

ADR 0014 made a release candidate mandatory: `release.yml` and `release-sign.yml` refused a
final tag `vX.Y.Z` unless a `vX.Y.Z-rc.N` tag at the same commit had a successful Release run
(`release-tag.sh rc-validated`). Every release therefore needed two tags, two full builds and
two signing approvals, even when the candidate showed nothing new. The protections that
decide whether a build may be signed and published do not depend on that candidate: each tag
run checks its own tag, commit, CI and compliance, and signing and publication each need a
reviewer.

## Decision

1. **A final tag needs no earlier candidate.** The `rc-validated` calls are removed from
   `release.yml` (`prepare`) and `release-sign.yml` (`gate`). Every other check is unchanged
   and applies to final tags and candidates alike:
   - the tag is `vX.Y.Z` or `vX.Y.Z-rc.N`, matches `Cargo.toml`, `Cargo.lock` and CHANGELOG
     (`check-version.sh`) and points at the commit being built (`release-tag.sh check`);
   - the commit is on protected `main` and its own CI push run passed all eight required jobs
     (`on-main`, `ci-passed`);
   - the pinned JSONPath Compliance Test Suite passes before `assemble` (`compliance`);
   - provenance attestations for the 10 packages, verified again before signing and before
     publication;
   - signing waits for a `release` reviewer; `SHA256SUMS.sig` is verified against the committed
     public key; no release may already exist for the tag;
   - publication is a separate, typed and reviewer-approved step (`publish-release.yml`).
2. **Release candidates remain available** for riskier releases: tag `vX.Y.Z-rc.N`, which
   produces a pre-release draft as before. `release-tag.sh rc-validated` stays as an optional
   manual check that a final tag goes on a validated candidate's commit.
3. **Manual verification (Gate 3) moves to the final draft** when no candidate is used: the
   draft created by `release-sign.yml` is reviewed and tested before the separate publication
   approval. A defect found then means deleting the draft and releasing a new patch version,
   because pushed release tags are never moved or reused.

## Consequences

- One tag, one build and one signing approval for a normal release; a dry run of `release.yml`
  (`workflow_dispatch`, never signed or drafted) is the recommended rehearsal instead.
- Lost: the guarantee that a final release was built twice from the same commit, and the
  ability to fix a defect found in manual testing without using a new version number.
- `tests/release_workflows.rs` pins that neither workflow calls `rc-validated` and that
  `assemble` still needs `compliance`; `scripts/test-release-tag.sh` still covers
  `rc-validated` for manual use.
