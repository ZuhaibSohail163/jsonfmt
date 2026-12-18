# Release checklist and go/no-go gates (Tasks 1093, 1079)

A release is **release-ready** when every gate below is checked with evidence (a link to a CI
run, a screenshot or a note). It is **publicly released** only after the draft GitHub release
has been published by a maintainer. Package stores (Homebrew tap, WinGet) follow separately
and do not block the GitHub release.

Gate status legend: ☐ open · ☑ done (with evidence) · ⊘ waived (with written reason)

The marks below record **v0.2.0** (published 2026-12-05; evidence in
[v0.2.0 release record](#v020-release-record-published-2026-12-05)). Reset them to ☐ for the
next release.

## Gate 0: repository settings (once; manual, needs repo admin)

- ☑ Branch protection (or a ruleset) on `main`: require PRs, require the status checks
  `fmt + clippy`, `test (ubuntu-24.04)`, `test (windows-latest)`, `test (macos-latest)`,
  `headless CLI smoke (Linux)`, `release scripts (Linux CLI archive)`, `MSRV (1.92) build`,
  `cargo-deny`; block force pushes and deletion (Task 1004/1006). `coverage (informational)`
  stays optional. Exact settings: [Repository settings](#repository-settings-once-repository-admin).
  *Evidence (public rules API, 2026-12-05):* active ruleset "Protect main" with deletion and
  force-push blocking, pull request required (0 approvals), exactly these 8 checks.
- ☑ `release` environment with a required reviewer and deployments limited to `main`.
  *Evidence:* environment `release` has `required_reviewers` and a custom branch policy; the
  `Publish release` run deployed to it from `main`. Tag ruleset "Protect release tags" active.
- ☑ Release signing key created and stored (once, before v0.2.1-rc.1; ADR 0013), following
  [Release signing key setup](#release-signing-key-setup-once-maintainer). *Evidence
  (2026-12-06):* production key created by the maintainer with
  `scripts/release-signing-key.sh` outside the repository; public key
  `packaging/release-signing/jsonfmt-release-signing.pub.pem`, ECDSA P-256, SHA-256 fingerprint
  `cafb5a516eaa3bf45702a07dc361bc1824189fa4cef64b1f5e8f8b3cac1280d6`; the copies embedded in
  `install.sh` and `install.ps1` are identical to it (same fingerprint, checked 2026-12-06);
  `gh secret list --env release` lists `JSONFMT_RELEASE_SIGNING_KEY` (set
  2026-12-06T05:48:42Z) and `gh secret list` lists no repository secret. Confirmed by the
  maintainer (not checkable from here): the encrypted offline backup matches the same
  fingerprint and the plain private-key file is deleted.
- ☑ Public key and the two install scripts committed to `main` (with the v0.2.1 changes;
  `release-sign.yml` compares the signing key against the committed public key). *Evidence:*
  merged in PR #12; the v0.2.1 release was built from `6261c24` on `main`.
- ☑ Signing on GitHub verified: the `sign` job signs with the environment secret and the
  `draft` job verifies `SHA256SUMS.sig` against the committed key. *Evidence:* `Release
  signing` runs 47639204794 (`v0.2.1-rc.2`) and 47642693514 (`v0.2.1`) succeeded; the published
  `SHA256SUMS.sig` was re-verified on 2026-12-16 (see the
  [v0.2.1 release record](#v021-release-record-published-2026-12-06)).
- ☐ v0.2.1 settings (Repository settings below; found 2026-12-06, read-only): the `release`
  environment still lists `usman-jamil` as a required reviewer next to `ZuhaibSohail163`
  (decided: only `ZuhaibSohail163`); "Protect main" requires 0 approvals and no code-owner
  review while `usman-jamil` has write access, so changes to the signing code could reach
  `main` unreviewed; the "Create release tags" ruleset does not exist yet. Resolve before the
  first candidate tag. *Re-read 2026-12-16 (read-only):* the "Create release tags" ruleset is
  active and "Protect main" now requires code-owner review; still open: `usman-jamil` is a
  required reviewer of the `release` environment (with write access), "Protect main" requires
  0 approvals, and *Prevent self-review* is off.
- ☐ Dependabot alerts enabled: not visible without admin access; confirm in *Settings →
  Advanced Security*. (Version updates are active: Dependabot runs on `main` 2026-12-05.)
- ☐ Decisions in [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md#decisions-to-confirm)
  confirmed: D21 decided (repository public); D1–D12 still unconfirmed (v0.2.0 shipped with
  these defaults).

## Gate 1: code quality (every release candidate)

- ☑ CI green on the release commit (all jobs above): CI run 47497171976 (push to `main`,
  `d08946b`) succeeded.
- ☑ `cargo deny check` clean, with no ignored advisories (or each ignore justified in `deny.toml`):
  `cargo-deny` job of the same run.
- ☑ No open P1 bugs known; CHANGELOG / release notes drafted (published notes are identical to
  `scripts/release-notes.sh 0.2.0`).
- ☑ Version bumped in `Cargo.toml` (`[workspace.package] version`); `Cargo.lock` updated and
  committed (`scripts/check-version.sh` in `prepare`).

## Gate 2: release build (`Release` + `Release signing`, tag `vX.Y.Z`, or an optional candidate `vX.Y.Z-rc.N`)

- ☑ `release.yml` succeeded: `prepare`, `build` for all four targets, `assemble` (from v0.2.1
  started by the tag push, followed by `release-sign.yml`: `gate`, `verify`, `sign`, `draft`;
  v0.2.0 used the earlier manual workflow with an optional `draft` job). Link the run. *Candidate:* run 47497483440; *final 0.2.0:* run 47503665768
  (every job and step green; installer steps ran on their platforms).
- ☑ Each target: release-profile tests, `--version` of both binaries, CLI archive, portable
  archive (Windows, Linux), desktop package, `verify-release-assets.sh --run --gui` on the
  native runner, installer test (Windows NSIS install/PATH/new shell/GUI/reinstall/uninstall;
  Linux `.deb` install + Xvfb GUI launch + removal; macOS `.dmg` mounted, app binaries run and
  GUI launched by the verifier).
- ☐ From v0.3.0 (task 1127): the `compliance` job passed, which is the official JSONPath Compliance Test
  Suite at the pinned revision, checked against its pinned SHA-256 (`scripts/jsonpath-cts.sh`,
  the script of CI's weekly job). `assemble` needs it: with a known compliance failure there is
  no unsigned set, the `Release` run is not successful, `release-sign.yml` neither signs nor
  drafts, for final tags and candidates alike. Updating
  the pinned revision is a reviewed code change (`scripts/jsonpath-cts.sh`), never a step skip.
- ☑ `assemble`: `SHA256SUMS` and `manifest.json` generated and `--complete` verification passed
  (exactly the 12 files in [BUILD.md](../BUILD.md#release-assets); from v0.2.1: 12 before
  signing, then 14 in `release-sign.yml`'s `draft` job with `SHA256SUMS.sig` verified against the committed public
  key; the install-script end-to-end steps and the clean-container `.deb` test green). Spot-check one asset after
  downloading (`sha256sum --check --ignore-missing SHA256SUMS`): all 10 packages re-checked
  after publication.
- ☑ Contents as specified in [BUILD.md](../BUILD.md#release-assets): installers, disk images
  and portable archives hold both binaries. CLI archives hold only `jsonfmt`, LICENSE,
  README.md, CLI.md and THIRD-PARTY-NOTICES.html.

## Gate 3: manual verification (per OS, with the downloaded packages of the draft, or of the candidate if one is used)

The procedure is [TESTING.md, "Manual GUI smoke test"](TESTING.md#manual-gui-smoke-test):
installation steps I1–I6, CLI steps C1–C3 and desktop steps 1–16. Record every result in a
copy of [RC_TEST_RECORD.md](RC_TEST_RECORD.md).

**v0.2.0: outstanding.** No Gate 3 results were recorded before publication; v0.2.0 was
published on the automated evidence of Gates 1, 2 and 4. Run these steps with the **published
v0.2.0 packages** and record them; a defect found becomes a 0.2.1 hotfix
([Rollback and hotfix protocol](#rollback-and-hotfix-protocol-task-1079)).

- ☐ Windows 10/11 x64: I1–I6, C1–C2, steps 1–16 (C1 in a **new** PowerShell after installing).
- ☐ macOS Apple Silicon: I1–I6 (no portable archive), C1–C2, steps 1–16.
- ☐ macOS Intel: the same, if a machine is available; otherwise record "not tested" and decide
  whether the automated checks on the native Intel runner are enough.
- ☐ Linux x86_64 (Ubuntu 22.04+ or Debian 12+): I1–I6, C1–C3, steps 1–16 in an X11 **and** a
  Wayland session.
- ☐ Benchmarks recorded per OS in [BENCHMARKS.md](BENCHMARKS.md); thresholds pass.
- ⊘ Upgrade from the previous release: not applicable to v0.2.0, the first version published
  as packages (there is no earlier package to upgrade from). Required from the next release on.

## Gate 4: security and legal

- ☑ Network access only as approved (ADR 0012): `tests/architecture.rs` passes, so the only HTTP
  client is `ureq` + rustls in `jsonfmt-core` infrastructure, used only by the user-initiated
  update check. `cargo tree -e normal` shows no other HTTP/TLS crate, and PRIVACY.md matches
  the behavior. *Evidence:* architecture tests in the green CI test jobs on `d08946b`; dependency
  re-audit 2026-12-04 (IMPLEMENTATION_STATUS.md).
- ☑ THIRD-PARTY-NOTICES.html regenerated for this lockfile and included in every package
  (`prepare` job; package contents checked by the verifier).
- ⊘ Signing (when certificates exist): macOS notarized DMG passes Gatekeeper on a clean Mac
  (Task 1054); Windows binaries and installer have a valid Authenticode signature with the
  correct publisher (Task 1055). Until then: ⊘ waived only through a written, approved waiver
  (for v0.2.0: [approved waiver](#gate-4-waiver-proposal-for-v020-unsigned-release); for v0.2.1:
  [approved waiver, 2026-12-06](#gate-4-waiver-proposal-for-v021-approved); for v0.3.0:
  [approved waiver, 2026-12-17](#gate-4-waiver-for-v030-approved)), with the
  unsigned-build notes in README, TROUBLESHOOTING and the release notes.

## Go / no-go

A version may be marked **release-ready** only if gates 1–4 have no open ☐ (each item done or
waived in writing) for the GUI **and** the CLI on every declared target. Then:

1. Review the draft release created by `release-sign.yml` (after the tag push and the signing
   approval). Its notes come
   from CHANGELOG.md plus the downloads, checksum and unsigned-build sections; edit them if
   needed.
2. A maintainer publishes the draft, either with the `Publish release` workflow or in the web
   UI. This is the only publishing action, and it needs explicit approval. See
   [Creating and publishing a release](#creating-and-publishing-a-release).
3. Run the `Packaging manifests` workflow with the version. Review the rendered Homebrew
   formula/cask and WinGet manifests and its test results.
4. Homebrew: commit the rendered files to `ZuhaibSohail163/homebrew-jsonfmt` (create the tap
   repo for the first release). Verify `brew install` on a clean Mac (Task 1050).
5. WinGet: submit with `wingetcreate submit <rendered manifest dir>` or a PR to
   `microsoft/winget-pkgs` (Task 1052). Track the merge separately; it is outside project control.
   After the merge, verify `winget install ZuhaibSohail.JSONFormatter` on clean Windows (Task 1053).

## Rollback and hotfix protocol (Task 1079)

**Known-good reference:** every published release is a signed-off tag `vX.Y.Z` with immutable
assets and `SHA256SUMS`. The previous tag is the rollback target.

When a published release is broken:

1. **Contain (minutes):** edit the GitHub release and mark it as *pre-release* with a warning
   at the top of its notes, or delete the broken assets. Do not delete the tag: package
   managers and checksums refer to it. Point the README "Install" section at the previous
   known-good release if needed.
2. **Package managers:**
   - Homebrew tap: revert the tap commit, so `brew upgrade` stops offering the broken version
     and users can `brew install` the previous one. Propagation is immediate after `brew update`.
   - WinGet: open a PR to `microsoft/winget-pkgs` removing the broken version's manifest.
     Propagation takes hours to days, depending on review.
3. **Fix:** branch `hotfix/vX.Y.Z+1` from the broken tag, fix with a regression test, bump the
   **patch** version (never reuse a version number), merge into `main` and push the tag
   `vX.Y.(Z+1)-rc.1` at that commit (release tags must be on `main`) → run Gates 1–3
   (a reduced Gate 3 is acceptable: the affected OS plus a smoke test on the others).
4. **Publish** `vX.Y.(Z+1)` through the normal go/no-go steps, then update the tap and WinGet.
5. **Record** a short post-mortem in the release notes.

Testable dry run: run the `Release` workflow by hand (*Run workflow*) on a throwaway branch
with version `X.Y.Z-rc.99`. It builds and verifies everything, makes no attestations and is
never signed or drafted, so nothing needs cleaning up. Signing and drafting are exercised only
by a real candidate tag.

## v0.1.0 (historical)

v0.1.0 was never tagged or published; its scope is included in v0.2.0, the first version
published as packages. Release-by-release history:
[IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md#release-by-release-summary).

## Creating and publishing a release

Nothing is published automatically. A release build starts only when a maintainer pushes a
release tag (`vX.Y.Z` or `vX.Y.Z-rc.N`) at a commit on `main`; signing waits for a `release`
reviewer, and publication is a separate, confirmed and approved run (ADR 0014). Pushing a
branch or opening a pull request never builds, signs or publishes a release.

### Repository settings (once, repository admin)

These need a **public** repository on the free plan (environment reviewers and free provenance
attestations are not available for private repositories on the free plan). Configure them
**before** the first tag push: if the `release` environment does not exist, GitHub creates it
on first use **without** a reviewer.

1. **Environment** – *Settings → Environments → New environment* `release`:
   - *Required reviewers*: **only ZuhaibSohail163** (the maintainer who starts and approves
     releases). Remove any other reviewer.
   - *Prevent self-review*: **off** (decision 2026-12-06: the maintainer starts and approves
     releases alone; with it on, nobody could approve). The approval is still a separate,
     deliberate click after the tag push, and publication a second one after the typed
     `publish <tag>` confirmation. Because the reviewer is also the author, the protection
     against unreviewed signing code is on `main` (item 2), not here.
   - *Deployment branches and tags*: *Selected branches and tags* → only the branch rule
     `main`. Do **not** add a tag rule: signing runs from `main` (`release-sign.yml`), never
     from the tag, and tag runs must not reach the environment.
   - *Environment secrets*: only `JSONFMT_RELEASE_SIGNING_KEY` (from v0.2.1; see
     [Release signing key setup](#release-signing-key-setup-once-maintainer)). Code-signing
     secrets come later, after an approved signing decision.
2. **Protect `main`** – *Settings → Rules → Rulesets* → the branch ruleset "Protect main"
   (default branch, enforcement *Active*):
   - *Restrict deletions* and *Block force pushes*: on.
   - *Require status checks to pass*: the eight checks listed in Gate 0, typed exactly as shown
     (they appear in the picker after one CI run). Do not add `coverage (informational)`.
     `release.yml` and `release-sign.yml` also require these eight jobs to have passed in the
     tagged commit's CI push run on `main` (`release-tag.sh ci-passed`).
   - *Require a pull request before merging*: on. [`.github/CODEOWNERS`](../.github/CODEOWNERS)
     names `@ZuhaibSohail163` as owner of the workflows, release and signing scripts,
     installation scripts, packaging configuration, the lockfile and CODEOWNERS itself. Code
     on `main` decides what the signing key signs, so other people's changes to these files
     must not reach `main` without your review. Recommended: *Required approvals* **1** and
     *Require review from Code Owners* on, and *Repository admin* in this ruleset's bypass
     list with *For pull requests only*.
   - **Approving your own pull requests:** GitHub never counts the author's own approval.
     With *Require review from Code Owners* on and you as the only code owner, your own PRs
     that touch these files can be merged only through the admin bypass (the merge button
     offers *Merge without waiting for requirements*; GitHub records the bypass). The status
     checks still run and are still required by the release workflows. Other contributors'
     PRs need your approval. If you prefer to leave *Require review from Code Owners* off, the
     file still requests your review automatically but blocks nothing, and then any account
     with write access (currently also usman-jamil) can merge changes to the signing code
     unreviewed: in that case reduce other accounts to *Triage* or *Read* before the
     production key is stored.
3. **Protect release tags: two tag rulesets** (*Rulesets → New ruleset → New tag ruleset*):
   - The existing **"Protect release tags"**, target `refs/tags/v*`: *Restrict updates*,
     *Restrict deletions* and *Block force pushes* on, **bypass list empty** (no one, admins
     included, can move or delete a release tag). Keep it as it is.
   - A separate **"Create release tags"** ruleset (recommended), target `refs/tags/v*`,
     enforcement *Active*: only *Restrict creations* on, with **Repository admin** in its
     bypass list (*Always*). Only an admin can then push a release tag and start a release
     build. It is a separate ruleset so that the admin bypass applies to creation only and
     never to updates or deletions. (Before ADR 0014 creations had to stay open because
     publishing created the tag; now the tag exists before the build.)
4. **Actions** – *Settings → Actions → General*:
   - *Workflow permissions*: *Read repository contents and packages permissions*; leave
     *Allow GitHub Actions to create and approve pull requests* off. The workflows request
     write access themselves, only in the jobs that need it.
   - *Fork pull request workflows from outside collaborators*: *Require approval for all
     external contributors*. (No workflow uses `pull_request_target`, so fork PRs get a
     read-only token and no secrets.)
   - *Require actions to be pinned to a full-length commit SHA*: on (every workflow is pinned;
     `tests/release_workflows.rs` checks it).
5. **Security** – *Settings → Advanced Security* (or *Code security*): Dependabot alerts and
   security updates, secret scanning and push protection, and private vulnerability reporting:
   on (all free for public repositories).
6. Attestations need no setting: `release.yml` requests `id-token: write` and
   `attestations: write` only in its `assemble` job, and attests only tag-push runs.

Check the settings read-only with `gh` (prints no secret values):

```bash
R=ZuhaibSohail163/jsonfmt
gh api repos/$R/environments/release --jq '{rules: [.protection_rules[] | {type, prevent_self_review, reviewers: [.reviewers[]?.reviewer.login]}], branches: .deployment_branch_policy}'
gh api repos/$R/environments/release/deployment-branch-policies --jq '.branch_policies[] | {name, type}'   # only main, type branch
gh api repos/$R/rulesets --jq '.[] | {id, name, target, enforcement}'
gh api repos/$R/rulesets/<id> --jq '{conditions, rules: [.rules[].type], bypass: .bypass_actors}'
gh secret list --env release --repo $R    # JSONFMT_RELEASE_SIGNING_KEY only
gh secret list --repo $R                  # must NOT list it
```

Web UI: the same pages (*Settings → Environments → release*, *Settings → Rules → Rulesets*,
*Settings → Secrets and variables → Actions*).

### Per release

Every step can be done with `gh` (Git Bash or PowerShell, logged in with `gh auth login`) or
in the web UI. `R=ZuhaibSohail163/jsonfmt` below.

1. **Prepare `main`:** merge the release-preparation PR (version in `Cargo.toml`/`Cargo.lock`,
   CHANGELOG section) once CI is green. Optional **dry run** of the whole build without a tag
   (never signed or drafted): *Actions → Release → Run workflow*, branch `main`, version
   `X.Y.Z-rc.1`; or `gh workflow run release.yml --ref main -f version=0.2.1-rc.1 --repo $R`.
   **Wait until the CI run for the push to `main` of that commit is green** (*Actions → CI*,
   event *push*, branch `main`; or `gh run list --workflow ci.yml --branch main --event push
   --repo $R --limit 3`). The release workflows refuse a commit whose own CI push run on `main`
   did not pass all eight required jobs (a green pull request is not enough).
2. **Release tag** (maintainer, on an up-to-date `main`, at the commit to release). A release
   candidate is **optional** (ADR 0019): tag the final version directly, or first tag
   `vX.Y.Z-rc.N` when a release is risky (a new pipeline, packaging or installer change) and you
   want a pre-release draft to test before the version number is used up.
   ```bash
   git switch main && git pull --ff-only
   git log -1 --format='%H %s'                       # the commit to release
   git tag -a v0.3.0 -m "SyntaxDesk v0.3.0" <commit-sha>      # or v0.3.0-rc.1 for a candidate
   git push origin v0.3.0                            # starts "Release" on that commit
   ```
   There is no web-UI equivalent: GitHub's web UI creates a tag only by publishing a release,
   which must not happen here, and a draft made in the release form would also block the
   signing workflow's draft (it refuses an existing release). Create release tags with `git`
   only (Git Bash, PowerShell or an IDE), always annotated and always at a commit on `main`.
   With the recommended "Create release tags" ruleset only an admin can push the tag.
3. **Watch the build:** *Actions → Release* (the run named after the tag), or
   `gh run list --workflow release.yml --repo $R --limit 3` and `gh run watch <run-id> --repo $R`.
   `prepare` refuses a tag that does not match the version, does not point at the commit, is
   not on `main` or whose commit has no green CI push run on `main`. All of `prepare`, the
   `build` jobs, `build-linux`, `linux-host-checks`, `compliance` and `assemble` must be green.
4. **Approve signing:** when Release succeeds, GitHub starts **Release signing** from `main`.
   Its `gate` and `verify` jobs check the run, the tag, the commit (on `main`, CI green), the
   files and the provenance of the 10 packages; then `sign` waits for a `release` reviewer.
   Before approving, open the run and check the summary (tag, commit, Release run id) and that
   `gate` and `verify` are green.
   - Web UI: *Actions → Release signing → the run → Review deployments → release → Approve and deploy*.
   - gh: `gh run list --workflow release-sign.yml --repo $R --limit 3`, then
     `gh run view <run-id> --repo $R` to check it. Approve in the web UI (gh has no approval
     command; the REST call `POST …/actions/runs/<run-id>/pending_deployments` also works).
   `draft` then verifies the 14 files and creates the **draft** release for the tag (a
   pre-release draft for a candidate).
5. **Check the draft and run Gate 3:** *Releases* (drafts are visible only to collaborators), or
   `gh release view v0.3.0 --repo $R` and `gh release download v0.3.0 --dir v030 --repo $R`.
   Verify the signature, checksums and attestations, then run Gate 3 (TESTING.md steps I1–I7,
   C1–C3, 1–16, and MANUAL_QA.md) **with these assets**, recorded in a copy of
   [RC_TEST_RECORD.md](RC_TEST_RECORD.md). The draft is not public; nothing is published until
   step 7.
6. **Problems:** fix them on a branch and merge. A pushed release tag is never moved or reused
   (the tag ruleset blocks it), so:
   - with a **candidate**: delete its draft (`gh release delete v0.3.0-rc.1 --repo $R`, which
     keeps the tag) and tag the fixed `main` commit `v0.3.0-rc.2`;
   - with a **final tag**: delete the draft (`gh release delete v0.3.0 --repo $R`) and release
     the fix as the next patch version (`v0.3.1`); `v0.3.0` stays unpublished.
   A failed build or a rejected signing approval publishes nothing. (An admin may instead re-run
   the failed jobs of the same Release run, which starts signing again.)
   If you used a candidate and it passed Gate 3, tag the final version at **the same commit**
   and repeat steps 3–5 for it. Optionally confirm the commit first with
   `bash scripts/release-tag.sh rc-validated $R v0.3.0 <commit-sha>`. The binaries are rebuilt
   from the same commit and lockfile, and every automated check is repeated.
7. Review the final draft: 14 assets, title, notes (edit if needed), not a pre-release, target =
   the tagged commit, and the Gate 3 record complete.
8. **Publish (needs explicit approval):**
   - gh: `gh workflow run publish-release.yml --ref main -f tag=v0.2.1 -f "confirm=publish v0.2.1" --repo $R`.
   - Web UI: *Actions → Publish release → Run workflow*, branch `main`, tag `v0.2.1`, confirm
     `publish v0.2.1`.
   The run waits for a `release` reviewer (*Review deployments → Approve and deploy*), then
   re-downloads and re-verifies the draft (14 files, signature, checksums, provenance for this
   tag and commit, tag still on that commit on `main`) and publishes it as *Latest*.
   Alternative: *Releases → the draft → Edit → Publish release* in the web UI, after the same
   review (this skips the automatic re-verification, so do it by hand first).
9. After publishing: download one asset from the public page and verify it against
    `SHA256SUMS`. Then run the `Packaging manifests` workflow, a separate approval (Go/no-go
    steps 3–5). Change the CHANGELOG heading `## [X.Y.Z]: unreleased` to
    `## [X.Y.Z] - YYYY-MM-DD` (the publication date) in a follow-up commit.
10. **Local storage cleanup (every release, maintainer's workstation).** The release was built
    and published on GitHub; that never cleans your machine. When no build, test, coverage or
    packaging step is running locally, run:
    ```powershell
    pwsh scripts/clean-target.ps1 -PostRelease v0.3.0 -DryRun   # verifies the release, shows the plan
    pwsh scripts/clean-target.ps1 -PostRelease v0.3.0           # verifies again, asks, removes
    ```
    (Linux/macOS: `bash scripts/clean-target.sh --post-release v0.3.0 [--dry-run]`.)

    It first re-verifies the published release: publication, the tag, all assets with
    `verify-release-assets.sh --complete`, the `SHA256SUMS.sig` signature and the provenance of
    every package. Only then does it remove the local `debug`, `gate`, `coverage`, `release`,
    `cross` and `oneoff` build folders. If any check fails it removes nothing; fix the cause (for
    example, `git fetch`, or run it from a checkout of the tag) and run it again.

    Keep any local output you still need, such as a coverage report or a Gate 3 record, outside
    `target/` before running it. See [DEVELOPMENT.md](DEVELOPMENT.md#build-storage-and-cleanup).

Never move or delete a pushed release tag (the tag ruleset blocks it). A tag at a commit that
is not on `main`, or that does not match the version, stops `prepare` before anything is
built, and `release-sign.yml` refuses it again before signing.

## Release signing key setup (once, maintainer)

Before v0.2.1-rc.1, on the maintainer's Windows PC, with tools already installed there: Git
for Windows (Git Bash, which includes `openssl`), the GitHub CLI `gh` (optional; the web UI
works too) and `icacls` (part of Windows). The private key must never be printed, pasted into
a chat or issue, committed, or stored in a synced folder (OneDrive, Dropbox).

**1. A private folder outside every Git working tree** (PowerShell):

```powershell
New-Item -ItemType Directory "$HOME\jsonfmt-keys" | Out-Null
icacls "$HOME\jsonfmt-keys" /inheritance:r /grant:r "${env:USERNAME}:(OI)(CI)F"
icacls "$HOME\jsonfmt-keys"     # expect only your account
```

`$HOME` (`C:\Users\<you>`) itself is not synced by OneDrive, unlike *Documents* or *Desktop*
when folder backup is on. If BitLocker is available, keep it on for this drive.

**2. Create the key** (Git Bash, in the repository, on an up-to-date `main` with the v0.2.1
changes merged and a clean `git status`):

```bash
bash scripts/release-signing-key.sh ~/jsonfmt-keys/jsonfmt-release-signing.key
git diff --stat   # exactly: packaging/release-signing/…pub.pem (new), install.sh, install.ps1
```

The script refuses a path inside any Git working tree and never overwrites a file. It prints
paths and a self-test result, never the key. Check the fingerprint and write it down for the
release notes and for a possible compromise notice:

```bash
openssl pkey -pubin -in packaging/release-signing/jsonfmt-release-signing.pub.pem -outform DER | sha256sum
```

**3. Encrypted backup.** Make a passphrase-protected copy (AES-256; `openssl` asks for the
passphrase twice; use a long, unique one stored in your password manager):

```bash
openssl pkey -in ~/jsonfmt-keys/jsonfmt-release-signing.key -aes256 -out ~/jsonfmt-keys/jsonfmt-release-signing.key.enc.pem
# check that the backup opens and is the same key (prints only "backup OK"):
openssl pkey -in ~/jsonfmt-keys/jsonfmt-release-signing.key.enc.pem -pubout | tr -d '\r' \
  | cmp -s - packaging/release-signing/jsonfmt-release-signing.pub.pem && echo "backup OK"
```

Copy `jsonfmt-release-signing.key.enc.pem` to two offline places (for example a USB drive
kept at home and a password-manager attachment). Never keep the passphrase next to the file.
Then remove the encrypted copy from the PC unless you need it there.

**4. Store the key as an environment secret.** It belongs to the `release` environment (required
reviewer, `main` only), **not** to *Repository secrets*.

- **gh** (Git Bash; the key is read from the file, never shown or kept in shell history):
  ```bash
  gh secret set JSONFMT_RELEASE_SIGNING_KEY --env release --repo ZuhaibSohail163/jsonfmt \
    < ~/jsonfmt-keys/jsonfmt-release-signing.key
  ```
- **Web UI:** *Settings → Environments → release → Environment secrets → Add environment
  secret*, name `JSONFMT_RELEASE_SIGNING_KEY`, value: the whole file from `-----BEGIN PRIVATE
  KEY-----` to `-----END PRIVATE KEY-----`. Copying it needs the clipboard: open the file in
  Notepad, copy, paste, save, close Notepad without saving, then clear the clipboard (copy
  some other text; with clipboard history on, delete the entry in *Win+V*).

**5. Check the configuration without revealing it.** GitHub never shows a secret's value:

```bash
gh secret list --env release --repo ZuhaibSohail163/jsonfmt   # JSONFMT_RELEASE_SIGNING_KEY, today's date
gh secret list --repo ZuhaibSohail163/jsonfmt                 # must NOT list JSONFMT_RELEASE_SIGNING_KEY
gh api repos/ZuhaibSohail163/jsonfmt/environments/release \
  --jq '{rules: [.protection_rules[].type], branches: .deployment_branch_policy}'
gh api repos/ZuhaibSohail163/jsonfmt/environments/release/deployment-branch-policies --jq '.branch_policies[].name'
```

Expect the rules `required_reviewers` (and possibly `branch_policy`), `custom_branch_policies:
true`, and the single branch `main`. If the repository-level list shows the secret, delete it
there (`gh secret delete JSONFMT_RELEASE_SIGNING_KEY --repo ZuhaibSohail163/jsonfmt`). The
final check is the release-candidate run: the `sign` job's `sign-release.sh` refuses a key
whose public half is not the committed one, and `draft` verifies the signature against it.

**6. Remove the plain key file** after the secret and the backup are checked:
`rm ~/jsonfmt-keys/jsonfmt-release-signing.key`. On an SSD a deleted file cannot be wiped
reliably, which is one reason to use BitLocker and the restricted folder.

**7. Commit** the public key and the two install scripts (Conventional Commit, for example
`chore(release): add the release signing public key`) through a PR into `main`; `release-sign.yml` runs from `main` and compares against that
committed key.

Backup, rotation, revocation and compromise: [BUILD.md](../BUILD.md#release-signing-key-adr-0013)
and [packaging/release-signing/README.md](../packaging/release-signing/README.md).

## v0.3.0 preparation (Task 1138; version bumped, not tagged or published)

Prepared on 2026-12-16 on `feature/v0.3.0-development`; the version was bumped to **0.3.0** on
2026-12-17 (release-preparation change, ADR 0019: no release candidate required). Each step
below needs the maintainer's approval at the time, and Gates 1–4 are not approved by this
preparation.

**Files a version bump to 0.3.0 touches** (found with `git grep 0.2.1`; the remaining hits are
history, such as "from 0.2.1 the names…", or test data, and stay unchanged):

| File | Change |
|---|---|
| `Cargo.toml` | `[workspace.package] version = "0.3.0"` and the `jsonfmt-core` dependency `version = "0.3.0"` |
| `Cargo.lock` | the three workspace packages, via `cargo update --workspace --offline`; review that only those three lines change |
| `CHANGELOG.md` | `## [Unreleased]` → `## [0.3.0]: unreleased` (as for 0.2.1; dated after publication, per-release step 9), replacing the "Planned as … (not released …)" sentence; `[0.3.0]:` release link added |
| `README.md` | "Latest release" line, the direct-download table and its links (after publication only) |
| `docs/GUI.md` | the sidebar sketch shows `v0.2.1` in the About footer |
| `docs/MANUAL_QA.md` | A41 ("SyntaxDesk 0.2.1") and B7 (file version 0.2.1.0) |
| `docs/IMPLEMENTATION_STATUS.md` | history line and the 1138 row |

Derived automatically from `CARGO_PKG_VERSION`, so they need no edit: `jsonfmt --version`,
`jsonfmt-gui --version`, the About dialog, the Windows file version resource (`build.rs`), the
packager metadata and the asset names in `release.yml`. The upgrade test in `ci.yml` keeps
v0.2.1 as its baseline, because that is the latest *published* release.

**Draft release notes:** the `[Unreleased]` section of CHANGELOG.md, rendered by
`scripts/release-notes.sh` once it is renamed to `[0.3.0]`.

**Before the release tag** (in addition to Gates 1–2):

- ☑ PR #17 (`feature/v0.3.0-development`) and PR #18 merged; CI push run on `main` for
  `70e7b72` green, all jobs (run 50033755011): tests on Windows, Linux and macOS (Apple
  Silicon), packages for all four targets (macOS Intel on `macos-15-intel`: build, package and
  launch checks, not the full test suite), Windows installer with the upgrade from v0.2.1,
  MSRV, `cargo deny`. The earlier push run 49916051582 (`514fb9a`) failed on a test defect,
  fixed in PR #18.
- ☐ Version 0.3.0 merged to `main` and **its** CI push run green (the release workflows check
  this commit's own run).
- ☑ ADR 0017 and ADR 0018 accepted (2026-12-17).
- ☐ BENCHMARKS.md on Linux and macOS (Task 1076). CSV-import memory criterion approved
  (2026-12-17).
- ☐ MANUAL_QA.md sections A and D on Windows, macOS and Linux (1121–1125, 1128–1137), with the
  draft's packages (Gate 3, per-release step 5).
- ☑ Gate 4: OS code signing waived for v0.3.0 only
  ([approved waiver](#gate-4-waiver-for-v030-approved)); 1054/1055 stay open.
- ☑ 1117's placement: deferred to v0.4.0 (maintainer decision 2026-12-17; IMPLEMENTATION_STATUS.md).
- ☐ Upgrade evidence from v0.2.1 (1047, 1087; section B18/B19), only on disposable VMs or
  isolated user profiles, never on a machine with a real installation. Automated on Windows in
  CI (`installer (Windows)`); manual checks outstanding.
- ☐ Recommended: a dry run of `release.yml` (`gh workflow run release.yml --ref main -f
  version=0.3.0`) first, because its `build-linux`, `linux-host-checks` and `compliance` jobs
  have not run on GitHub yet (tasks 1126, 1127).

## v0.2.1-rc.1: creating and validating the first signed candidate

Prerequisites: Gate 1 green on `main` with the v0.2.1 changes, **including
`.github/workflows/release-sign.yml`** (GitHub starts a `workflow_run` workflow only from the
default branch, so it must be on `main` before the tag is pushed); the repository settings
above (environment, rulesets); the key set up and its public half committed
([above](#release-signing-key-setup-once-maintainer)); the
[v0.2.1 waiver](#gate-4-waiver-proposal-for-v021-approved) (approved 2026-12-06).

1. Push the tag ([Per release](#per-release) step 2): `git tag -a v0.2.1-rc.1 -m "JSON Formatter
   v0.2.1-rc.1" <commit-sha-on-main>`, `git push origin v0.2.1-rc.1`. Watch *Actions → Release*
   or `gh run watch <run-id> --repo ZuhaibSohail163/jsonfmt`. When **Release signing** reaches
   `sign`, check its summary and approve the `release` deployment (web UI: *Review
   deployments*).
2. All jobs green. Release: `prepare`; four `build` jobs including the installer tests, the clean
   `ubuntu:22.04` `.deb` test and the install-script end-to-end tests; `assemble` (12 files,
   provenance attested). Release signing: `gate`; `verify` (12 files, provenance of the 10
   packages for this tag and commit); `sign`; `draft` (14 files, draft created).
3. Download and check (Git Bash):
   ```bash
   gh release download v0.2.1-rc.1 --dir rc1 --repo ZuhaibSohail163/jsonfmt
   ls rc1 | wc -l                                   # 14
   openssl dgst -sha256 -verify packaging/release-signing/jsonfmt-release-signing.pub.pem \
     -signature rc1/SHA256SUMS.sig rc1/SHA256SUMS   # Verified OK (key from the repository)
   (cd rc1 && sha256sum --check SHA256SUMS)         # 10 x OK
   for f in $(cut -c67- rc1/SHA256SUMS); do gh attestation verify "rc1/$f" --repo ZuhaibSohail163/jsonfmt >/dev/null && echo "attested $f"; done
   bash scripts/verify-release-assets.sh rc1 0.2.1 --complete   # Windows: non-native checks SKIP
   ```
4. Install scripts against the candidate. A draft has no public download URL, so use the
   downloaded folder as the release source. The scripts still require the signature with
   their **embedded** key (do not set `JSONFMT_INSTALL_PUBLIC_KEY_FILE`):
   ```bash
   mkdir -p rcsrc && cp -R rc1 rcsrc/v0.2.1-rc.1
   JSONFMT_INSTALL_SOURCE="$PWD/rcsrc" sh install.sh --version 0.2.1-rc.1            # macOS / Linux
   ```
   ```powershell
   $env:JSONFMT_INSTALL_SOURCE = "$PWD\rcsrc"; .\install.ps1 -Version 0.2.1-rc.1      # Windows
   ```
   Run these on test machines or VMs (TESTING.md I7), not on a daily-use PC.
5. Gate 3 with these assets (TESTING.md I1–I7, C1–C3, 1–16; Linux X11 **and** Wayland), the
   upgrade from 0.2.0 on each OS, and the Gatekeeper/SmartScreen texts, recorded in a copy of
   [RC_TEST_RECORD.md](RC_TEST_RECORD.md).
6. Problems: fix on a branch and merge, optionally delete the draft (`gh release delete
   v0.2.1-rc.1 --repo ZuhaibSohail163/jsonfmt`, or *Edit → Delete*; the tag stays), and tag the
   new commit `v0.2.1-rc.2`. When the candidate is good, delete its draft and continue with
   step 7 of [Per release](#per-release) (final `v0.2.1` tag at the same commit).

## v0.2.1 release record (published 2026-12-06)

Recorded on 2026-12-16 from the public GitHub API, the workflow runs and the downloaded
signature files (read-only; nothing was changed on GitHub).

| Item | Result |
|---|---|
| Release | [v0.2.1](https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v0.2.1) "JSON Formatter v0.2.1", published 2026-12-06 11:22:02 UTC; marked *Latest* |
| Tag and commit | `v0.2.1` → `6261c242fb2c595e655f98ced9edb17e053b4b84` (merge of PR #13 on `main`); release target is the same full SHA |
| Assets | 14 = 10 packages + `SHA256SUMS` + `manifest.json` + `SHA256SUMS.sig` + `jsonfmt-release-signing.pub.pem`, with the new names (`jsonfmt-0.2.1-win-x64-setup.exe`, …; [BUILD.md](../BUILD.md#release-assets)) |
| Signature | `openssl dgst -sha256 -verify jsonfmt-release-signing.pub.pem -signature SHA256SUMS.sig SHA256SUMS` → `Verified OK` (2026-12-16); the published public key is byte-identical to `packaging/release-signing/jsonfmt-release-signing.pub.pem`, fingerprint `cafb5a516eaa3bf45702a07dc361bc1824189fa4cef64b1f5e8f8b3cac1280d6`; `SHA256SUMS` lists the 10 packages |
| Workflow runs | CI on `main` `6261c24`: 47636701278 ✓ · `Release` `v0.2.1-rc.1`: 47633318009 ✗ (fixed by PR #13) · `v0.2.1-rc.2`: 47637227261 ✓, signing 47639204794 ✓ · `Release` `v0.2.1`: 47640778690 ✓ (all four native builds, incl. the Windows NSIS and Linux `.deb` installer tests, the clean `ubuntu:22.04` `.deb` test and the `install.sh`/`install.ps1` end-to-end tests with this target's packages) · `Release signing` 47642693514 ✓ (gate, provenance, sign, 14-file draft) · `Publish release` 47643306649 ✓ |
| Left behind | the drafts `v0.2.1-rc.2` and `v0.2.0-rc.1` still exist (not deleted; housekeeping needs approval) |

**Not done (outstanding):** Gate 3 manual tests on every OS (TESTING.md I1–I7, C1–C3, 1–16),
including the one-step `irm | iex` form in a real interactive window and "Open Anyway" for a
browser-downloaded app on a real Mac (I7); an install-script upgrade from an earlier signed
release (first possible with the next release); the update check from installed packages
reporting a newer version. Tasks 1119 and 1120 therefore stay NEEDS REVIEW.

## v0.2.0 release record (published 2026-12-05)

Verified after publication on 2026-12-05 against the public GitHub API and the downloaded
assets (read-only; nothing was changed on GitHub).

| Item | Result |
|---|---|
| Release | [v0.2.0](https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v0.2.0) "JSON Formatter v0.2.0", published 2026-12-05 12:26:33 UTC; not a draft, not a pre-release; the only release of the repository |
| Tag and commit | `v0.2.0` → commit `d08946b053a789a1c6ba7758d85530bf5e2a9ec9` (merge of PR #10); release target is the same full SHA; `main` was at this commit |
| Version | 0.2.0 in `Cargo.toml`, `Cargo.lock`, `manifest.json` and every asset name; the released Windows binaries report `jsonfmt 0.2.0` / `jsonfmt-gui 0.2.0` |
| Release notes | identical to `scripts/release-notes.sh 0.2.0` at `d08946b` (CHANGELOG section + downloads, verification and unsigned-build sections) |
| Assets | 12 = 10 packages + `SHA256SUMS` + `manifest.json`; `verify-release-assets.sh --complete` confirms the set |
| Checksums | `sha256sum -c SHA256SUMS`: 10/10 OK; `manifest.json` matches `SHA256SUMS`; GitHub's per-asset digests match |
| Provenance | each of the 10 packages has 1 SLSA v1 build provenance attestation (Sigstore bundle) from `release.yml` run 47503665768, `refs/heads/main`, commit `d08946b`; `Publish release` ran `gh attestation verify` on every package before publishing. `SHA256SUMS` and `manifest.json` are not attested (by design: the attestation subjects are the files listed in `SHA256SUMS`) |
| Workflow runs | CI on `main` `d08946b`: 47497171976 ✓ · `Release` candidate: 47497483440 ✓ (draft) · `Release` 0.2.0: 47503665768 ✓ (draft) · `Publish release`: 47519556983 ✓ (`release` environment, steps: confirmation, draft check, asset re-verification, provenance, publish, tag check) |
| Update check | the released Windows CLI (`jsonfmt-cli-…-windows-msvc.zip`, extracted, not installed) ran `jsonfmt update --check` and `--json` against the live API: "JSON Formatter 0.2.0 is up to date", exit 0, channel stable, latest 0.2.0 |

**Cross-platform automated release validation (passed on native GitHub-hosted runners, run
47503665768; the same jobs passed in the candidate run 47497483440):**

| Target | Runner | Automated checks that passed |
|---|---|---|
| `x86_64-pc-windows-msvc` | `windows-latest` | release-profile tests; version metadata; CLI and portable archives; NSIS installer; asset verification with `--run --gui` (CLI smoke, GUI kept running 8 s); **installer test on a clean runner**: silent install, PATH entry, CLI smoke from a new shell, GUI start, reinstall without duplicate PATH entry, uninstall |
| `x86_64-unknown-linux-gnu` | `ubuntu-22.04` | release-profile tests; archives and `.deb`; asset verification with `--run --gui` under Xvfb; **`.deb` installer test**: install, `/usr/bin` binaries, GUI start under Xvfb, removal |
| `aarch64-apple-darwin` | `macos-15` | release-profile tests; CLI archive and `.dmg`; asset verification with `--run --gui`: disk image verified and mounted (licence-agreement handling), app bundle and `Info.plist` version, binary architecture, CLI smoke, GUI start |
| `x86_64-apple-darwin` | `macos-15-intel` | the same as Apple Silicon, natively on Intel |
| all | `ubuntu-24.04` (`assemble`) | `SHA256SUMS`, `manifest.json`, `--complete` verification of the 12 files, Linux assets run again, provenance attestations |

This confirms on native runners that the fixes for the second rc.1 attempt's failures work
(Windows installer-test helper, macOS `hdiutil` licence agreement, `.deb` mode check, Linux GUI
start after adding `libxkbcommon-x11-0` and `libx11-xcb1`; the Linux panic's exact cause was not
captured, so it stays "likely"). It is **automated** validation: GUI starts were checked for
"keeps running", not operated by a person.

**Local re-check on Windows 11 (2026-12-05, downloaded assets):** `verify-release-assets.sh
<dir> 0.2.0 --complete --run` (no `--gui`, so no window was opened): 46 passed, 8 skipped (the
`.dmg`, `.deb`, NSIS contents and non-Windows binaries need native tools), 5 failed. The 5
failures are a limitation of running the verifier on Windows, not of the assets: Git Bash cannot
keep the executable bit on extracted Linux/macOS binaries, while the archive listings show
`-rwxr-xr-x` for every one of them (that check passed). See post-release task 7.

**Not done (outstanding):** Gate 3 manual tests on every OS; `jsonfmt update` and the GUI
update dialog by hand on each OS (C2, step 16); exact SmartScreen/Gatekeeper texts (I3);
benchmarks per OS; `gh attestation verify` by a user (I1; done by the publish workflow, not
repeated locally because the GitHub CLI is not installed here); Homebrew and WinGet.

### Post-release tasks (v0.2.0)

1. **Gate 3 with the published packages** on Windows, macOS (Apple Silicon; Intel if available)
   and Linux (X11 and Wayland), recorded in a copy of [RC_TEST_RECORD.md](RC_TEST_RECORD.md):
   completes tasks 1035–1037, 1061, 1062, the manual parts of 1044, 1047, 1048 and 1063.
2. Benchmarks per OS in [BENCHMARKS.md](BENCHMARKS.md).
3. Confirm Dependabot alerts and decisions D1–D12 (Gate 0).
4. `Packaging manifests` workflow for 0.2.0 (separate approval), then Homebrew tap and WinGet
   submission (tasks 1049–1053, 1056); WinGet only after the signing decision (Contradictions
   §2 in IMPLEMENTATION_STATUS.md).
5. Before 2027-04-17: move the Linux release build off `ubuntu-22.04` (see "Known limitations"
   below) or decide a new glibc floor (D3). *Implemented 2026-12-16 as task 1126 (container
   build, floor unchanged); open until CI and a release dry run pass on GitHub.*
6. Signing (tasks 1054, 1055) before v0.3.0, then remove the Gate 4 waiver; automatic update
   installation (1117) depends on it.
7. Tooling, non-blocking: `verify-release-assets.sh` should report the extracted-file
   executable check as SKIP when it runs on Windows for Linux/macOS assets (the archive-mode
   check already covers it). **Fixed for 0.2.1** (uncommitted): SKIP under Git Bash on
   Windows; test in `scripts/test-release-signing.sh` (Windows-verified; the POSIX branch of
   that test runs in CI).
8. Wording, non-blocking: the published notes say "every release file is attested"; precisely,
   the 10 packages are, `SHA256SUMS` and `manifest.json` are not. Correct the CHANGELOG/notes
   template for the next release; the published v0.2.0 notes stay unchanged. **Fixed for
   0.2.1** (uncommitted): `scripts/release-notes.sh` names the 10 attested packages and the
   four release files that are not attested; the v0.2.0 release is untouched.
9. The first true upgrade test (0.2.0 → next version) is required from the next release on
   (Gate 3, tasks 1047, 1087).

## v0.2.0 release candidate (historical, as of 2026-12-04/05)

v0.2.0 is the first version published as packages. Its features (Tasks 1058–1063, 1100) and the
release tooling are merged into `main` (PR #4, PR #6). Automatic installation of updates is not
included (Task 1117). Status before publication, in addition to Gates 0–4 (☑ only with
evidence); items closed by the publication are updated with the 2026-12-05 evidence:

- [x] Version 0.2.0 in `Cargo.toml`/`Cargo.lock` and both binaries, checked by
      `scripts/check-version.sh`; CHANGELOG section `## [0.2.0]` present (heading changed to
      the release date after publication).
- [x] CI green on `main` after the PR #6 merge (`66948e3`; 9/9 jobs, reported by the maintainer
      2026-12-04).
- [x] Release tooling: manual `release.yml` (prepare → build → assemble → optional draft),
      separate `publish-release.yml`, archive/verification/version/notes scripts, CI job
      `release scripts`. All workflow actions are pinned to commit SHAs and run on Node 24,
      composite or Docker (checked 2026-12-04).
- [x] Release-candidate readiness pass (2026-12-04, uncommitted at the time of writing):
      README and user docs rewritten for the packaged release; macOS 15+ Gatekeeper procedure;
      Dependabot updates reviewed and applied (clap 4.6.10, serde 1.0.229, proc-macro2 1.0.107,
      quote 1.0.47; cargo-deny-action 2.1.5); repository settings and RC test record documented;
      security re-audit (IMPLEMENTATION_STATUS.md, "Re-audit before the release candidate").
- [x] **Windows x64 packages built and verified locally** with the workflow's commands
      (2026-12-04, Windows 11, Rust 1.99.1, cargo-packager 0.11.8, cargo-about 0.9.3; see the
      readiness report). Not installed locally (the installer changes the user PATH; the CI
      runner tests that).
- [x] **Feature freeze** (2026-12-04, approved by the maintainer). Last GUI changes: compact
      JSON and long lines wrap in both panes; toolbar, JSONPath row and status messages wrap in
      narrow windows; large-input preview 1 MiB (was 64 KiB), output preview 1 MiB (kept;
      previews are display-only). Larger previews and a virtualized viewer are v0.3.0 proposals
      (IMPLEMENTATION_STATUS.md, "v0.3.0 backlog"). Only release-blocking defects change code
      from here on.
- [x] **D21: the repository is public** (anonymous API access confirmed 2026-12-05).
- [x] Repository settings applied ([Repository settings](#repository-settings-once-repository-admin)),
      in particular the `release` environment (Gate 0 evidence above; Dependabot alerts still
      to confirm).
- [x] Gate 4 waiver approved (below), or signing set up.
- [x] `Release` workflow observed for all four targets: two failed `0.2.0-rc.1` attempts
      (runs 47429633268 and 47433765560, fixed in PR #9 and PR #10; IMPLEMENTATION_STATUS.md,
      "Defects"), then the
      candidate run 47497483440 and the final run 47503665768, both fully green at `d08946b`.
- [ ] **Outstanding:** Gate 3 on every platform, recorded in a copy of
      [RC_TEST_RECORD.md](RC_TEST_RECORD.md) (now with the published v0.2.0 packages). Before
      publication only launch, highlighting and one Format click were confirmed on Windows with
      a development build.
- [ ] **Partly done:** real update check. The released Windows CLI ran `jsonfmt update --check`
      and `--json` against the public API on 2026-12-05 (up to date, exit 0). Outstanding:
      macOS and Linux, the installed (not extracted) packages, and the GUI dialog (step 16, C2).
- [x] Provenance: `gh attestation verify` passed for every package in the `Publish release`
      run; each package has its attestation (public API, 2026-12-05). A user-side check with
      the GitHub CLI (I1) is part of Gate 3.
- [x] Publication: the maintainer reviewed the drafts and published v0.2.0 with `Publish
      release` (run 47519556983, `release` environment approval) on 2026-12-05.

Known limitations accepted for v0.2.0 (listed in the release notes):

- Not signed or notarized (Gate 4 waiver below).
- No Windows version resource in `jsonfmt.exe`/`jsonfmt-gui.exe` (BUILD.md, "Code signing":
  deferred; would need a build-dependency and build scripts).
- The Linux release build runs on `ubuntu-22.04` to keep the glibc 2.35 floor. GitHub deprecated
  that runner on 2026-09-17 and retires it on 2027-04-17 (brownouts from 2027-03-23); the next
  release after that needs a new approach (for example an older-glibc container on
  `ubuntu-24.04`) or a new floor (decision D3). *Update 2026-12-16 (task 1126, not yet run on
  GitHub):* the Linux build now runs in an `ubuntu:22.04` container on `ubuntu-24.04`
  (`release.yml` `build-linux` and `linux-host-checks`), with an automated glibc 2.35 check. `macos-15`/`macos-15-intel` are supported until
  2027-11-29; GitHub has said Intel macOS runners end with the macOS 15 image.

## Gate 4 waiver proposal for v0.2.0 (unsigned release)

**Status: APPROVED (2026-12-05, release owner).** Gate 4's signing requirement is waived for
v0.2.0 only. SHA-256 verification and build provenance attestations must remain in place; the
waiver covers no other gate.

| Field | Content |
|---|---|
| Release | v0.2.0 (candidates `v0.2.0-rc.N` and the final release) |
| Waived requirement | Gate 4 signing: Authenticode signature for the Windows executables and installer (Task 1055); Developer ID signature and notarization of the macOS app and disk image (Task 1054) |
| Reason | No Windows code-signing certificate (or Azure Trusted Signing account) and no Apple Developer Program membership exist; both are paid and have not been approved. The project should not delay its first release for them. |
| Affected platforms | Windows x64 (installer, portable and CLI archives); macOS Apple Silicon and Intel (disk images, CLI archives). Linux packages are not affected: unsigned `.deb` and archives are normal for downloads outside a repository. |
| Expected user-facing warnings | Windows: SmartScreen "Windows protected your PC" (*More info → Run anyway*), possibly a browser "not commonly downloaded" prompt. macOS: Gatekeeper blocks the first launch of the app and of a browser-downloaded CLI; on macOS 15+ only *System Settings → Privacy & Security → Open Anyway* allows it (Control-click → *Open* no longer works). Exact texts are recorded during RC testing (TESTING.md I3). |
| What protects users instead | **SHA-256 checksums** (`SHA256SUMS`, `manifest.json`; GitHub also shows each asset's digest): prove a download is intact and matches the release, but not who built it, because they come from the same page. **Build provenance attestations** (Sigstore, `gh attestation verify --repo ZuhaibSohail163/jsonfmt`): prove the file was built by this repository's `release.yml` from a specific commit; the publish workflow refuses assets without them. Both are documented in README, the release notes and TROUBLESHOOTING. |
| What signing and notarization would add | **Code signing** binds a file to a verified publisher identity that the operating system checks on every launch, and builds SmartScreen reputation. **Notarization** is Apple's automated malware scan of a signed build; Gatekeeper then opens the app without the override. Neither is replaced by checksums or attestations, which users must check themselves. |
| Residual risks | Users may skip verification and click through the warnings, which also trains them to ignore such warnings; a tampered download would not be stopped by the operating system; some organizations block unsigned software; the update check's instructions point to the same unsigned assets. |
| Mitigations | Verification steps first in every install instruction; warnings described exactly, with the instruction to allow only a verified file and never to disable SmartScreen or Gatekeeper globally; provenance attestations required by the publish workflow; HTTPS-only release links; no automatic update installation (Task 1117 requires origin-authenticated signatures first, ADR 0012). |
| Future plan | Revisit before v0.3.0: obtain an Authenticode certificate or Azure Trusted Signing and an Apple Developer ID, enable the prepared hooks in `release.yml` via secrets (Tasks 1054, 1055), then remove this waiver and the unsigned-build notes. |
| Approval | ☑ Approved by: Zuhaib Sohail (release owner and maintainer) · Date: 2026-12-05 · Accepted: unsigned Windows executables and installer, non-notarized macOS app and disk images, unsigned Linux packages, with the limitations above. Conditions: `SHA256SUMS`/`manifest.json` and build provenance attestations stay in place. |

## Gate 4 waiver proposal for v0.2.1 (approved)

**Status: APPROVED (2026-12-06, release owner).** Gate 4's operating-system signing requirement is
waived for v0.2.1 only (candidates and final release). Signed `SHA256SUMS`, trusted public-key
verification, package checksum verification and build provenance attestations remain
**mandatory**; the waiver covers no other gate, and no test or gate is completed by it. The
v0.2.0 waiver above did not carry over; this is a separate approval.

v0.2.1 adds protections, but none of them is the operating-system code signing that Gate 4
asks for. What each one is:

| Protection | In v0.2.1? | What it proves | Checked by | Does it stop OS warnings? |
|---|---|---|---|---|
| SHA-256 checksums (`SHA256SUMS`, `manifest.json`) | yes (as in 0.2.0) | a file is intact and is the one listed | the user, the install scripts, `publish-release.yml` | no |
| Signed `SHA256SUMS` (`SHA256SUMS.sig`, project release key, ADR 0013) | **new** | the list, and so every package in it, was signed with the JSON Formatter release key | the install scripts (embedded key) and users with `openssl` and the key from the repository; **not** the operating system | no |
| Build provenance attestations (Sigstore) | yes, for the 10 packages | a package was built by this repository's `release.yml` from a given commit | users with `gh attestation verify`, `publish-release.yml` | no |
| macOS ad-hoc code signature (`codesign -s -`) | **new** | the app bundle has not changed since it was sealed; no identity | macOS (integrity only) | no: Gatekeeper still blocks the first launch of a downloaded app; *Open Anyway* is expected to be offered instead of "damaged" (to be confirmed, TESTING.md I7) |
| Apple Developer ID signature + notarization (Task 1054) | **no** | a verified Apple developer published it and Apple scanned it | Gatekeeper on every launch | yes, on macOS |
| Windows Authenticode signature (Task 1055) | **no** | a verified publisher signed it | Windows, SmartScreen (reputation) | reduces SmartScreen warnings over time; not guaranteed |

| Field | Content |
|---|---|
| Release | v0.2.1 (candidates `v0.2.1-rc.N` and the final release) |
| Waived requirement | Gate 4 signing: Authenticode for the Windows executables and installer (Task 1055); Developer ID signature and notarization of the macOS app and disk images (Task 1054); platform-specific signing of the Linux packages |
| Affected platforms | Windows x64 (installer, portable and CLI archives: no Authenticode signature); macOS Apple Silicon and Intel (app and disk images with an ad-hoc signature only, no Developer ID signature, not notarized; CLI archives unsigned); Linux x86_64 (`.deb` and archives without platform-specific signing) |
| Reason | Unchanged from v0.2.0: no Windows code-signing certificate or Azure Trusted Signing account, no Apple Developer Program membership; both are paid and not approved |
| Expected user-facing warnings | Windows: SmartScreen "Windows protected your PC" (*More info → Run anyway*) for the installer and for programs from a downloaded `.zip`; possibly a browser download warning. The install script downloads with PowerShell, which sets no Mark of the Web, so SmartScreen is usually not shown on that path (to be confirmed, TESTING.md I7). macOS: Gatekeeper blocks the first launch of the browser-downloaded app and CLI (*System Settings → Privacy & Security → Open Anyway* on macOS 15+). With the install script, files downloaded by `curl` carry no quarantine mark, and removing a mark from the installed app is only done with the user's consent. Exact texts to be recorded in TESTING.md I3/I7 |
| What protects users instead | Signed `SHA256SUMS` checked by the install scripts **before** anything is extracted or run, against a key that comes from the repository, not from the release; SHA-256 checksums; provenance attestations required by `publish-release.yml`; the macOS ad-hoc integrity seal |
| Residual risks | The operating system does not check the release signature, so users who download by hand and skip verification are protected only by HTTPS; warnings may train users to click through; a leaked release key would let an attacker sign a malicious `SHA256SUMS` that old install scripts accept (mitigated by the `release` environment, reviewer approval, provenance attestations and the compromise procedure in BUILD.md); install scripts fetched from `main` are trusted on first use (the key and the script come from the same place: HTTPS to GitHub) |
| Mitigations | Download-and-review instructions first in README, INSTALL.md and the release notes; exact warning descriptions and "allow only a verified file, never disable SmartScreen or Gatekeeper"; key only in the `release` environment, used only in the `sign` job; no automatic update installation (Task 1117) |
| Future plan | Unchanged: Tasks 1054/1055 before v0.3.0, then remove the waiver |
| Mandatory conditions | Every v0.2.1 release (candidates and final) carries `SHA256SUMS.sig` that verifies against the committed public key (`packaging/release-signing/`, embedded in `install.sh` / `install.ps1`); the install scripts verify that signature and each package's SHA-256 before any change; `SHA256SUMS`/`manifest.json` checksums; build provenance attestations for the 10 packages, required by `release-sign.yml` and `publish-release.yml`. If any of these is missing or fails, the waiver does not apply and the release must not be published. |
| Approval | ☑ Approved by: Zuhaib Sohail (release owner and maintainer; GitHub `ZuhaibSohail163`) · Date: 2026-12-06 · Accepted: Windows binaries and installer without Authenticode signing; macOS app and disk images with ad-hoc signing but without Developer ID signing or notarization; Linux packages without platform-specific signing; with the limitations above. Conditions: the mandatory conditions above stay in place. Recorded from the maintainer's written approval in the development session. |

## Gate 4 waiver for v0.3.0 (approved)

**Status: APPROVED (2026-12-17, release owner).** Gate 4's operating-system code-signing
requirement is waived for **v0.3.0 only** (the final release and any `v0.3.0-rc.N`). It is a
new, separate approval: the v0.2.0 and v0.2.1 waivers did not carry over. It covers no other
gate and completes no test.

| Field | Content |
|---|---|
| Release | v0.3.0 (SyntaxDesk), final release and any candidates |
| Waived requirement | Gate 4 signing: Authenticode for the Windows executables and installer (Task 1055); Developer ID signature and notarization of the macOS app and disk images (Task 1054); platform-specific signing of the Linux packages |
| Affected platforms | Windows x64 (installer, portable and CLI archives: no Authenticode signature); macOS Apple Silicon and Intel (app and disk images with an ad-hoc signature only, not Developer ID-signed or notarized; CLI archives unsigned); Linux x86_64 (`.deb` and archives without platform-specific signing) |
| Reason | Unchanged since v0.2.0: no Windows code-signing certificate or Azure Trusted Signing account and no Apple Developer Program membership; both are paid and not approved. The v0.2.1 waiver's plan to sign before v0.3.0 was not carried out |
| What stays mandatory | Every v0.3.0 release carries `SHA256SUMS.sig` that verifies against the committed public key (`packaging/release-signing/`, embedded in `install.sh` / `install.ps1`); the install scripts verify that signature and each package's SHA-256 before any change; `SHA256SUMS` / `manifest.json` checksums; build provenance attestations for the 10 packages, required by `release-sign.yml` and `publish-release.yml`; signing and publication each approved by a `release` reviewer. If any of these is missing or fails, this waiver does not apply and the release must not be published |
| Expected user-facing warnings | As for v0.2.1: Windows SmartScreen "Windows protected your PC" (*More info → Run anyway*) for the installer and for programs from a downloaded `.zip`; macOS Gatekeeper blocks the first launch of a browser-downloaded app or CLI (*System Settings → Privacy & Security → Open Anyway* on macOS 15+). Described in README, TROUBLESHOOTING and the release notes ("Not code-signed by Apple or Microsoft", added by `scripts/release-notes.sh`) |
| Residual risks | As for v0.2.1: the OS does not check the release signature, so users who download by hand and skip verification rely on HTTPS; warnings may train users to click through; a leaked release key would let an attacker sign a malicious `SHA256SUMS` (mitigated by the `release` environment, reviewer approvals, provenance attestations and the compromise procedure in BUILD.md) |
| Future plan | Tasks 1054/1055 remain open and unscheduled. Signing is a prerequisite of automatic update installation (1117, deferred to v0.4.0); a release without OS signing after v0.3.0 needs its own written waiver |
| Approval | ☑ Approved by: Zuhaib Sohail (release owner and maintainer; GitHub `ZuhaibSohail163`) · Date: 2026-12-17 · Recorded from the maintainer's written instruction to prepare the release-specific OS code-signing waiver for v0.3.0 in the development session. Accepted: Windows binaries and installer without Authenticode signing; macOS app and disk images with ad-hoc signing but without Developer ID signing or notarization; Linux packages without platform-specific signing; with the mandatory conditions above |
