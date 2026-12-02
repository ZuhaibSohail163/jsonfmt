# Privacy and network behavior (Task 1077)

JSON Formatter (`jsonfmt` and `jsonfmt-gui`) processes your data **locally only**.

- **No network access.** Neither program opens network connections, including the v0.2.0
  features (type generation, queries, comparison, tree view and highlighting all run locally).
  No updates are checked, no telemetry or analytics is collected, and no crash reports are
  sent. v0.2.0 has no update checking (it was deferred to v0.3.0, Task 1063), and an automated
  test rejects any HTTP or TLS dependency. If update checking is added in a later version, it
  will be opt-in and will contact only the project's GitHub releases without sending document
  data, and this page will be updated first ([SPEC.md §10](SPEC.md#10-update-checking-task-1063)).
- **No uploads.** Documents are read from files you choose, standard input or the clipboard,
  and written only to stdout, the output pane, the clipboard (when you press *Copy output*) or
  files you choose.
- **No logs or history.** Nothing is written to disk except the output files you request. The
  atomic-save temporary file lives next to the destination and is renamed or removed at once.
  There are no settings files in v0.1.0.
- **Diagnostics are content-free.** Error messages include file names, line/column numbers and
  JSON paths, but not document values. The one exception is duplicate-key errors, which show
  the key name, escaped and truncated to 64 characters.
- **Clipboard.** The GUI reads the clipboard only when you press *Paste* (or Cmd/Ctrl+V in the
  editor), and writes it only on *Copy output* or Cmd/Ctrl+C.
- **Native file dialogs** are provided by the operating system (on Linux via the XDG desktop
  portal). They see only the folder you browse.

## Licenses

- JSON Formatter is MIT licensed ([LICENSE](../LICENSE)).
- Third-party components and their license texts are listed in `THIRD-PARTY-NOTICES.html`,
  generated from `Cargo.lock` with `cargo about` (configuration: `about.toml`, `about.hbs`) and
  shipped in every installer and CLI archive.
- The license policy is enforced in CI by `cargo deny` (`deny.toml`). Only permissive licenses
  are allowed (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, MPL-2.0, OFL/Ubuntu font licenses, …).
