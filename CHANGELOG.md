# Changelog

Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Versions follow
[Semantic Versioning](https://semver.org/). **No version has been released yet**: there is no
tag and no published release (see [docs/RELEASE_CHECKLIST.md](docs/RELEASE_CHECKLIST.md)).

## [0.2.0]: not yet released

The workspace version is 0.2.0 (`Cargo.toml`) on `feature/v0.2.0`. It has not been tagged or
published; public release still needs CI on all three platforms and the release-checklist gates.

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

### Changed

- The "unsupported output format" message and `convert --help` list the two new targets.
- GUI: a crashed background task is reported as an internal error rather than an I/O error.

### Not included

- Update checking: deferred to v0.3.0 (task 1063). v0.2.0 is fully offline and has no HTTP or
  TLS dependency ([SPEC.md §10](docs/SPEC.md#10-update-checking-task-1063)).

### Unchanged

- Existing commands, options, outputs (all golden files byte-identical) and exit codes 0–5.
  `diff` adds exit code 6 ("documents differ"; not an error).

### Fixed

- Dependency: `pin-project-lite` 0.2.17 (yanked upstream; failed the CI `cargo-deny` job) →
  0.2.19.

## v0.1.0 (not yet released)

First feature-complete version: format, minify, validate, and convert to XML/CSV/YAML, in a
desktop app and a headless CLI. See [docs/IMPLEMENTATION_STATUS.md](docs/IMPLEMENTATION_STATUS.md).
