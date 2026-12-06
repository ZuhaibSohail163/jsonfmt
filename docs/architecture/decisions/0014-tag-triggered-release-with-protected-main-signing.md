# 0014. Tag-triggered release builds, signing orchestrated from protected main

- **Status:** Accepted (requested by the maintainer 2026-12-06: tag-triggered release with
  manual signing approval and a separate publication approval; protected-main orchestration
  preferred). Not yet run on GitHub (see Consequences).
- **Date:** 2026-12-06
- **Related:** tasks 1045, 1118; ADR 0012 (update checking), ADR 0013 (release signing);
  [BUILD.md](../../../BUILD.md#release-pipeline-task-1045-adr-0014),
  [RELEASE_CHECKLIST.md](../../RELEASE_CHECKLIST.md#per-release)

## Context

Up to v0.2.0, `release.yml` was started by hand ("Run workflow" on `main`), built, and could
create a draft; publishing the draft created the tag. ADR 0013 added a `sign` job in the
`release` environment (required reviewer, deployments from `main` only) to the same workflow.

The maintainer asked for a release started by pushing a release tag, keeping a manual signing
approval and a separate publication approval. Letting the tag-triggered run use the `release`
environment directly would need a tag rule in the environment's deployment policy. The code
that then reaches the signing key is the **tagged commit's** workflow and scripts: anyone who
can push a `v*` tag (at any commit, including one never reviewed on `main`) could make that code
run with the key after one approval click, and the environment's `main`-only branch rule would
no longer hold.

GitHub runs a workflow started by `workflow_run` from the **default branch**, with
`GITHUB_REF` = `main`, whatever triggered the upstream run.

## Decision

1. **`release.yml` builds; it never signs, drafts or publishes.** Triggers: a push of a tag
   matching `v*.*.*` (the release mode) and `workflow_dispatch` (a dry run on any branch). It
   has no secrets, no environment and no write permission. In release mode `prepare` requires
   the tag to be `vX.Y.Z` or `vX.Y.Z-rc.N`, to match the version in `Cargo.toml` and CHANGELOG,
   to point at the commit being built and that commit to be on `main`
   (`release-tag.sh check … --require`, `release-tag.sh on-main`), release candidates
   included. Build provenance is attested only in release mode, so dry-run files can never
   pass the provenance check below.
2. **`release-sign.yml` signs and drafts, from `main`.** Trigger: `workflow_run` of
   `Release`, `completed`. Default permissions are empty; each job asks for its own.
   - `gate`: the run succeeded, was a `push` of `.github/workflows/release.yml` in this
     repository (re-read from the API, compared with the event); the tag matches the release
     pattern, points at the run's commit, the commit is on `main` and its own CI push run on
     `main` passed the eight required jobs (`release-tag.sh ci-passed`; ancestry alone is not
     enough), a final tag is at the commit of a candidate whose Release run succeeded
     (`rc-validated`, the existing release policy), and no release exists yet.
     The workflow itself must run on `refs/heads/main`. Event values reach scripts only via
     environment variables.
   - `verify` (read-only token): downloads that run's `release-assets-unsigned`; before any
     extraction checks the exact file set (regular files only), a well-formed `SHA256SUMS` and
     every package's SHA-256, and for each of the 10 packages `gh attestation verify
     --signer-workflow <repo>/.github/workflows/release.yml --source-ref refs/tags/<tag>
     --source-digest <commit> --deny-self-hosted-runners`; then the full content checks
     (`--complete --unsigned`, no binary executed; an archive is extracted into a temporary
     folder only if its listing passes). Pins the SHA-256 of `SHA256SUMS` and `manifest.json`.
   - `sign`: `release` environment (unchanged: required reviewer, `main` only). Receives only
     `SHA256SUMS`, checked against the pinned digest; the secret goes only to the signing step
     (ADR 0013).
   - `draft`: verifies the 14 files without extracting them (pinned digests, package SHA-256,
     signature and attached key against the committed public key), passes its write token
     only to the steps that call `gh`, and creates a draft for the **existing** tag (`--verify-tag --target <commit>`).
3. **`publish-release.yml` stays manual** (typed `publish <tag>`, `release` environment). It
   now requires the tag to exist at the draft's commit, that commit to be on `main`, and pins
   the provenance check to that tag and commit.
4. **Enforcement:** `crates/jsonfmt-core/tests/release_workflows.rs` checks the workflow
   files as text: triggers, the single use of the signing secret (in the `sign` job of
   `release-sign.yml`), no environment or secret in `release.yml`, empty default permissions,
   the gate conditions, the provenance pins, no `pull_request_target`, every action pinned to a
   commit SHA. `scripts/test-release-tag.sh` covers `on-main`, `ci-passed` and `rc-validated` with a fake
   `gh`. No job of `release-sign.yml` restores a cache or runs, sources or installs anything
   from an artifact; the tests forbid caches, `--run` and executing from `dist/`.
   `.github/CODEOWNERS` assigns the workflows, release scripts, installation scripts and
   packaging configuration to the release security owner.

## Consequences

- The signing key is reachable only from reviewed `main` code, after a reviewer approves, and
  only for files whose provenance says they were built by `release.yml` from a tag on `main`.
  A tag at an unreviewed commit is refused by `prepare` and again by `gate`.
- Releases now start with `git push origin vX.Y.Z[-rc.N]`; the tag exists before the build.
  The tag ruleset can now restrict creations (admin bypass), which was impossible while
  publishing created the tag. A failed candidate is replaced by the next rc number; tags are
  never moved.
- `release-sign.yml` must be on `main` before the first tag push; changes to it take effect
  only after they are merged. Because code on `main` can reach the key, `main` must not accept
  unreviewed changes to the code-owned files: one required approval with code-owner review
  (the maintainer merges their own PRs through the recorded admin bypass) or no other account
  with write access. The `release` environment has the maintainer as its only reviewer, with
  *Prevent self-review* off (maintainer decision 2026-12-06: releases are started and
  approved by the same person). Tag creation is restricted to admins by a separate ruleset;
  updates and deletions stay blocked for everyone (RELEASE_CHECKLIST.md, "Repository
  settings").
- The workflow pair has not run on GitHub yet: the first evidence is the v0.2.1-rc.1 tag run.
  `workflow_run` details (head branch = tag name for tag pushes, cross-run artifact download)
  follow GitHub's documentation and are checked again by the gate at run time.
