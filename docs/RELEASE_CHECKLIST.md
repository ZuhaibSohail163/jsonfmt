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

## Gate 2: release candidate build (manual `Release` workflow, version `X.Y.Z-rc.N`)

- ☑ `release.yml` succeeded: `prepare`, `build` for all four targets, `assemble` (and `draft`
  if requested). Link the run. *Candidate:* run 47497483440; *final 0.2.0:* run 47503665768
  (every job and step green; installer steps ran on their platforms).
- ☑ Each target: release-profile tests, `--version` of both binaries, CLI archive, portable
  archive (Windows, Linux), desktop package, `verify-release-assets.sh --run --gui` on the
  native runner, installer test (Windows NSIS install/PATH/new shell/GUI/reinstall/uninstall;
  Linux `.deb` install + Xvfb GUI launch + removal; macOS `.dmg` mounted, app binaries run and
  GUI launched by the verifier).
- ☑ `assemble`: `SHA256SUMS` and `manifest.json` generated and `--complete` verification passed
  (exactly the 12 files in [BUILD.md](../BUILD.md#release-assets)). Spot-check one asset after
  downloading (`sha256sum --check --ignore-missing SHA256SUMS`): all 10 packages re-checked
  after publication.
- ☑ Contents as specified in [BUILD.md](../BUILD.md#release-assets): installers, disk images
  and portable archives hold both binaries. CLI archives hold only `jsonfmt`, LICENSE,
  README.md, CLI.md and THIRD-PARTY-NOTICES.html.

## Gate 3: manual verification (per OS, with the candidate's downloaded packages)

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
  (for v0.2.0: [approved waiver](#gate-4-waiver-proposal-for-v020-unsigned-release)), with the
  unsigned-build notes in README, TROUBLESHOOTING and the release notes.

## Go / no-go

A version may be marked **release-ready** only if gates 1–4 have no open ☐ (each item done or
waived in writing) for the GUI **and** the CLI on every declared target. Then:

1. Review the draft release created by `release.yml` (with `create_draft`). Its notes come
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
   **patch** version (never reuse a version number), and run the `Release` workflow with
   `X.Y.(Z+1)-rc.1` → run Gates 1–3
   (a reduced Gate 3 is acceptable: the affected OS plus a smoke test on the others).
4. **Publish** `vX.Y.(Z+1)` through the normal go/no-go steps, then update the tap and WinGet.
5. **Record** a short post-mortem in the release notes.

Testable dry run: run the `Release` workflow on a throwaway branch with version
`X.Y.Z-rc.99` and `create_draft` ticked, then delete the draft. A draft creates no tag, so
nothing else needs cleaning up. This exercises steps 3–4 without publishing anything.

## v0.1.0 (historical)

v0.1.0 was never tagged or published; its scope is included in v0.2.0, the first version
published as packages. Release-by-release history:
[IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md#release-by-release-summary).

## Creating and publishing a release

Nothing below runs automatically. Pushing a branch or a tag never builds or publishes a release.

### Repository settings (once, repository admin)

These need a **public** repository on the free plan (environment reviewers and free provenance
attestations are not available for private repositories on the free plan). Configure them
right after making the repository public and **before** the first `Publish release` run: if the
`release` environment does not exist, GitHub creates it on first use **without** a reviewer.

1. **Environment** – *Settings → Environments → New environment* `release`:
   - *Required reviewers*: add yourself (and any co-maintainer). Leave *Prevent self-review*
     **off** while you are the only maintainer, otherwise nobody could approve. The approval is
     still a separate, deliberate click after the typed `publish <tag>` confirmation.
   - *Deployment branches and tags*: *Selected branches and tags* → add the branch rule `main`.
   - No environment secrets (signing secrets come later, after an approved signing decision).
2. **Protect `main`** – *Settings → Rules → Rulesets → New branch ruleset* (or *Branches →
   Add classic branch protection rule*), target the default branch, enforcement *Active*:
   - *Restrict deletions* and *Block force pushes*: on.
   - *Require a pull request before merging*: on; *Required approvals*: **0** while you are the
     only maintainer (GitHub does not let you approve your own PR, so 1 would block every
     merge). Raise it to 1 when a second maintainer exists.
   - *Require status checks to pass*: the eight checks listed in Gate 0, typed exactly as shown
     (they appear in the picker after one CI run). Do not add `coverage (informational)`.
   - *Bypass list*: empty.
3. **Protect release tags** – *Rulesets → New tag ruleset*, target `v*`: *Restrict updates*,
   *Restrict deletions* and *Block force pushes* on; leave *Restrict creations* off, because
   `Publish release` creates the tag when it publishes the draft.
4. **Actions** – *Settings → Actions → General*:
   - *Workflow permissions*: *Read repository contents and packages permissions*; leave
     *Allow GitHub Actions to create and approve pull requests* off. The workflows request
     write access themselves, only in the jobs that need it.
   - *Fork pull request workflows from outside collaborators*: *Require approval for all
     external contributors*. (CI uses `pull_request`, never `pull_request_target`, so fork
     PRs get a read-only token and no secrets.)
   - *Actions permissions*: allow all actions, or only the ones used; if offered, turn on
     *Require actions to be pinned to a full-length commit SHA* (every workflow already does).
5. **Security** – *Settings → Advanced Security* (or *Code security*): Dependabot alerts and
   security updates, secret scanning and push protection, and private vulnerability reporting:
   on (all free for public repositories).
6. Attestations need no setting: `release.yml` requests `id-token: write` and
   `attestations: write` only in its `assemble` job.

Pushing a branch or a tag never starts `release.yml` or `publish-release.yml`: both have only a
`workflow_dispatch` trigger, and only users with write access can start them.

**Per release** (web UI: *Actions → workflow → Run workflow*; or the `gh` commands shown):

1. Merge the release-preparation PR into `main` once CI is green.
2. **Release candidate:** run `Release` on `main` with version `X.Y.Z-rc.1` and `create_draft`
   ticked.
   `gh workflow run release.yml --ref main -f version=0.2.0-rc.1 -f create_draft=true`, then `gh run watch`.
3. Check the run: `prepare`, four `build` jobs and `assemble` are green, and the summary lists 10
   checksums. Open the draft (*Releases*; drafts are visible only to collaborators) and download
   the assets for each OS: `gh release download v0.2.0-rc.1 --dir rc1`. Verify the checksums
   and attestations, then run Gate 3 (TESTING.md steps I1–I6, C1–C3, 1–16) **with these
   assets**, recording the results in a copy of [RC_TEST_RECORD.md](RC_TEST_RECORD.md).
4. Problems: fix them on a branch and merge. Delete the draft (`gh release delete v0.2.0-rc.1`;
   a draft has no tag), then repeat with `-rc.2`. When the candidate is good, delete its draft
   too, unless you deliberately want a public pre-release (publishing it creates the tag
   `v0.2.0-rc.1`, which then stays). A failed run publishes nothing: if it failed before the
   `draft` job, just run it again; if a draft was created but the asset check failed, delete
   that draft first (the `draft` job refuses to touch an existing release).
5. **Final:** run `Release` on `main`, **at the same commit as the verified candidate**, with
   version `X.Y.Z` and `create_draft`: `gh workflow run release.yml --ref main -f version=0.2.0 -f create_draft=true`.
   The binaries are rebuilt from the same commit and lockfile, and the workflow repeats every
   automated check. Spot-check one download per OS (checksum, `jsonfmt --version`, GUI start).
6. Review the draft: 12 assets, title, notes (edit if needed), *Set as a pre-release* unticked,
   target = the intended commit.
7. **Publish (needs explicit approval):** run `Publish release` on `main` with tag `vX.Y.Z` and
   confirm `publish vX.Y.Z`:
   `gh workflow run publish-release.yml --ref main -f tag=v0.2.0 -f "confirm=publish v0.2.0"`.
   The run waits until a `release` reviewer approves it. It then re-downloads and re-verifies
   the assets and publishes, which creates the tag. Alternative: *Edit draft → Publish
   release* in the web UI, after the same review.
8. After publishing: download one asset from the public page and verify it against
   `SHA256SUMS`. Then run the `Packaging manifests` workflow, a separate approval (Go/no-go
   steps 3–5). Change the CHANGELOG heading `## [X.Y.Z]: unreleased` to
   `## [X.Y.Z] - YYYY-MM-DD` (the publication date) in a follow-up commit.

Never create or push a `vX.Y.Z` tag by hand: it starts nothing, and a tag at a different commit
makes `release.yml` and `publish-release.yml` refuse to continue.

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
   below) or decide a new glibc floor (D3).
6. Signing (tasks 1054, 1055) before v0.3.0, then remove the Gate 4 waiver; automatic update
   installation (1117) depends on it.
7. Tooling, non-blocking: `verify-release-assets.sh` should report the extracted-file
   executable check as SKIP when it runs on Windows for Linux/macOS assets (the archive-mode
   check already covers it).
8. Wording, non-blocking: the published notes say "every release file is attested"; precisely,
   the 10 packages are, `SHA256SUMS` and `manifest.json` are not. Correct the CHANGELOG/notes
   template for the next release; the published v0.2.0 notes stay unchanged.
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
  `ubuntu-24.04`) or a new floor (decision D3). `macos-15`/`macos-15-intel` are supported until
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
