# Privacy and network behavior (Task 1077)

SyntaxDesk (the desktop app `jsonfmt-gui`, published as JSON Formatter up to v0.2.x) and the
`jsonfmt` command process your data **locally only**.

- **No network access, except an update check you start yourself.** Formatting, conversion,
  type generation, queries, comparison, the tree view and highlighting all run locally. No
  telemetry or analytics is collected, no crash reports are sent, and there is no account.
- **Update checks (v0.2.0).** Only when you run `jsonfmt update` or choose *Help → Check for
  updates…*, the program sends one HTTPS request to GitHub
  (`api.github.com/repos/ZuhaibSohail163/jsonfmt/releases`) to read the public list of
  releases ([SPEC.md §10](SPEC.md#10-update-checking-task-1063)).
  - **What is sent:** the request line and the headers `User-Agent: jsonfmt/<version>` (GitHub
    requires one), `Accept` and `X-GitHub-Api-Version`. Like any connection, it reveals your IP
    address to GitHub and to any proxy you configured
    ([GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)).
  - **What is never sent:** document content, file names, paths, settings, identifiers or
    cookies.
  - **Never automatic:** nothing is checked at startup or in the background, so there is nothing
    to switch off. No result is stored. If the check fails (offline, timeout), only the check
    reports an error; startup and every other feature are unaffected.
  - **Nothing is installed:** the result shows a download link and instructions. Downloads
    happen in your browser, and installation is up to you.
  - **Enforcement:** an automated test allows the HTTP client only in the update-check code,
    and another checks that no other CLI command connects to the network. If background
    checks are ever added, they will be opt-in, can be turned off, and this page will be
    updated first.
- **Installation scripts (v0.2.1).** `install.sh` and `install.ps1` are separate from the
  programs and run only when you start them. They download the release files from GitHub
  (`api.github.com` for the latest version number, `github.com` release downloads) and send
  nothing else. `GITHUB_TOKEN`, if you set it, is sent only to `api.github.com`, never with
  the downloads ([INSTALL.md](INSTALL.md)).
- **No uploads.** Documents are read from files you choose, standard input or the clipboard,
  and written only to stdout, the output pane, the clipboard (when you press *Copy output*) or
  files you choose.
- **No logs or history.** Nothing is written to disk except the output files you request and
  the desktop app's preferences file (next item). The atomic-save temporary file lives next to
  the destination and is renamed or removed at once. The `jsonfmt` command writes no settings.
- **Preferences (desktop app, v0.3.0).** SyntaxDesk stores six preferences in one small file
  in your per-user configuration folder: theme, default indentation, sort keys, CSV formula
  safety, whether the sidebar is collapsed, and the divider position
  ([GUI.md](GUI.md#preferences-v030) has the locations and the format).
  - **Never stored:** document content, output, file names or paths, recent files, JSONPath
    queries, comparison inputs, clipboard contents, window titles or identifiers.
  - The file stays on your computer and is never sent anywhere, including by the update check.
  - Uninstalling and upgrading leave it in place. Delete the `SyntaxDesk` (Linux: `syntaxdesk`)
    folder to remove it, or use *Settings → Reset to defaults* to return to the defaults.
    Without a per-user configuration folder, nothing is written and the preferences last for
    the session only.
  - Up to v0.2.x the app kept no settings files.
- **Diagnostics are content-free.** Error messages include file names, line/column numbers and
  JSON paths, but not document values. The one exception is duplicate-key errors, which show
  the key name, escaped and truncated to 64 characters.
- **Clipboard.** The GUI reads the clipboard only when you press *Paste* (or Cmd/Ctrl+V in the
  editor), and writes it only on *Copy output* or Cmd/Ctrl+C.
- **Native file dialogs** are provided by the operating system (on Linux via the XDG desktop
  portal). They see only the folder you browse.

## Licenses

- SyntaxDesk and `jsonfmt` are MIT licensed ([LICENSE](../LICENSE)). The Windows installer
  template is adapted from cargo-packager (MIT,
  [packaging/nsis/LICENSE-cargo-packager-MIT](../packaging/nsis/LICENSE-cargo-packager-MIT)).
- Third-party components and their license texts are listed in `THIRD-PARTY-NOTICES.html`,
  generated from `Cargo.lock` with `cargo about` (configuration: `about.toml`, `about.hbs`) and
  shipped in every installer and CLI archive.
- The license policy is enforced in CI by `cargo deny` (`deny.toml`). Only permissive licenses
  are allowed (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, MPL-2.0, OFL/Ubuntu font licenses, …).
