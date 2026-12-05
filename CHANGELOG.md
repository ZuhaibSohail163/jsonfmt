# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow
[Semantic Versioning](https://semver.org/). The first published release is
[v0.2.0](https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v0.2.0) (2026-12-05); earlier
versions were never released. The section of a version becomes the body of its GitHub release
(`scripts/release-notes.sh`), so write it for users. Release process:
[docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md).

## [0.2.0] - 2026-12-05

First public release of JSON Formatter: a desktop app (`jsonfmt-gui`) and a headless
command-line tool (`jsonfmt`) that share one engine. Both format, minify and validate JSON
(errors with line and column; numbers keep every digit; duplicate keys are reported) and convert
it to XML, CSV (with formula-injection protection) or YAML; this is the scope of v0.1.0, which
was never published. Version 0.2.0 adds the features below.

### Added

- **TypeScript and JSON Schema generation** (`convert --to typescript` / `--to json-schema`;
  the GUI Convert picker): types inferred from a sample document; the schema is draft 2020-12
  ([SPEC.md §4.5–4.6](docs/SPEC.md#45-typescript-declarations-task-1058)).
- **JSONPath queries** (`jsonfmt query`; the GUI JSONPath box): RFC 9535, with normalized paths via
  `--paths` ([SPEC.md §4.7](docs/SPEC.md#47-jsonpath-queries-task-1059)). jq syntax is not supported.
- **Structural diff** (`jsonfmt diff`, exit 6 when the documents differ; the GUI *Compare with
  file / clipboard*): text output or RFC 6902 JSON Patch
  ([SPEC.md §4.8](docs/SPEC.md#48-structural-comparison-task-1060)).
- **Tree view** (GUI): read-only, expandable, and bounded work for large documents.
- **Syntax highlighting** (GUI): input and JSON outputs; colors meet WCAG AA contrast in the
  light and dark themes (tested).
- **Update check** (`jsonfmt update --check`, `jsonfmt update`, *Help → Check for updates…*):
  compares your version with the newest GitHub release, shows the release notes, the download
  that fits how you installed jsonfmt, its SHA-256 and the steps to install it. It runs only
  when you ask; there is no background check, no setting and no telemetry, and nothing is
  downloaded or installed automatically. `--pre` includes release candidates; `--json` is for
  scripts ([SPEC.md §10](docs/SPEC.md#10-update-checking-task-1063),
  [PRIVACY.md](docs/PRIVACY.md)).
- **Build provenance**: every release file is attested by the release workflow; check it with
  `gh attestation verify <file> --repo ZuhaibSohail163/jsonfmt`.
- **Downloads** for Windows x64, Linux x86_64 and macOS (Apple Silicon and Intel): installer or
  disk image, a portable GUI + CLI archive (Windows, Linux), a CLI-only archive per platform,
  and `SHA256SUMS` / `manifest.json`. See BUILD.md for the asset list.

### Changed

- The "unsupported output format" message and `convert --help` list the two new targets.
- GUI: a crashed background task is reported as an internal error rather than an I/O error.
- GUI: the read-only preview of a large input (over 2 MiB) shows the first 1 MiB instead of
  64 KiB, and its notice says how much is shown. Operations always use the whole file.
- Packaging: no AppImage (it was never smoke-tested); Linux has the `.deb` and the portable
  archive. Release builds are started manually and produce a draft release only.

### Not included

- Automatic installation of updates (task 1117, v0.3.0): it needs signed releases to be done
  safely. Updates are installed by hand with the shown steps.

### Compatibility

- Compared with the unpublished v0.1.0: commands, options, outputs (all golden files
  byte-identical) and exit codes 0–5 are unchanged. `diff` adds exit code 6 ("documents
  differ"; not an error). `update` uses 0 (checked) and 3 (could not check). No command other
  than `update` uses the network.

### Fixed

- `jsonfmt-gui query …`, `jsonfmt-gui diff …` (and `update`) are refused with a pointer to the
  CLI, like the other CLI commands, instead of being treated as a file name.
- GUI: compact (minified) JSON was cut off at the right edge of the input and output panes
  (it has no spaces to wrap at, and the editor has no horizontal scrollbar); it now wraps. In
  narrow windows the toolbar and tools rows wrap instead of hiding controls past the edge, and
  long status messages (file paths) wrap.
- Dependencies: `pin-project-lite` 0.2.17 (yanked upstream) → 0.2.19; patch updates of
  `clap` (4.6.10), `serde` (1.0.229), `proc-macro2` and `quote`, with no change in behavior.

### Known limitations

- The packages are not code-signed (Windows) or notarized (macOS), so the first launch shows a
  warning; see "Not code-signed" below. `jsonfmt.exe` and `jsonfmt-gui.exe` carry no Windows
  version information (the installer does; `jsonfmt --version` and *Help → About* report it).
- Pre-built packages exist for Windows x64, Linux x86_64 (glibc 2.35 or newer) and macOS 11 or
  newer; other systems can build from source. Homebrew and WinGet packages are not published yet.
- The desktop app has no screen-reader support and limited keyboard focus navigation (a limit of
  the iced toolkit); every main action has a keyboard shortcut.
- The update check uses the Mozilla root certificates bundled into jsonfmt, so networks that
  intercept TLS with a company certificate make it fail with a TLS error
  ([TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md)).

## v0.1.0 (never published; included in 0.2.0)

First feature-complete version: format, minify, validate, and convert to XML/CSV/YAML, in a
desktop app and a headless CLI. See [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md).

[0.2.0]: https://github.com/ZuhaibSohail163/jsonfmt/releases/tag/v0.2.0
