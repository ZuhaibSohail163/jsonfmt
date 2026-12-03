# 0012. Update checking: user-initiated check, manual installation

- **Status:** Accepted (design approved by the maintainer 2026-12-03; the implementation on
  `release/v0.2.0-preparation` was audited against every point below the same day). Supersedes
  item 6 of ADR 0011 and decision D18.
- **Date:** 2026-12-03
- **Related:** task 1063 (check), task 1117 (automatic installation, v0.3.0); ADR 0003 (layers),
  0007 (CLI/GUI), 0009 (dependencies), 0010 (GUI errors); [SPEC.md §10](../../SPEC.md#10-update-checking-task-1063),
  [PRIVACY.md](../../PRIVACY.md)

## Context

The maintainer asked for `jsonfmt update --check`, `jsonfmt update` and *Help → Check for
updates* in v0.2.0, the first public release, which had been planned as fully offline (D18).
The constraints were: no background checks or telemetry, no document data on the network, no
installation without explicit confirmation, and no unsafe executable replacement.

The groundwork from Phase 4 already contained the pure rules (`domain::update`: SemVer,
channels, a defensive reader for the GitHub release list) and the `ReleaseSource` port.

## Decision

1. **One approved HTTP client, in one place.** `ureq` 3 with rustls (`ring` provider) and the
   bundled Mozilla roots (`webpki-roots`): it is synchronous, which matches the worker-thread
   model, and has no async runtime or OpenSSL. It is a direct dependency of `jsonfmt-core`
   only, and is used only in `infrastructure/update.rs`. `GithubReleaseSource` is constructed
   only by `composition::update_checker`, and the front ends call that only from
   `jsonfmt-cli/src/update.rs` and the GUI's `CheckForUpdates` effect. `tests/architecture.rs`
   enforces all of this and still bans every other HTTP/TLS crate.
2. **User-initiated only.** No startup or background check, so no setting is needed and none
   is stored. Pre-releases are opt-in for each check (`--pre`, a dialog checkbox).
3. **Everything from the network is untrusted.** HTTPS only (redirects too), a 10 s limit,
   status and content type checked, 2 MiB limit. URLs must belong to this repository's
   releases, names use a safe alphabet, and text loses control characters (SPEC §10).
4. **The domain plans, it never acts.** `UpdateReport` combines the release list with the
   detected installation method and platform. It yields the matching asset (or package-manager
   command, or release page) and numbered manual steps. Installation detection reads only file
   metadata and dpkg file lists (infrastructure). The classification is pure (domain).
5. **No automatic installation in v0.2.0.** The only way to authenticate a downloaded update
   would be the release's own `SHA256SUMS`, which comes from the same source as the asset and
   so proves integrity, not origin. The assets are not Authenticode-signed or notarized. In-app
   Sigstore verification of GitHub attestations would add a large, young dependency tree.
   Verified 2026-12-03: certificate verification is never disabled. Self-signed, expired,
   wrong-host and untrusted-root certificates are rejected (badssl.com test endpoints).
   Replacing a running executable also differs per OS, and must not touch files owned by
   dpkg, Homebrew or WinGet. So jsonfmt shows the download link, GitHub's SHA-256 and the
   steps; the browser downloads and the user installs. Automatic installation is task 1117
   (v0.3.0) and needs at least an origin-authenticating signature checked against a key or
   identity built into the program.
6. **Provenance for manual verification.** The release workflow attests every asset listed in
   `SHA256SUMS` (`actions/attest-build-provenance`), and the publish workflow refuses assets
   without a valid attestation from `release.yml`. Users can run `gh attestation verify`.
7. **CLI contract.** `jsonfmt update [--check] [--pre] [--json]` exits 0 when the check
   completed (also when an update exists; scripts read `update_available` from `--json`) and 3
   when it failed (reusing the I/O category; no new exit code).

## Consequences

- The CLI binary grows by the TLS stack (Windows x64 release build: from about 1 MB to 3.2 MB). `cargo deny` stays clean: the licenses
  (MIT/Apache-2.0/ISC, CDLA-Permissive-2.0 for the root store) are already allowed.
- The bundled root store ignores system-installed CAs. TLS-intercepting corporate proxies make
  the check fail with a TLS error (documented in TROUBLESHOOTING.md). Switching to the platform
  verifier is a later option.
- Update checks only work against a **public** repository. The anonymous API answers 404 for
  a private one, and provenance attestations are free only for public repositories.
- Tests never use the internet. Debug builds accept a loopback test endpoint
  (`JSONFMT_UPDATE_URL`, `JSONFMT_UPDATE_TIMEOUT_MS`); release builds compile this out, so the
  CLI's update integration tests skip themselves under `cargo test --release`.
