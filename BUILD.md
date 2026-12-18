# BUILD.md: building, packaging and releasing JSON Formatter

## Prerequisites

- Rust **1.92+** via rustup (`rustup update stable`). `Cargo.lock` is committed; always build
  with `--locked`.
- **Linux only** (GUI build): `sudo apt-get install pkg-config libxkbcommon-dev libwayland-dev
  libx11-dev libxi-dev libxcursor-dev libxrandr-dev libdbus-1-dev`. The CLI alone
  (`cargo build -p jsonfmt-cli`) needs none of these.

## Local builds

```bash
cargo build --release --locked                 # both binaries
cargo build --release --locked -p jsonfmt-cli  # CLI only (no GUI toolchain needed)
```

| Binary | Path | Notes |
|---|---|---|
| `jsonfmt` | `target/release/jsonfmt[.exe]` | ~3 MB (incl. the TLS stack for `jsonfmt update`), no GUI libraries |
| `jsonfmt-gui` | `target/release/jsonfmt-gui[.exe]` | Windows release builds use the GUI subsystem (no console window) |

Quality gates, identical to CI. `scripts/check.sh` (Bash) or `pwsh scripts/check.ps1` runs the
format check, clippy, tests and `cargo build --workspace --locked` in one go; `cargo deny` and the
smoke test below are run separately. Short aliases: [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md).


```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo deny check advisories bans licenses sources   # cargo install cargo-deny --locked
scripts/smoke-cli.sh target/release/jsonfmt          # Bash; PowerShell: scripts/smoke-cli.ps1 -Bin ...
```

## Identity (Task 1008)

| Item | Value |
|---|---|
| Display name | JSON Formatter |
| CLI binary / command | `jsonfmt` |
| GUI binary | `jsonfmt-gui` |
| Bundle identifier | `io.github.zuhaibsohail163.jsonfmt` |
| Publisher | Zuhaib Sohail |
| Version source | `[workspace.package] version` in `Cargo.toml` |
| Artifact names | from 0.2.1: `jsonfmt-<ver>-<platform>.<dmg\|deb>`, `jsonfmt-<ver>-<platform>-setup.exe`, `jsonfmt-<ver>-<platform>-portable.<zip\|tar.gz>`, `jsonfmt-cli-<ver>-<platform>.<zip\|tar.gz>`, `SHA256SUMS`, `SHA256SUMS.sig`, `manifest.json`, `jsonfmt-release-signing.pub.pem` (see [Release assets](#release-assets)) |

These are recorded as decisions to confirm before first publication
([docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md#decisions-to-confirm)).

## Desktop packages with cargo-packager (Task 1044)

Configuration: `[package.metadata.packager]` in `crates/jsonfmt-gui/Cargo.toml`. **Every package
contains both binaries.**

```bash
cargo install cargo-packager --locked --version "=0.11.8"
cargo install cargo-about --locked --features cli --version "=0.9.3"   # third-party notices
cargo about generate --workspace about.hbs -o THIRD-PARTY-NOTICES.html
T=x86_64-pc-windows-msvc        # or x86_64-unknown-linux-gnu, aarch64-apple-darwin, x86_64-apple-darwin
cargo build --workspace --release --locked --target $T
# --out-dir must be absolute: a relative one is resolved against crates/jsonfmt-gui.
cargo packager --release -p jsonfmt-gui --target $T --formats nsis --out-dir "$PWD/target/packager/$T"
#   Windows: nsis · macOS: app (then scripts/package-dmg.sh) · Linux: deb
```

On macOS, cargo-packager builds only the `.app`. `bash scripts/package-dmg.sh <target> <app> <out-dir>`
then gives the bundle an ad-hoc code signature and builds the `.dmg` (app plus an
`Applications` link, no licence prompt; ADR 0013).

| OS | Artifact | CLI inside | PATH |
|---|---|---|---|
| Windows | NSIS `…-setup.exe`, per-user install in `%LOCALAPPDATA%\JSON Formatter` | `jsonfmt.exe` next to `jsonfmt-gui.exe` | added to user PATH by the installer, removed by the uninstaller |
| Windows, Linux | portable `…-portable.zip` / `.tar.gz` (no installer) | next to `jsonfmt-gui` | not changed |
| macOS | `.app` (ad-hoc signed) in a `.dmg` | `JSON Formatter.app/Contents/MacOS/jsonfmt` | via `install.sh` (link in `~/.local/bin`), the Homebrew formula, or a manual symlink |
| Linux | `.deb` | `/usr/bin/jsonfmt` | yes |

There is no AppImage: it was never smoke-tested and needs FUSE. The portable tar.gz covers
distributions without `dpkg`.

Archives: `bash scripts/package-cli.sh <target> <jsonfmt-binary> <out-dir>` (CLI only, Task 1090)
and `bash scripts/package-portable.sh <target> <binary-dir> <out-dir>` (GUI + CLI; not macOS).
Run the scripts with `bash`: they are not marked executable in Git.

Icons: `assets/icons/` (PNG 32–1024, `icon.ico`, `icon.icns`, `icon-64.rgba` for the window icon)
are generated from the SyntaxDesk logo in `assets/brand/` by `tools/icon-gen`
([assets/brand/README.md](assets/brand/README.md)); `assets/icons/generate.rs.txt` is the
generator of the earlier JSON Formatter icons, kept for reference. On Windows,
`crates/jsonfmt-gui/build.rs` embeds `icon.ico` and the version information into
`jsonfmt-gui.exe` with the build-only crate `embed-resource`, which needs the Windows SDK
resource compiler (`rc.exe`, installed with the Visual Studio C++ build tools that the MSVC
toolchain already requires). The NSIS installer uses the template in
[packaging/nsis/](packaging/nsis/README.md).

## Release assets

Supported targets are decision D3 ([IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md#decisions-to-confirm)).
Every target ships the desktop app **and** the CLI; there are no CLI-only targets, but every
target also has a CLI-only archive. `<v>` is the workspace version (`0.2.1`), also for release
candidates. From 0.2.1 the names carry a short **platform name** instead of the Rust target
triple (`scripts/archive-lib.sh` `platform_id`, `Platform::platform_id` in `jsonfmt-core`; kept
equal by `tests/update_assets.rs`), and the desktop packages start with `jsonfmt-`.

| Target | Platform | Runner (release.yml) | Desktop app + CLI | CLI only |
|---|---|---|---|---|
| `x86_64-pc-windows-msvc` (Windows 10/11 x64) | `win-x64` | `windows-latest` | `jsonfmt-<v>-win-x64-setup.exe`, `jsonfmt-<v>-win-x64-portable.zip` | `jsonfmt-cli-<v>-win-x64.zip` |
| `x86_64-unknown-linux-gnu` (glibc 2.35+) | `linux-x64` | `ubuntu-24.04` with an `ubuntu:22.04` build container (job `build-linux`; floor checked by `scripts/check-glibc.sh`) | `jsonfmt-<v>-linux-x64.deb`, `jsonfmt-<v>-linux-x64-portable.tar.gz` | `jsonfmt-cli-<v>-linux-x64.tar.gz` |
| `aarch64-apple-darwin` (macOS 11+) | `osx-arm64` | `macos-15` | `jsonfmt-<v>-osx-arm64.dmg` | `jsonfmt-cli-<v>-osx-arm64.tar.gz` |
| `x86_64-apple-darwin` (macOS 11+) | `osx-x64` | `macos-15-intel` (native) | `jsonfmt-<v>-osx-x64.dmg` | `jsonfmt-cli-<v>-osx-x64.tar.gz` |

Plus four release files: `SHA256SUMS` (SHA-256 of the 10 packages, binary mode),
`SHA256SUMS.sig` (DER ECDSA P-256 signature of `SHA256SUMS` with the release key),
`manifest.json` (each package with kind, target, platform, size and SHA-256) and
`jsonfmt-release-signing.pub.pem` (a copy of the committed public key, for reference only; the
trust anchor is the key in the repository and in the install scripts). **14 files in total.**
`SHA256SUMS` lists exactly the 10 packages, once each; the four release files are not listed
and are not attestation subjects. v0.2.0 has 12 files (no signature files) with the old names
`jsonfmt-gui-0.2.0-<target>…` / `jsonfmt-cli-0.2.0-<target>…`, which the update check still
recognises for releases up to 0.2.0.

The installation scripts are **not** release assets: users get `install.sh` and `install.ps1`
from the repository (`https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/…`), so
that the trust anchor they carry does not come from the release it checks.

| Archive | Contents (one top-level directory named like the archive) |
|---|---|
| CLI | `jsonfmt[.exe]`, `LICENSE`, `README.md`, `CLI.md`, `THIRD-PARTY-NOTICES.html` |
| Portable | `jsonfmt-gui[.exe]`, `jsonfmt[.exe]`, `LICENSE`, `README.md`, `CLI.md`, `GUI.md`, `THIRD-PARTY-NOTICES.html`; Linux also `jsonfmt-gui.png` (256 px SyntaxDesk icon for the desktop entry, v0.3.0+) |

tar archives store binaries as 755, documents as 644, owner root.

### Linux runtime libraries

The `.deb` declares its runtime dependencies (`depends` in `crates/jsonfmt-gui/Cargo.toml`;
Ubuntu 22.04 / Debian 12 package names). cargo-packager does not compute them, so they are
maintained by hand:

| Package | Why |
|---|---|
| `libc6 (>= 2.35)`, `libgcc-s1` | linked by both binaries (glibc floor of decision D3) |
| `libx11-6`, `libx11-xcb1`, `libxcursor1`, `libxi6`, `libxcb1`, `libxkbcommon0`, `libxkbcommon-x11-0` | loaded with `dlopen` by winit's X11 backend (`libX11`, `libXcursor`, `libX11-xcb`, `libXi` through x11-dl; `libxcb` through x11rb; xkbcommon through xkbcommon-dl). Missing `libxkbcommon-x11` makes the GUI panic at start |
| `libwayland-client0` | loaded with `dlopen` by winit's Wayland backend, which winit uses whenever `WAYLAND_DISPLAY` is set (no fallback to X11) |

Not declared: GPU drivers (`libvulkan1`, `libegl1`, Mesa). iced tries wgpu first and falls back
to its software renderer (tiny-skia) when no GPU API is available. The CLI needs only `libc6`
and `libgcc-s1`. `ldd` does not show the `dlopen` libraries, so `release.yml` installs the
`.deb` in a clean `ubuntu:22.04` container (`scripts/test-deb-clean.sh`): only the declared
dependencies arrive, every runtime library must be present, and the GUI must start under Xvfb.
`install.sh` checks the same libraries before it installs the portable app (`linux_gui_libs`;
`scripts/test-install.sh` keeps the list equal to the Depends).

Possible additions, each needing a change to decision D3: CLI-only archives for
`aarch64-unknown-linux-gnu` (`linux-arm64`, runner `ubuntu-22.04-arm`) and
`aarch64-pc-windows-msvc` (`win-arm64`, `windows-11-arm`). Both runners are free only for
public repositories. Add the target to the `build` matrix and to `CLI_ONLY_TARGETS` in
`scripts/verify-release-assets.sh`.

### Release scripts

| Script | Purpose |
|---|---|
| `scripts/check-version.sh <X.Y.Z[-rc.N]> [--bin <binary>]...` | version consistency: `Cargo.toml`, `Cargo.lock`, `cargo metadata`, CHANGELOG section, `--version` of binaries |
| `scripts/package-cli.sh`, `scripts/package-portable.sh` | build the archives above |
| `scripts/checksums.sh <dir> <version>` | writes and re-verifies `SHA256SUMS` (binary mode) and `manifest.json` |
| `scripts/verify-release-assets.sh <dir> <version> [--target T] [--complete [--unsigned]] [--run] [--gui] [--cli-only]` | asset names, archive contents, entry names, permissions, extraction, architecture, PE subsystem, `.deb`/`.dmg` metadata, `--version`, CLI smoke test, GUI launch; with `--complete` exactly the expected set (14 files, or 12 with `--unsigned` before signing), `SHA256SUMS` well formed, without duplicates and listing exactly the 10 packages, `manifest.json` consistent, the signature checked against the committed key. An archive is extracted (into a temporary folder) only if its listing passes: exactly the expected members, relative names without `..`, regular files only; a `.deb` with unsafe member names is not extracted. Checks it cannot run on the host are reported as SKIP (for example the extracted files' Unix executable bit under Git Bash on Windows, where the archive listing's mode is checked instead) |
| `scripts/release-notes.sh <version>` | draft release body: CHANGELOG section + downloads, checksums, signing status |
| `scripts/release-tag.sh check <repo> <tag> <commit> --allow-missing\|--require`, `… release-absent <repo> <tag>`, `… on-main <repo> <commit>`, `… ci-passed <repo> <commit>`, `… rc-validated <repo> <final-tag> <commit>` | tag-to-commit, draft-existence, commit-on-`main` and required-CI checks used by `release.yml`, `release-sign.yml` and `publish-release.yml`; `rc-validated` (a final tag at a validated candidate's commit) is optional and run by hand (ADR 0019). Reads the HTTP status (`gh api --include`): only a 404 with the repository confirmed readable means "no tag", only gh's "release not found" means "no release"; authentication, permission, rate-limit, server, network and malformed responses fail. Annotated tags are followed to their commit. `on-main` uses the compare API: `identical` or `ahead` with the commit itself as merge base. `ci-passed` requires a successful `ci.yml` push run on `main` for the commit with each of the eight required jobs (`REQUIRED_CI_JOBS`, kept equal to Gate 0 by `tests/release_workflows.rs`) successful. `rc-validated` requires a `vX.Y.Z-rc.N` tag at the same commit with a successful Release run |
| `scripts/test-release-tag.sh` | 85 regression tests for `release-tag.sh` against a fake `gh` (no network); run by the CI job `release scripts` |
| `scripts/release-verify-lib.sh` | helpers of `verify-release-assets.sh`: `.deb` member modes from `dpkg-deb -c` with normalized names (cargo-packager stores `usr/bin/…` without `./`); disk images: `hdiutil verify`, then attach, and for an image with a licence agreement (cargo-packager embeds `LICENSE`) a plain `UDTO` copy is mounted instead, as Homebrew does, so the agreement is never accepted automatically; reliable detach; GUI start check that prints the exit code (101 = Rust panic), the GUI's output with `RUST_BACKTRACE=1`, the display settings and the X11/graphics libraries present; failing commands show their output |
| `scripts/test-release-verify.sh` | 39 regression tests for those helpers with fake `hdiutil` and fake GUI programs; run by the CI jobs `release scripts` (Linux) and `test (macos-latest)` (macOS `/bin/bash` 3.2, BSD tools; the Linux-only `timeout` launch mode is reported as SKIP there, since macOS has no `timeout` and uses the background mode) |
| `scripts/package-dmg.sh <target> <app> <out-dir>` | macOS: ad-hoc code signature of the `.app` (verified with `codesign --verify --deep --strict`) and the `.dmg` (`hdiutil`, UDZO) |
| `scripts/release-signing-key.sh <private-key-path> [--rotate]`, `… --embed` | maintainer only, once: creates the release key, writes the public key and its copies in `install.sh` / `install.ps1` ([below](#release-signing-key-adr-0013)) |
| `scripts/sign-release.sh <dir>` | signs `SHA256SUMS` with `JSONFMT_RELEASE_SIGNING_KEY` and adds the public key; refuses a key that is not the committed one |
| `install.sh`, `install.ps1` (repository root) | user installation scripts ([docs/INSTALL.md](docs/INSTALL.md)) |
| `scripts/test-install.sh`, `scripts/test-install.ps1`, `scripts/test-release-signing.sh` | regression tests for the installation scripts (fake platform tools, throwaway keys, no network; the real PATH is changed only on CI runners) and the signing tools; run by CI (`release scripts`, `test (macos-latest)`, `test (windows-latest)` in PowerShell 5.1 and 7) |
| `scripts/test-install-e2e.sh`, `scripts/test-install-e2e.ps1` | `release.yml` build jobs (Linux: `linux-host-checks`, as the runner user, since `install.sh` refuses root): the installation scripts with this target's real packages (install, reinstall, tampered package, uninstall, CLI only; macOS: code signature and quarantine) |
| `scripts/check-glibc.sh <max> <binary>...` | `release.yml` `build-linux` and CI `packages (x86_64-unknown-linux-gnu)`: fails when either Linux binary references a `GLIBC_` symbol version newer than 2.35 (`objdump -T`); tested with a fake `objdump` in `test-release-verify.sh` |
| `scripts/linux-build-deps.sh [--container]` | the Ubuntu packages of the Linux build and its checks (GUI build libraries, Xvfb, the `dlopen` libraries; `--container` adds the tools a bare `ubuntu:22.04` lacks), one list for `release.yml` and CI |
| `scripts/test-deb-clean.sh <package.deb>` | `release.yml` (`linux-host-checks`, on the runner: it needs Docker): installs the `.deb` in a clean `ubuntu:22.04` container with its declared dependencies only, checks linked and `dlopen` libraries, starts the GUI under Xvfb ([Linux runtime libraries](#linux-runtime-libraries)) |
| `scripts/clean-target.ps1`, `scripts/clean-target.sh` | local workstation only, never in a workflow: reports `target/` storage and removes build folders by category (`-Clean`), unknown Cargo folders on request (`-Unknown`), and everything regenerable after a release, once it is verified (`-PostRelease <tag>`: the checks of `publish-release.yml` against the published release). Read-only by default; dry run, confirmation, allowlist and link checks. [DEVELOPMENT.md](docs/DEVELOPMENT.md#build-storage-and-cleanup) |
| `scripts/test-clean-target.sh`, `scripts/test-clean-target.ps1` | regression tests for both variants and for `check -Full -CleanAfter`, on fake repositories in temporary folders (fake `gh`, `git`, verifier and `cargo`); run by `check.ps1 -Full` / `check.sh --full` |
| `scripts/installer-smoke-lib.ps1`, `scripts/test-installer-smoke-lib.ps1` | `Invoke-InNewShell` for `smoke-installer-windows.ps1` (returns exactly one exit code; the child's output goes to the log), and its 11 tests; run by the CI job `test (windows-latest)` |

### Verifying a download

From v0.2.1, first check the signature of `SHA256SUMS` with the public key **from this
repository** (`packaging/release-signing/`, not only the copy attached to the release; it must
print `Verified OK`):

```bash
openssl dgst -sha256 -verify jsonfmt-release-signing.pub.pem -signature SHA256SUMS.sig SHA256SUMS
```

```bash
sha256sum --check --ignore-missing SHA256SUMS          # Linux
shasum -a 256 --check --ignore-missing SHA256SUMS      # macOS
```

```powershell
# Windows: compare with the matching line of SHA256SUMS
(Get-FileHash .\jsonfmt-cli-0.2.1-win-x64.zip -Algorithm SHA256).Hash.ToLower()
```

## Release pipeline (Task 1045, ADR 0014)

Four separate stages. Ordinary pushes and pull requests never build, sign or publish a release:

| Stage | Where | Trigger | Secrets / environment | Publishes? |
|---|---|---|---|---|
| Normal CI | `.github/workflows/ci.yml` | PRs, pushes to `main` | none | no. The `release scripts` job packages and verifies the Linux CLI archive only |
| Release build | `.github/workflows/release.yml` (`prepare`, `build`, `build-linux`, `linux-host-checks`, `compliance`, `assemble`) | **pushing a release tag** `vX.Y.Z` / `vX.Y.Z-rc.N` at a commit on `main`; or "Run workflow" as a **dry run** | none | no: the unsigned assets are a workflow artifact (`release-assets-unsigned`) |
| Signing + draft | `.github/workflows/release-sign.yml` (`gate`, `verify`, `sign`, `draft`), runs **from `main`** | GitHub starts it when a Release run completes; the `sign` job waits for **`release` environment approval** | `JSONFMT_RELEASE_SIGNING_KEY`, `sign` job only | no: a **draft** for the existing tag |
| Publication | `.github/workflows/publish-release.yml`, or the web UI | **manual**, typed confirmation, `release` environment approval | `release` environment, no signing key | yes: this is the only public step |

Why two workflows: GitHub runs a `workflow_run` workflow from the default branch, so the code
that can reach the signing key is always the reviewed, protected `main` version of
`release-sign.yml` and its scripts, never the tagged commit's. The `release` environment keeps
its `main`-only branch rule; tag runs never get access to it.

`release.yml` in detail:

1. `prepare`: mode (tag push = release, "Run workflow" = dry run). `scripts/check-version.sh`
   (the version from the tag or the input must match `Cargo.toml`, `Cargo.lock` and a
   CHANGELOG section). For a tag push: the tag is the version's tag, points at the commit being
   built (`release-tag.sh check … --require`, annotated tags followed) and that commit is on
   `main` (`release-tag.sh on-main`) with a green CI push run on `main` (`ci-passed`); release
   candidates too. A release candidate is optional (ADR 0019): a final tag passes the same
   checks without one. It generates `THIRD-PARTY-NOTICES.html` once and the release notes.
2. `build` (4 targets, each on a native runner): release-profile tests, binaries, `--version` of
   both binaries, archives, cargo-packager package, then `verify-release-assets.sh --run --gui`
   on that runner. After that the installer tests: Windows NSIS install/PATH/new
   shell/GUI/reinstall/uninstall, and Linux `.deb` install + Xvfb GUI launch + removal. On
   macOS the `.app` is signed ad hoc and packed by `scripts/package-dmg.sh`; the `.dmg` is
   mounted, its code signature verified, and the app's binaries are checked and run by the
   verifier. Last, `install.sh` / `install.ps1` are tested end to end with this target's
   packages (signed with a throwaway key). Linux runs in `build-linux` (an `ubuntu:22.04`
   container, glibc 2.35 floor checked by `scripts/check-glibc.sh`) and `linux-host-checks`
   (clean-container `.deb` test, `install.sh` end to end), task 1126.
   In parallel, `compliance`: the JSONPath Compliance Test Suite at the pinned revision and
   SHA-256 (`scripts/jsonpath-cts.sh`, task 1127); `assemble` does not start without it.
3. `assemble`: `SHA256SUMS` + `manifest.json`, then `verify-release-assets.sh --complete
   --unsigned --run --gui` (exactly the 12 unsigned files; Linux assets are run again). For tag
   pushes only, **build provenance attestations** (`actions/attest-build-provenance`, Sigstore)
   for each of the 10 packages listed in `SHA256SUMS` (the four release files are not
   attested); a dry run makes none, so its files can never pass the signing workflow's
   provenance check. Users can check them with `gh attestation verify <file> --repo
   ZuhaibSohail163/jsonfmt`. This needs a public repository (or GitHub Enterprise).

`release-sign.yml` in detail. The Release run's artifacts are untrusted data: no job runs,
sources or installs anything from them, no job restores a cache, every script comes from the
`main` checkout, and the jobs holding the signing key or a write token extract nothing.

1. `gate`: the triggering run is a successful **tag-push** run of `.github/workflows/release.yml`
   in this repository (re-read from the API, not only the event); the tag matches
   `vX.Y.Z[-rc.N]` and points at that run's commit; the commit is on `main` **and its own CI
   push run on `main` passed all eight required jobs** (`release-tag.sh ci-passed`; ancestry
   alone is not enough); no release exists for the tag. A final tag needs no earlier
   candidate (ADR 0019). Dry runs and
   failed runs skip everything.
2. `verify` (read-only token): downloads that run's 12 unsigned files and, before anything is
   extracted, checks that they are exactly the 10 packages listed in a well-formed
   `SHA256SUMS` plus `SHA256SUMS` and `manifest.json`, all regular files, with matching
   SHA-256; then for each package `gh attestation verify --signer-workflow …/release.yml
   --source-ref refs/tags/<tag> --source-digest <commit> --deny-self-hosted-runners`; then
   `verify-release-assets.sh --complete --unsigned` (no `--run`), which extracts an archive
   into a temporary folder only if its listing has exactly the expected members, safe names
   and only regular files. It pins the SHA-256 of `SHA256SUMS` and `manifest.json` and passes
   on only `SHA256SUMS`.
3. `sign`: runs in the **`release` environment** (required reviewer, `main` only), receives only
   `SHA256SUMS`, checks it against the pinned digest, and `scripts/sign-release.sh` signs it
   with the environment secret `JSONFMT_RELEASE_SIGNING_KEY` (only this step receives it). It
   fails if the secret is missing or does not match the committed public key.
4. `draft`: checks the 14 files **without extracting them**: pinned digests of `SHA256SUMS` and
   `manifest.json`, exact file set, package SHA-256, attached key equal to the committed one,
   signature against the committed key. It refuses an existing release or a moved tag, then
   runs `gh release create <tag> --draft --verify-tag --target <commit>` with the notes and all
   14 files (the token is passed only to the steps that call `gh`), and confirms the draft,
   its target and the 14 assets.

`publish-release.yml` re-downloads the draft and checks the 14-file set, `SHA256SUMS`, its
signature, the archive contents and, for each of the 10 packages, `gh attestation verify
--signer-workflow …/release.yml --source-ref refs/tags/<tag> --source-digest <commit>`, that the
tag still points at the draft's commit and that the commit is on `main`, before publishing.
The update check (`jsonfmt update`, ADR 0012) reads the published release list and the asset
names defined above; `tests/update_assets.rs` keeps the two in sync.
`crates/jsonfmt-core/tests/release_workflows.rs` pins the security properties of the workflow
files (triggers, secrets, environments, permissions, pinned actions).

Exact steps for a release: [docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md#creating-and-publishing-a-release).

## Code signing (Tasks 1054, 1055): requires credentials

- **macOS:** Apple Developer ID certificate plus notarization. cargo-packager reads
  `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_ID`, `APPLE_PASSWORD` and
  `APPLE_TEAM_ID`. The workflow has the env block commented out until the secrets exist.
- **Windows:** an Authenticode certificate (or Azure Trusted Signing) for `jsonfmt.exe`,
  `jsonfmt-gui.exe` and the installer. Signing affects SmartScreen reputation, but warnings
  are not guaranteed to disappear.
- **Linux:** no signing; checksums are published.

**Current state (v0.2.0): nothing is signed or notarized.** Verified locally on 2026-12-03:
`Get-AuthenticodeSignature` reports `NotSigned` for the Windows installer. `jsonfmt.exe` and
`jsonfmt-gui.exe` have no Windows version resource (File Properties shows no version). The
installer does carry version 0.2.0. macOS builds have no Developer ID signature and are not
notarized, so Gatekeeper blocks the downloaded app until the user allows it in *System
Settings → Privacy & Security → Open Anyway*; since macOS 15, Control-click → *Open* no longer
bypasses Gatekeeper. The exact warning texts are recorded during release-candidate testing
(TESTING.md step I3). Enabling signing needs the certificates and an approved change to
`release.yml` (secrets, not committed files). Shipping v0.2.0 unsigned needs the approved
Gate 4 waiver ([RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md#gate-4-waiver-proposal-for-v020-unsigned-release)).
The user-facing instructions are in the release notes and
[TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md#installation).

**Since v0.2.1 (ADR 0013):** the macOS app bundle has an **ad-hoc** code signature
(`scripts/package-dmg.sh`). That is not a Developer ID signature: Gatekeeper still treats the
app as unnotarized, but should offer *Open Anyway* instead of reporting a downloaded copy as
damaged (to be confirmed on a Mac, TESTING.md I7). `SHA256SUMS` is signed with the project's
release key, which the installation scripts check. Neither replaces tasks 1054/1055; v0.2.1
ships under its own Gate 4 waiver
([approved 2026-12-06](docs/RELEASE_CHECKLIST.md#gate-4-waiver-proposal-for-v021-approved)).


### Release signing key (ADR 0013)

One-time setup by the maintainer, before the first signed release (0.2.1). The private key
never enters the repository, a log or a terminal. The exact Windows steps (Git Bash's
`openssl`, GitHub web UI or `gh`, encrypted backup, checks) are in
[RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md#release-signing-key-setup-once-maintainer); in
short:

1. `bash scripts/release-signing-key.sh ~/jsonfmt-keys/jsonfmt-release-signing.key` (a folder
   outside every Git working tree). It refuses a path inside the repository (also with
   different letter case or through a symbolic link) or inside any other Git working tree,
   and never overwrites an existing file. It creates an ECDSA P-256 key (owner-only
   permissions on macOS/Linux; on Windows the file inherits the user profile's access rules)
   and writes:
   - `packaging/release-signing/jsonfmt-release-signing.pub.pem`;
   - the copies of that public key in `install.sh` and `install.ps1`.

   It then signs and verifies a sample. It prints paths and next steps, never the key.
2. Store the whole file as the secret `JSONFMT_RELEASE_SIGNING_KEY` of the **`release`
   environment** (*Settings → Environments → release → Environment secrets*, or
   `gh secret set JSONFMT_RELEASE_SIGNING_KEY --env release < <file>`). An environment secret
   is released only to the `sign` job of `release-sign.yml` after the environment's reviewer
   approves, and only for runs on `main`; pull requests (also from forks) and other branches cannot read it. A
   repository-level secret would be readable by any workflow run on any branch of a user with
   write access, so do not use one.
3. Make an encrypted offline backup, check it, then delete the plain file.
4. Commit the public key and the two install scripts. `git diff` shows only the key lines.

Without the secret, `release-sign.yml` stops in its `sign` job and nothing is drafted. A key that
does not match the committed public key is refused.

**Rotation** (planned, for example yearly or when a maintainer leaves): `bash
scripts/release-signing-key.sh <new path> --rotate`, replace the environment secret, commit
the new public key and both scripts, and say in the release notes that install scripts
downloaded earlier reject newer releases. Older releases stay verifiable with the old public
key in Git history.

**Compromise** (the private key leaked or may have): delete the environment secret at once,
so no further release can be signed; check recent releases (`gh attestation verify` on every
package, `SHA256SUMS` against the workflow run that made it) and withdraw any release that
did not come from a `release.yml` tag run signed by `release-sign.yml`; rotate as above; publish a security notice naming the old
public key's fingerprint (`openssl pkey -pubin -in <old.pem> -outform DER | sha256sum`) and the
affected period. Old install scripts keep trusting the old key, so users must download the
script again.

**Windows version resources (deferred).** Rust does not embed a Windows `VERSIONINFO` resource
by itself; cargo-packager writes one only into the NSIS installer. Adding one to `jsonfmt.exe`
and `jsonfmt-gui.exe` needs a Windows-only build script that compiles a resource file (for
example the `winresource` build-dependency, reading `CARGO_PKG_VERSION`, so the workspace
version stays the single source). That is a new dependency plus a build script in both binary
crates, so it is deferred to a later release instead of being added just before the first
release candidate; `--version` and *Help → About* report the version meanwhile.

## Distribution (Tasks 1049–1053, 1056)

Templates live in `packaging/` (Homebrew formula + cask, WinGet manifests).
`scripts/render-packaging.sh <version> <SHA256SUMS>` fills in versions, URLs and hashes for review.
Publishing to a tap or to winget-pkgs is a manual, approved step. See
[docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md).
