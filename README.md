# jsonfmt — Desktop JSON Formatter

A lightweight, 100% Rust cross-platform desktop app for working with JSON, built with [iced](https://iced.rs). Launch it from your applications menu or type `jsonfmt` in any terminal (like `code` for VS Code) and a native window opens instantly.

## Features

- **Format** — pretty-print disorderly/unformatted JSON with configurable indentation
- **Minify** — compact formatted JSON to a single line
- **Convert** — transform JSON to other formats: XML, CSV, YAML (extensible)
- **Validate** — clear error messages with line/column for invalid JSON
- 100% offline. No network calls, no telemetry. Single static binary.

## Tech Stack

| Layer | Technology | Why |
|---|---|---|
| Core / business logic | **Rust** | Fast, type-safe, first-class serde ecosystem |
| UI | **iced** | Pure-Rust GUI, Elm architecture (state → message → update → view), no webview, no JS toolchain |
| CLI | `clap` | `jsonfmt file.json` argument handling |
| JSON engine | `serde_json` | Battle-tested parse/serialize |
| XML / CSV output | `quick-xml` / `csv` | |
| File dialogs | `rfd` | Native open/save dialogs |
| Packaging | `cargo-packager` | .dmg, .msi/NSIS, .deb, AppImage from one binary |

Why iced over a webview stack: everything is one language and one `cargo build`; the Elm architecture makes the UI's `update()` function a pure, unit-testable function that simply dispatches domain commands — a perfect fit for clean architecture.

## Installation

### macOS (Homebrew)
```bash
brew tap <your-github-username>/jsonfmt
brew install --cask jsonfmt
```

### Windows (WinGet)
```powershell
winget install <YourPublisher>.jsonfmt
```

### Linux
```bash
curl -LO https://github.com/<you>/jsonfmt/releases/latest/download/jsonfmt.AppImage
chmod +x jsonfmt.AppImage
# or: sudo dpkg -i jsonfmt_<version>_amd64.deb
```

### From terminal (all platforms)
```bash
jsonfmt            # opens the UI
jsonfmt file.json  # opens the UI with the file pre-loaded
```

## Development

```bash
# Prerequisite: Rust stable via rustup
cargo run -p jsonfmt-gui     # run the app
cargo test --workspace       # all tests: domain, handlers, adapters, update()
cargo fmt --check && cargo clippy --workspace -- -D warnings
```

## Project Layout (cargo workspace)

```
jsonfmt/
├── crates/
│   ├── jsonfmt-core/         # business logic — no UI dependency
│   │   └── src/
│   │       ├── domain/       # Entities, commands, errors (pure)
│   │       ├── service_layer/# Handlers + dispatcher (messagebus)
│   │       └── adapters/     # serde_json, quick-xml, csv
│   └── jsonfmt-gui/          # iced application
│       └── src/
│           ├── main.rs       # clap args + iced entry
│           ├── state.rs      # App state + Message enum
│           ├── update.rs     # Message → dispatch domain command → new state
│           └── view.rs       # widgets: editor panes, toolbar, error banner
├── .github/workflows/        # CI + release builds
├── packaging/                # cargo-packager config, brew cask, winget manifests
├── ARCHITECTURE.md
├── BUILD.md
└── TASKS.md
```

See [ARCHITECTURE.md](./ARCHITECTURE.md) and [BUILD.md](./BUILD.md).

## License

MIT
