# BUILD.md — Building, Releasing & Distributing jsonfmt (Rust + iced)

## Local builds

```bash
cargo build --release -p jsonfmt-gui
# binary at target/release/jsonfmt — a single static executable
```

## Installers with cargo-packager

[cargo-packager](https://github.com/crabnebula-dev/cargo-packager) turns the binary into native bundles. Install once (`cargo install cargo-packager`) and configure in `Cargo.toml` or `Packager.toml`:

```toml
[package.metadata.packager]
product-name = "jsonfmt"
identifier = "com.yourname.jsonfmt"
icons = ["assets/icons/*"]
formats = ["dmg", "app", "nsis", "wix", "deb", "appimage"]
```

```bash
cargo packager --release
```

| OS | Artifacts |
|---|---|
| macOS | `.app`, `.dmg` (build both archs and combine with `lipo` for universal, or ship per-arch dmgs) |
| Windows | `.msi` (WiX), `-setup.exe` (NSIS) |
| Linux | `.AppImage`, `.deb` |

## Release pipeline (GitHub Actions)

Tag a release; CI matrix-builds all platforms and attaches artifacts:

```bash
git tag v0.1.0 && git push origin v0.1.0
```

See `.github/workflows/release.yml` — plain `cargo build` + `cargo packager` on macOS/Windows/Ubuntu runners, then upload to the GitHub Release. No Node, no webview dependencies.

### Code signing (before public release)
- **macOS**: Apple Developer ID cert; sign with `codesign`, notarize with `notarytool` (cargo-packager has signing hooks). Unsigned apps trigger Gatekeeper warnings.
- **Windows**: Authenticode cert or Azure Trusted Signing. Unsigned installers trigger SmartScreen.
- **Linux**: no signing required.

## Terminal launcher (`jsonfmt` command)

The release binary **is** the CLI — argv is parsed with `clap` before the window opens, so `jsonfmt file.json` pre-loads the file, exactly like `code file.py`. To put it on PATH:

- **Homebrew**: the cask's `binary` stanza symlinks the app binary into `/opt/homebrew/bin`.
- **Windows**: NSIS/WiX installer config adds the install dir to `PATH`.
- **Linux deb**: installs to `/usr/bin/jsonfmt` automatically; AppImage users symlink manually.

Add the `single-instance` crate so a second `jsonfmt file.json` focuses the running window and loads the file instead of opening a duplicate.

## Homebrew distribution

1. Create `homebrew-jsonfmt` repo (the `homebrew-` prefix makes it a tap).
2. Add `Casks/jsonfmt.rb` (template in `packaging/homebrew/`).
3. Each release: update `version` + `sha256` (`shasum -a 256 jsonfmt.dmg`).
4. Users: `brew tap <you>/jsonfmt && brew install --cask jsonfmt`
5. Automate the bump later with a release-workflow job that commits to the tap repo.

## WinGet distribution

1. Templates in `packaging/winget/` (version/installer/locale manifests).
2. Each release: update `PackageVersion`, `InstallerUrl`, `InstallerSha256`.
3. Submit with `wingetcreate update <YourPublisher>.jsonfmt -u <msi-url> -v <version> --submit` (first submission is a manual PR to microsoft/winget-pkgs).

## Versioning

SemVer, single source of truth in the workspace `Cargo.toml`. Tag `vX.Y.Z` triggers the release workflow.

## CI quality gates (`.github/workflows/ci.yml`)

Every PR: `cargo fmt --check` → `cargo clippy --workspace -- -D warnings` → `cargo test --workspace` → release build smoke check on Linux.
