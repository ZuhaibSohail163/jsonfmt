# Release-candidate test record

A template for Gate 3 of [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md). For each candidate, copy
this file (for example to `docs/release-records/v0.2.0-rc.1.md`) or paste it into the release
PR, and fill in one platform section per machine. Steps and expected results are defined in
[TESTING.md](TESTING.md#manual-gui-smoke-test); the short expectations below are reminders, not
replacements.

Rules:

- Test the candidate's **downloaded** packages, never a local build.
- Record what actually happened. A step that was not run is `NOT RUN` with a reason, never
  `PASS`.
- Evidence: a screenshot file name, terminal output, or a short description of what was seen.
- Status values: `PASS` · `FAIL` · `NOT RUN` · `N/A` (step does not apply to this platform).

## Candidate

| Field | Value |
|---|---|
| Candidate tag | `v0.2.0-rc.N` |
| Release workflow run | (link) |
| Commit | (full SHA from the draft's target) |
| Draft release | (link) |

## Platform: _(copy this section per machine)_

| Field | Value |
|---|---|
| Operating system and version | e.g. Windows 11 23H2 · Ubuntu 24.04 (Wayland) · macOS 15.2 |
| Architecture | x86_64 / arm64 |
| Desktop session | (Linux: X11 or Wayland) |
| Tester | |
| Date | YYYY-MM-DD |

| Artifact file name | SHA-256 verified (`SHA256SUMS`) | Attestation verified (`gh attestation verify`) |
|---|---|---|
| | yes / no | yes / no |
| | yes / no | yes / no |

| Test | Expected result (summary) | Actual result | Status | Notes and evidence |
|---|---|---|---|---|
| I1 | checksum OK; attestation verified from `release.yml` | | | |
| I2 | installs without errors (Windows: no admin prompt) | | | |
| I3 | documented warning; documented allow procedure works (record the exact wording) | | | |
| I4 | `jsonfmt --version` (new terminal) and *About* show 0.2.0 | | | |
| I5 | portable / CLI-only archive runs from the extracted folder, version 0.2.0 | | | |
| I6 | uninstall removes program, menu entry, PATH entry | | | |
| C1 | CLI smoke script passes | | | |
| C2 | `jsonfmt update --check` / `--json`: exit 0, correct result, nothing installed | | | |
| C3 | Linux only: CLI works without a display | | | |
| 1 | window opens with `people.json`, correct title | | | |
| 2 | Format / Minify work; Validate shows line and column for invalid input | | | |
| 3 | XML and YAML output; CSV "reject" error names `$[2].name` | | | |
| 4 | edit → "out of date" and "•" in the title | | | |
| 5 | Open with unsaved edits → "Discard them?" → Cancel keeps text | | | |
| 6 | Save output over an existing file → "Replace it?" → file correct | | | |
| 7 | copy output / Paste (replace) / editor paste behave as documented | | | |
| 8 | System / Light / Dark readable; narrow window stacks panes, all controls visible; compact JSON wraps, nothing hidden at the right edge | | | |
| 9 | `big.json` → "Large file" notice (first 1 MiB shown); Format and Save work | | | |
| 10 | close with unsaved edits → confirmation → Cancel keeps window | | | |
| 11 | JSONPath `$[*].name` → 3 matches; `$[` → error, nothing runs | | | |
| 12 | TypeScript / JSON Schema output; suggested save names | | | |
| 13 | Compare with clipboard / file; invalid file error names the file | | | |
| 14 | tree view expand/collapse; `big.json` → *Show 500 more*; smooth | | | |
| 15 | highlighting readable in all themes; editing normal | | | |
| 16 | *Check for updates…*: result within 10 s, Cancel, offline message; *About* offline; `jsonfmt-gui update` refused | | | |

## Summary

| Platform | Result | Blocking problems (issue links) |
|---|---|---|
| Windows x64 | | |
| Linux x86_64 X11 | | |
| Linux x86_64 Wayland | | |
| macOS Apple Silicon | | |
| macOS Intel | | |

Sign-off (maintainer, date): ________
