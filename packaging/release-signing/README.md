# Release signing key (public half)

`jsonfmt-release-signing.pub.pem` in this folder is the public key of the JSON Formatter release
signing key (ECDSA P-256, [ADR 0013](../../docs/architecture/decisions/0013-release-signing-and-install-scripts.md)).
From version 0.2.1, every release's `SHA256SUMS` is signed with the private key
(`SHA256SUMS.sig`). `install.sh` and `install.ps1` contain a copy of this public key and
install only releases whose signature it verifies.

The rename to SyntaxDesk (v0.3.0, ADR 0016) does not change this key. Its label stays
"JSON Formatter release key" on purpose: install scripts already in use, and anyone who wrote
down the fingerprint below, verify SyntaxDesk releases with the same key. Changing the key
itself requires a rotation (below), never a rename.

Fingerprint (SHA-256 of the DER-encoded public key; key created 2026-12-06):

```text
cafb5a516eaa3bf45702a07dc361bc1824189fa4cef64b1f5e8f8b3cac1280d6
```

Check it with `openssl pkey -pubin -in jsonfmt-release-signing.pub.pem -outform DER | sha256sum`
(on Windows in Git Bash, which includes `openssl`).

- The private key exists only as the secret `JSONFMT_RELEASE_SIGNING_KEY` of the GitHub
  **`release` environment** (required reviewer, `main` only; used only by the `sign` job of
  `release-sign.yml`, which runs from `main`; ADR 0014) and in the maintainer's encrypted offline backup. It is never committed,
  printed or attached to a release.
- Create the key, or rotate it, with `bash scripts/release-signing-key.sh` (exact steps:
  [RELEASE_CHECKLIST.md](../../docs/RELEASE_CHECKLIST.md#release-signing-key-setup-once-maintainer)).
  That script also updates the copies in `install.sh` and `install.ps1`;
  `scripts/test-install.sh`, `scripts/test-install.ps1` and the release workflow fail if they
  differ from this file.
- The copy of this file attached to each release is for reference only. Verify against this
  file in the repository (or the key in the install scripts), never only against the copy that
  came with the download. Manual steps:
  [docs/INSTALL.md](../../docs/INSTALL.md#verify-a-download-by-hand).

## Backup, rotation, revocation, compromise

- **Backup:** one passphrase-encrypted copy (`openssl pkey -aes256`) in two offline places;
  the passphrase is kept separately in a password manager. Check the backup by deriving the
  public key from it and comparing it with this file. Losing every copy means a rotation.
- **Rotation:** `scripts/release-signing-key.sh <new path> --rotate`, replace the environment
  secret, commit the new public key and both scripts, announce it in the release notes. Install
  scripts downloaded earlier reject releases signed with the new key, so users must fetch the
  script again. Old releases stay verifiable with the old key from Git history.
- **Revocation:** there is no revocation list. Deleting the environment secret stops further
  signing; replacing the key in the repository stops new downloads of the scripts from trusting
  it. Old copies of the scripts still trust the old key.
- **Compromise:** delete the secret immediately; check recent releases (provenance attestations
  with `gh attestation verify`, and that each release came from a `release.yml` run); withdraw
  any release that did not; rotate; publish a security advisory naming the old key's
  fingerprint (`openssl pkey -pubin -in jsonfmt-release-signing.pub.pem -outform DER | sha256sum`)
  and the affected period. Details: [BUILD.md](../../BUILD.md#release-signing-key-adr-0013).
