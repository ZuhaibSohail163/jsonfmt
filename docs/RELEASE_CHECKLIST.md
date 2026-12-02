# Release checklist and go/no-go gates (Tasks 1093, 1079)

A release is **release-ready** when every gate below is checked with evidence (a link to a CI
run, a screenshot or a note). It is **publicly released** only after the draft GitHub release
has been published by a maintainer. Package stores (Homebrew tap, WinGet) follow separately
and do not block the GitHub release.

Gate status legend: ☐ open · ☑ done (with evidence) · ⊘ waived (with written reason)

## Gate 0: repository settings (once; manual, needs repo admin)

- ☐ Branch protection on `main`: require PRs, require status checks `fmt + clippy`,
  `test (ubuntu-24.04)`, `test (windows-latest)`, `test (macos-latest)`,
  `headless CLI smoke (Linux)`, `MSRV (1.92) build`, `cargo-deny`; disallow force pushes (Task 1004/1006).
- ☐ Dependabot alerts and version updates enabled (`.github/dependabot.yml`).
- ☐ Decisions in [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md#decisions-to-confirm) confirmed.

## Gate 1: code quality (every release candidate)

- ☐ CI green on the release commit (all jobs above).
- ☐ `cargo deny check` clean, with no ignored advisories (or each ignore justified in `deny.toml`).
- ☐ No open P1 bugs; CHANGELOG / release notes drafted.
- ☐ Version bumped in `Cargo.toml` (`[workspace.package] version`); `Cargo.lock` updated and committed.

## Gate 2: release candidate build (`vX.Y.Z-rc.N` tag)

- ☐ `release.yml` succeeded for all four targets.
- ☐ Each target: tests, CLI smoke without display, CLI archive, desktop package, installer
  smoke test (Windows NSIS install/PATH/new-shell/GUI/reinstall/uninstall; Linux `.deb` + Xvfb
  GUI launch + removal; macOS `.app` CLI + GUI launch).
- ☐ `SHA256SUMS` and `manifest.json` generated and re-verified in the workflow; spot-check
  one asset locally (`sha256sum -c --ignore-missing SHA256SUMS`).
- ☐ `jsonfmt --version` of every CLI asset prints `jsonfmt X.Y.Z` (checked in workflow).
- ☐ Release assets contain both binaries (installer/app/deb) and the CLI archive contains only
  `jsonfmt`, LICENSE, README.md, CLI.md, THIRD-PARTY-NOTICES.html.

## Gate 3: manual verification (per OS, record results in TESTING.md)

- ☐ Windows 11: [manual GUI smoke test](TESTING.md#manual-gui-smoke-test) steps 1–10;
  `scripts/smoke-cli.ps1` in a **new** PowerShell after installing.
- ☐ macOS (Apple Silicon; Intel if available): GUI smoke steps 1–10; CLI smoke from the app bundle.
- ☐ Linux (Ubuntu 22.04+): GUI smoke steps 1–10 on X11 and Wayland; `scripts/smoke-cli.sh jsonfmt`.
- ☐ Benchmarks recorded per OS in [BENCHMARKS.md](BENCHMARKS.md); thresholds pass.
- ☐ Clean-machine upgrade from the previous release (from v0.1.1 onwards; v0.1.0 has no predecessor).

## Gate 4: security and legal

- ☐ No network access added (search: `reqwest|ureq|hyper|TcpStream` must be absent from
  non-dev dependencies, i.e. `cargo tree -e normal`).
- ☐ THIRD-PARTY-NOTICES.html regenerated for this lockfile and included in every package.
- ☐ Signing (when certificates exist): macOS notarized DMG passes Gatekeeper on a clean Mac
  (Task 1054); Windows binaries and installer have a valid Authenticode signature with the
  correct publisher (Task 1055). Until then: ⊘ waived, with the unsigned-build note in
  README/TROUBLESHOOTING.

## Go / no-go

v0.1.0 may be marked **release-ready** only if gates 1–4 have no open ☐ for the GUI **and** the
CLI on every declared target. Then:

1. Review the draft release created by `release.yml`. Paste release notes, including known
   limitations and the unsigned-build note if applicable.
2. A maintainer publishes the draft. This is the only manual publishing action, and it needs
   explicit approval.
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
   **patch** version (never reuse a version number), and tag `vX.Y.(Z+1)-rc.1` → run Gates 1–3
   (a reduced Gate 3 is acceptable: the affected OS plus a smoke test on the others).
4. **Publish** `vX.Y.(Z+1)` through the normal go/no-go steps, then update the tap and WinGet.
5. **Record** a short post-mortem in the release notes.

Testable dry run: tag `v0.1.0-rc.99` on a throwaway commit, let `release.yml` create the draft,
then delete the draft and the tag. This exercises steps 3–4 without publishing anything.

## v0.1.0 status

See [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md#release-by-release-summary). As of
2026-11-21 the code is **not yet release-ready**: Gate 0, Gate 2 (no tag built yet) and the
macOS/Linux parts of Gate 3 are open, and signing (Gate 4) is waiting on certificates.

## v0.2.0 release candidate

v0.2.0 features (Tasks 1058–1062) and the GUI error type (Task 1100) are implemented on
`feature/v0.2.0`. Update checking (Task 1063) was deferred to v0.3.0 (D18); v0.2.0 is offline.
Before tagging `v0.2.0-rc.1`, in addition to Gates 0–4:

- [x] Decisions D16 (diff exit code 6), D17 (ADRs 0010/0011 accepted), D18 (update checking
      deferred to v0.3.0) and D19 (RFC 9535 JSONPath) made on 2026-12-02.
- [x] Version prepared: `[workspace.package] version = "0.2.0"` and the `jsonfmt-core`
      dependency version in `Cargo.toml`; workspace entries in `Cargo.lock`. Packaging templates
      use `@VERSION@` and need no edit. `release.yml` checks that the tag matches this version.
- [x] `cargo deny check` clean locally (2026-12-02) after replacing the yanked
      `pin-project-lite` 0.2.17 with 0.2.19.
- [ ] CI green on Linux, Windows and macOS, including the `cargo-deny` job that failed on
      `f7ced0c` (not yet observed for the new commits).
- [ ] Manual GUI smoke test on each OS, steps 1–15 of [TESTING.md](TESTING.md#manual-gui-smoke-test),
      in the light and dark themes. On Windows only launch, highlighting and one Format click
      were confirmed; everything interactive is open (IMPLEMENTATION_STATUS.md, "GUI interaction
      attempt").
- [ ] Release notes from [CHANGELOG.md](../CHANGELOG.md) (section 0.2.0).
- [ ] Tag `v0.2.0-rc.1` and review the draft release (release action; not done).

Nothing in Phase 4 or the closeout changed packaging, signing, publishing or the release workflow.
