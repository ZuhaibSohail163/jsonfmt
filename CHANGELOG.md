# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow
[Semantic Versioning](https://semver.org/). **No version has been released yet**: there is no
tag and no published release (see [docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md)).
The section of a version becomes the body of its GitHub release (`scripts/release-notes.sh`),
so write it for users.

## [0.2.0]: unreleased

First public release. It includes everything from the unreleased v0.1.0 (format, minify,
validate, convert to XML/CSV/YAML, desktop app and headless CLI) plus the features below.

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
- Packaging: no AppImage (it was never smoke-tested); Linux has the `.deb` and the portable
  archive. Release builds are started manually and produce a draft release only.

### Not included

- Automatic installation of updates (task 1117, v0.3.0): it needs signed releases to be done
  safely. Updates are installed by hand with the shown steps.

### Unchanged

- Existing commands, options, outputs (all golden files byte-identical) and exit codes 0–5.
  `diff` adds exit code 6 ("documents differ"; not an error). `update` uses 0 (checked) and 3
  (could not check). No command other than `update` uses the network.

### Fixed

- `jsonfmt-gui query …`, `jsonfmt-gui diff …` (and `update`) are refused with a pointer to the
  CLI, like the other CLI commands, instead of being treated as a file name.
- Dependency: `pin-project-lite` 0.2.17 (yanked upstream; failed the CI `cargo-deny` job) →
  0.2.19.

## v0.1.0 (not yet released)

First feature-complete version: format, minify, validate, and convert to XML/CSV/YAML, in a
desktop app and a headless CLI. See [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md).
