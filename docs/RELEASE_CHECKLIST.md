# Release checklist and go/no-go gates (Tasks 1093, 1079)

A release is **release-ready** when every gate below is checked with evidence (a link to a CI
run, a screenshot or a note). It is **publicly released** only after the draft GitHub release
has been published by a maintainer. Package stores (Homebrew tap, WinGet) follow separately
and do not block the GitHub release.

Gate status legend: ☐ open · ☑ done (with evidence) · ⊘ waived (with written reason)

## Gate 0: repository settings (once; manual, needs repo admin)

- ☐ Branch protection on `main`: require PRs, require status checks `fmt + clippy`,
  `test (ubuntu-24.04)`, `test (windows-latest)`, `test (macos-latest)`,
  `headless CLI smoke (Linux)`, `release scripts (Linux CLI archive)`, `MSRV (1.92) build`,
  `cargo-deny`; disallow force pushes (Task 1004/1006).
- ☐ Dependabot alerts and version updates enabled (`.github/dependabot.yml`).
- ☐ Decisions in [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md#decisions-to-confirm) confirmed.

## Gate 1: code quality (every release candidate)

- ☐ CI green on the release commit (all jobs above).
- ☐ `cargo deny check` clean, with no ignored advisories (or each ignore justified in `deny.toml`).
- ☐ No open P1 bugs; CHANGELOG / release notes drafted.
- ☐ Version bumped in `Cargo.toml` (`[workspace.package] version`); `Cargo.lock` updated and committed.

## Gate 2: release candidate build (manual `Release` workflow, version `X.Y.Z-rc.N`)

- ☐ `release.yml` succeeded: `prepare`, `build` for all four targets, `assemble` (and `draft`
  if requested). Link the run.
- ☐ Each target: release-profile tests, `--version` of both binaries, CLI archive, portable
  archive (Windows, Linux), desktop package, `verify-release-assets.sh --run --gui` on the
  native runner, installer test (Windows NSIS install/PATH/new shell/GUI/reinstall/uninstall;
  Linux `.deb` install + Xvfb GUI launch + removal; macOS `.dmg` mounted, app binaries run and
  GUI launched by the verifier).
- ☐ `assemble`: `SHA256SUMS` and `manifest.json` generated and `--complete` verification passed
  (exactly the 12 files in [BUILD.md](../BUILD.md#release-assets)). Spot-check one asset after
  downloading (`sha256sum --check --ignore-missing SHA256SUMS`).
- ☐ Contents as specified in [BUILD.md](../BUILD.md#release-assets): installers, disk images
  and portable archives hold both binaries. CLI archives hold only `jsonfmt`, LICENSE,
  README.md, CLI.md and THIRD-PARTY-NOTICES.html.

## Gate 3: manual verification (per OS, record results in TESTING.md)

- ☐ Windows 11: [manual GUI smoke test](TESTING.md#manual-gui-smoke-test) steps 1–10;
  `scripts/smoke-cli.ps1` in a **new** PowerShell after installing.
- ☐ macOS (Apple Silicon; Intel if available): GUI smoke steps 1–10; CLI smoke from the app bundle.
- ☐ Linux (Ubuntu 22.04+): GUI smoke steps 1–10 on X11 and Wayland; `scripts/smoke-cli.sh jsonfmt`.
- ☐ Benchmarks recorded per OS in [BENCHMARKS.md](BENCHMARKS.md); thresholds pass.
- ☐ Clean-machine upgrade from the previous release (from v0.1.1 onwards; v0.1.0 has no predecessor).

## Gate 4: security and legal

- ☐ Network access only as approved (ADR 0012): `tests/architecture.rs` passes, so the only HTTP
  client is `ureq` + rustls in `jsonfmt-core` infrastructure, used only by the user-initiated
  update check. `cargo tree -e normal` shows no other HTTP/TLS crate, and PRIVACY.md matches
  the behavior.
- ☐ THIRD-PARTY-NOTICES.html regenerated for this lockfile and included in every package.
- ☐ Signing (when certificates exist): macOS notarized DMG passes Gatekeeper on a clean Mac
  (Task 1054); Windows binaries and installer have a valid Authenticode signature with the
  correct publisher (Task 1055). Until then: ⊘ waived, with the unsigned-build note in
  README/TROUBLESHOOTING.

## Go / no-go

v0.1.0 may be marked **release-ready** only if gates 1–4 have no open ☐ for the GUI **and** the
CLI on every declared target. Then:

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

## v0.1.0 status

See [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md#release-by-release-summary). As of
2026-11-21 the code is **not yet release-ready**: Gate 0, Gate 2 (no tag built yet) and the
macOS/Linux parts of Gate 3 are open, and signing (Gate 4) is waiting on certificates.

## Creating and publishing a release

Nothing below runs automatically. Pushing a branch or a tag never builds or publishes a release.

**Once (repository admin):**

1. *Settings → Environments → New environment* `release`: add **required reviewers**.
   *Prevent self-review* needs a second maintainer, so leave it off if you are the only one.
   Under *Deployment branches and tags* select `main` only. `publish-release.yml` waits here
   for approval.
2. Add `release scripts (Linux CLI archive)` to the required status checks of `main` (Gate 0).
3. The `release` environment is only an approval gate; no secrets are needed. Signing secrets
   are added later, after the signing decision.

**Per release** (web UI: *Actions → workflow → Run workflow*; or the `gh` commands shown):

1. Merge the release-preparation PR into `main` once CI is green.
2. **Release candidate:** run `Release` on `main` with version `X.Y.Z-rc.1` and `create_draft`
   ticked.
   `gh workflow run release.yml --ref main -f version=0.2.0-rc.1 -f create_draft=true`, then `gh run watch`.
3. Check the run: `prepare`, four `build` jobs and `assemble` are green, and the summary lists 10
   checksums. Open the draft (*Releases*; drafts are visible only to collaborators) and download
   the assets for each OS: `gh release download v0.2.0-rc.1 --dir rc1`. Verify the checksums,
   then run Gate 3 (GUI smoke steps 1–16, CLI smoke) **with these assets**. Record the results
   in TESTING.md.
4. Problems: fix them on a branch and merge. Delete the draft (`gh release delete v0.2.0-rc.1`;
   a draft has no tag), then repeat with `-rc.2`. When the candidate is good, delete its draft
   too, unless you deliberately want a public pre-release.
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
   steps 3–5). Change the CHANGELOG heading `## [X.Y.Z]: unreleased` to the release date in a
   follow-up commit.

## v0.2.0 release candidate

v0.2.0 features (Tasks 1058–1062) and the GUI error type (Task 1100) are merged into `main`
(PR #4). A user-initiated update check (Task 1063, D20, ADR 0012) was added on
`release/v0.2.0-preparation` (2026-12-03), together with the release tooling. Automatic
installation is not included (Task 1117). Status, in addition to
Gates 0–4:

- [x] Decisions D16–D19 made (2026-12-02). Version 0.2.0 in `Cargo.toml`/`Cargo.lock`,
      checked by `scripts/check-version.sh`; CHANGELOG section `## [0.2.0]` present.
- [x] CI green on `main` after the PR #4 merge (reported by the maintainer, 2026-12-03).
- [x] Release tooling: manual `release.yml` (prepare → build → assemble → optional draft),
      separate `publish-release.yml`, archive/verification/version/notes scripts, and the CI
      job `release scripts`.
- [x] **Windows x64 assets built and verified locally** (2026-12-03, Windows 11, Rust 1.99.1,
      cargo-packager 0.11.8, cargo-about 0.9.3). This used the same commands as the workflow,
      from the working tree of `release/v0.2.0-preparation`. Checked: CLI zip, portable zip
      and NSIS installer; 22 verifier checks passed (contents, extraction, architecture, PE
      subsystem, `--version` 0.2.0 of both binaries, CLI smoke from both archives, 8 s GUI
      launch). Also: checksums (bash and PowerShell `Get-FileHash`), and installer version
      0.2.0 with both binaries and the PATH sections (generated NSIS script). The installer
      was **not installed** locally because it changes the user PATH; that test runs on the
      CI runner.
- [ ] `Release` workflow run observed for all four targets (needs this branch merged; never run yet).
- [ ] Linux x86_64 and macOS (arm64, x86_64) assets: built and verified **only** by that run;
      nothing was built for them locally.
- [ ] Manual GUI smoke test steps 1–16 on each OS with the candidate's assets, light and dark
      themes ([TESTING.md](TESTING.md#manual-gui-smoke-test)). On Windows only launch,
      highlighting and one Format click have been confirmed so far.
- [ ] **D21: the repository must be public** before the candidate. It is private today: the
      GitHub API answers 404, so public downloads, `jsonfmt update` and free provenance
      attestations would all fail.
- [x] ADR 0012 (update checking) reviewed against the code and accepted (2026-12-03).
- [x] Pre-publication security audit (2026-12-03): no secrets, keys or credential files in any
      reachable commit; see IMPLEMENTATION_STATUS.md, section "Security audit before public visibility".
- [x] Update check implemented and tested locally (2026-12-03): mock-server and fixture tests;
      no network for other commands; installation detection on real Windows layouts; release
      build ignores the debug test endpoint. A request to the real API returned 404 (private
      repository).
- [ ] After the candidate is published as a pre-release (or the final release):
      `jsonfmt update --check --pre` / `--check` against it on each OS, and the GUI dialog
      (TESTING.md step 16).
- [ ] Provenance: the `assemble` job's attestations exist, and `gh attestation verify` passes
      for one downloaded asset.
- [ ] `release` environment with required reviewers (admin; see above).
- [ ] Signing decision for v0.2.0: ship unsigned with the documented warnings (Gate 4 ⊘ with a
      written reason), or wait for certificates (Tasks 1054, 1055).
- [ ] Candidate draft reviewed, final draft reviewed, **publication explicitly approved**.
