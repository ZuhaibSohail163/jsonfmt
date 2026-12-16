# Manual QA checklist (SyntaxDesk v0.3.0 UI modernization)

Automated tests cover the GUI's state transitions and widget trees, not real interaction: clicks,
keyboard focus, dragging, resizing, native dialogs and the real clipboard. This checklist covers
those, plus the installed-application branding that only a person can confirm. Record each
result as **Pass**, **Fail** (add a note) or **Not tested**.

Use synthetic data only (the files in `fixtures/` or the samples below), never real documents.

## A. Development build (your own machine)

Run a **debug** build with its preferences redirected to a scratch file, so your installed app
and its settings are untouched:

```powershell
# Windows (PowerShell)
$env:SYNTAXDESK_SETTINGS = "$env:TEMP\syntaxdesk-qa\settings.toml"
cargo run-gui
```

```sh
# macOS / Linux
SYNTAXDESK_SETTINGS=/tmp/syntaxdesk-qa/settings.toml cargo run-gui
```

`SYNTAXDESK_SETTINGS` is honoured by debug builds only. Restarting the app means closing it and
running the same command again. "Cmd/Ctrl" is Cmd on macOS, Ctrl elsewhere.

| # | Area | Steps | Expected | Result |
|---|---|---|---|---|
| A1 | Launch | Start the app | Window "Untitled — SyntaxDesk" with the SyntaxDesk icon in the title bar and taskbar/Dock; JSON Formatter workspace; no settings file is created yet | |
| A2 | Sidebar navigation | Click every tool in the sidebar | Each opens its own workspace (title, description, toolbar); the active row is highlighted; the input text is kept | |
| A3 | Sidebar search | Type `yaml`, then `schema`, then a word that matches nothing; press Enter on a match | Only matching tools are shown; a no-match message appears; Enter opens the first match; the `Ctrl+K` hint disappears while typing | |
| A4 | Ctrl/Cmd+K | Click in the editor, press Cmd/Ctrl+K (also with the sidebar collapsed) | Focus moves to the search box; a collapsed sidebar opens first | |
| A5 | Sidebar collapse | Click the collapse button, then expand from the rail | The sidebar collapses to an icon rail and expands again; tool icons in the rail still open tools | |
| A6 | Ctrl/Cmd+B | Press Cmd/Ctrl+B twice | The sidebar collapses and expands | |
| A7 | Categories | Collapse and expand JSON, Converters, Generators | Each group folds and unfolds; the active tool stays selected | |
| A8 | Shortcuts | Help → Keyboard shortcuts; try Cmd/Ctrl+O, +S, +Shift+F (format), Esc in a menu or dialog | The list matches GUI.md; each shortcut does what it says; Esc closes menus and dialogs | |
| A9 | Menus | Open every File, Edit, View, Tools and Help item | Each item works or opens its dialog; menus close after a choice and on Esc | |
| A10 | Divider | Drag the divider between Input and Output to both ends | The panels resize smoothly; the split stops at 25 % and 75 % | |
| A11 | Live resize | Resize the window slowly from wide to narrow and back | No overlapping or clipped controls; the toolbar moves actions into *More* as it narrows; nothing flickers between layouts | |
| A12 | Minimum size | Shrink the window as far as it goes | It stops at 640 × 420; everything still usable (the sidebar may collapse automatically) | |
| A13 | Narrow overflow | At about 700–1100 px wide, open *More* in Formatter, Diff and a converter | It holds exactly the hidden actions; each works | |
| A14 | Stacked layout | Make the window narrow enough to stack Input above Output | The panels stack vertically; both editors scroll; the divider still works | |
| A15 | Themes | Toggle the theme button; Settings → Theme System / Light / Dark | All surfaces, menus, dialogs, highlighting and the status bar switch; text stays readable | |
| A16 | OS theme (System) | With Theme = System, change the OS between light and dark mode (**only if you are happy to change that OS setting yourself**) | The app follows the OS without restart | |
| A17 | Settings changes | Change indentation, sort keys, CSV formula safety in Settings | The toolbars reflect the change at once; the status bar shows no error | |
| A18 | Persistence | Change theme, indentation (Custom 5), sort keys, CSV formulas, collapse the sidebar, move the divider; restart | Everything is restored; the scratch `settings.toml` holds only those six values | |
| A19 | Reset to defaults | Settings → Reset to defaults; restart | Defaults (System, 2 spaces, sort keys off, escape, sidebar expanded, 50 %) shown and kept after restart; status message "Settings reset to their defaults." | |
| A20 | Indentation range | Formatter: choose Custom… and step through 1 to 16, plus Tab, formatting each time | Output indents with exactly that width (Tab uses tabs); the status bar shows "Spaces: n" | |
| A21 | Format | Paste `{"b":1,"a":[1,2,{"c":null}]}`; Format with and without Sort keys | Pretty-printed; keys sorted only with Sort keys | |
| A22 | Minify | JSON Minify on a formatted document | One line, no spaces | |
| A23 | Validate | Validator on valid JSON, then on `{"a": 1,}` | "Valid JSON"; then "Invalid JSON" with line and column; the message clears after editing | |
| A24 | Tree Viewer | Open `fixtures/valid/` file, Tree Viewer, expand and collapse, *Show more* on a large array | The tree builds on request, expands, collapses; large arrays show in chunks | |
| A25 | JSONPath | Formatter bar and JSONPath workspace: `$.features[*].name`, `$..x`, an invalid query, *Show paths* | Matches (with paths when ticked); invalid query reported without running | |
| A26 | Diff / JSON Patch | JSON Diff with two different documents; switch Differences / JSON Patch; copy and save each view | The list and the patch match; copy/save use the view shown; patch indentation follows the setting | |
| A27 | XML | JSON to XML on the sample | Well-formed XML, highlighted (tags, attributes, entities) | |
| A28 | CSV | JSON to CSV on an array of objects containing `"=SUM(1)"`; try each formula policy | Escape prefixes `'`; Reject refuses with a message; Off keeps it | |
| A29 | YAML | JSON to YAML | Valid YAML, highlighted; Tab indentation gives two spaces (YAML forbids tabs) | |
| A30 | TypeScript | JSON to TypeScript | Interfaces with the header comment, highlighted | |
| A31 | JSON Schema | JSON Schema | A draft 2020-12 schema, JSON-highlighted | |
| A32 | Highlighting | Switch themes with XML, YAML and TypeScript output shown; switch tool after converting | Colors readable in both themes; a previous XML result keeps XML colors after switching tools | |
| A33 | Open file | File → Open (and the open button in the Input header); also `cargo run-gui -- fixtures/valid/<file>.json` | Native dialog; the file loads; the title shows its name | |
| A34 | Save and copy | Save output (new file and over an existing one); Copy output; paste elsewhere | Overwrite asks first; saved bytes equal the output; the clipboard holds the output | |
| A35 | Unsaved data | Edit input, then New, Open, and close the window | Each asks before discarding; Cancel keeps the text | |
| A36 | Tool switching | Run a long conversion, switch tools while it runs | Input, output and the running job are kept; the result lands in the right place | |
| A37 | Background work | Open the 2–5 MB synthetic file (below) and Format | The window stays responsive (menus open, typing works) while the status shows the job | |
| A38 | Cancel | Start Format on the large file, press Cancel/Esc | The job stops; previous output stays; status says it was cancelled | |
| A39 | Previous-operation labels | Convert to XML, then switch to JSON to YAML without running | The output header says "Previous operation: Convert · XML" | |
| A40 | Large-file preview | Open the 2.3 MB synthetic file (over the 2 MiB limit) | The editor shows the first 1 MiB with a "Preview" notice and the full size; actions run on the whole file | |
| A41 | About | Help → About SyntaxDesk | "SyntaxDesk 0.2.1" (version unchanged until release), the tagline, update-check text; no network access until *Check for updates* | |

A large synthetic file for A37/A38/A40 (2.3 MB):

```sh
awk 'BEGIN{printf "["; for(i=0;i<20000;i++){ if(i) printf ","; printf "{\"id\":%d,\"name\":\"item %d\",\"tags\":[\"a\",\"b\"],\"price\":%d.5,\"note\":null}", i,i,i } printf "]"}' > /tmp/large.json
```

## B. Installed application on a disposable Windows VM

Use a **throwaway** Windows 11 VM (not your everyday machine). The CI job `installer (Windows)`
runs the scripted install, upgrade and failure scenarios and uploads screenshots from a Windows
Server runner (artifact `installer-windows-branding-evidence`); this section covers what only a
Windows 11 desktop and a person can confirm. Copy into the VM: the test installer
(`target/release/jsonfmt-gui_<version>_x64-setup.exe`, or the CI artifact) and the published
`jsonfmt-0.2.1-win-x64-setup.exe`.

| # | Check | Steps | Expected | Result |
|---|---|---|---|---|
| B1 | Installer executable | Look at the setup file in Explorer | SyntaxDesk logo, not the generic NSIS icon | |
| B2 | Installer UI | Run it interactively | SyntaxDesk name and logo in the window and its taskbar button | |
| B3 | Start menu | Open Start, search "SyntaxDesk" | Entry "SyntaxDesk" with the logo | |
| B4 | Desktop shortcut | Tick "Create desktop shortcut" on the last page | Desktop icon with the logo; it starts the app | |
| B5 | Title bar, taskbar | Start the app | Logo in the title bar and on the taskbar button | |
| B6 | Alt+Tab | Alt+Tab with the app open | Logo next to "Untitled — SyntaxDesk" | |
| B7 | Explorer | Open `%LOCALAPPDATA%\SyntaxDesk` | `jsonfmt-gui.exe` and `uninstall.exe` show the logo; Properties → Details shows "SyntaxDesk", version 0.2.1.0 | |
| B8 | Installed apps | Settings → Apps → Installed apps | "SyntaxDesk", publisher Zuhaib Sohail, the logo | |
| B9 | Programs and Features | `appwiz.cpl` | Same entry with the logo | |
| B10 | Uninstaller | Start the uninstall from Installed apps, cancel on the first page | Uninstaller window with the logo | |
| B11 | About | Help → About SyntaxDesk | Name and version | |
| B12 | Grouping: Start menu | Start from the Start menu | One taskbar button | |
| B13 | Grouping: desktop | Close; start from the desktop shortcut | One taskbar button, same logo | |
| B14 | Grouping: executable | Close; double-click `%LOCALAPPDATA%\SyntaxDesk\jsonfmt-gui.exe` | One taskbar button | |
| B15 | Pin | Right-click the taskbar button → Pin to taskbar; close the app | The pinned icon stays, with the logo | |
| B16 | Pinned launch | Click the pin | The window opens **on** the pinned button (no second button) | |
| B17 | Reopen | Close and click the pin again; also start from Start menu and from the desktop shortcut while pinned | Always the pinned button; never a duplicate | |
| B18 | Upgrade path | Fresh VM snapshot: install v0.2.1, pin it, then run the SyntaxDesk installer | JSON Formatter disappears from Start and Installed apps; SyntaxDesk appears; the old pin stops working (expected, packaging/nsis/README.md) and a new pin works; `jsonfmt --version` in a new terminal runs from `%LOCALAPPDATA%\SyntaxDesk` | |
| B19 | Upgrade warning | Fresh snapshot: install v0.2.1, start it, open `%LOCALAPPDATA%\JSON Formatter\jsonfmt.exe` in another program that locks it (or keep `jsonfmt` running in a terminal), run the SyntaxDesk installer interactively | SyntaxDesk installs; a warning names the old folder and explains how to finish; SyntaxDesk works | |

If B12–B17 show a second taskbar button or a generic icon, record which launch path causes it:
the shortcuts deliberately carry no explicit AppUserModelID (packaging/nsis/README.md), and the
alternative would need the app to set the same ID at start-up.

## C. macOS and Linux packages

| # | Check | Steps | Expected | Result |
|---|---|---|---|---|
| C1 | macOS disk image | Open the `.dmg` | Volume "SyntaxDesk" containing `SyntaxDesk.app` with the logo | |
| C2 | macOS app | Drag to Applications, start it | Logo in Finder, Dock, Cmd+Tab; About shows SyntaxDesk; `defaults read /Applications/SyntaxDesk.app/Contents/Info CFBundleIdentifier` prints `io.github.zuhaibsohail163.jsonfmt` | |
| C3 | Linux `.deb` | `sudo apt install ./jsonfmt-<v>-linux-x64.deb` | Package `json-formatter`; menu entry "SyntaxDesk" with the logo; `/usr/share/applications/jsonfmt-gui.desktop` | |
| C4 | Linux `install.sh` | `sh install.sh --version <v>` on a desktop session | Menu entry "SyntaxDesk" with the logo (`Icon=` points to `~/.local/share/jsonfmt/jsonfmt-gui.png`); some desktops need a log-out to refresh icons | |

## D. v0.3.0 tools (Tasks 1128–1137)

Development build as in section A, on each OS. Samples: `fixtures/valid/people.json`, and
small files you type yourself (one line each is enough). Never use real data for redaction.

| # | Area | Steps | Expected | Result |
|---|---|---|---|---|
| D1 | Sidebar | Expand JSON, Converters, Generators | New entries JSON Lines, JSON Repair, JSON Patch, JSON Redact; JSON to JSON Lines, CSV to JSON, YAML to JSON; JSON to C#, Python, Rust, each with an icon and tooltip; nothing else in the shell changed | |
| D2 | Tool search | Cmd/Ctrl+K, type `ndjson`, then `serde`, then `redact` | JSON Lines, JSON to Rust and JSON Redact are found; Enter opens the first match | |
| D3 | JSON Lines | Type `{"a":1}` Enter `{"a":2}` in the input, JSON Lines → Validate | "Valid JSON Lines (2 records)." | |
| D4 | JSON Lines error | Add an empty line between the two records, Validate | Error naming line 2 (blank line); no output change | |
| D5 | Open `.jsonl` / `.csv` / `.yaml` | File → Open a `.jsonl`, then a `.csv`, then a `.yaml` file (the dialog offers these filters) | Each selects its tool and the status says "… Showing JSON Lines / CSV to JSON / YAML to JSON." | |
| D6 | CSV options | CSV to JSON with `a;b` / `1;x`: delimiter Semicolon, Detect types on, then Header row off | Objects `{"a": 1, "b": "x"}`; with Header row off, `column1`, `column2` | |
| D7 | Repair | Input `{a: 'x', // c` Enter `}`; JSON Repair → Repair | Output `{"a": "x"…}` strict JSON; the status lists the repairs with line and column, never the text `x` | |
| D8 | Use as input | After D7, edit the input, then *Use as input* | A confirmation asks first; after confirming, the input is the repaired JSON and the window title keeps the file name | |
| D9 | Patch from file | Open `fixtures/valid/people.json`; JSON Patch → *Apply patch file…*, pick a file with `[{"op":"remove","path":"/0"}]` | Native dialog opens; the output is the array without its first element | |
| D10 | Patch from clipboard | Copy `{"x":null}` with Merge Patch selected on an object input, *Apply from clipboard* | Member `x` removed; with JSON Patch selected the same text is an error naming the patch | |
| D11 | Redact | People input, Keys `email`, Redact; then JSONPath `$[0].name` | Values replaced by `[REDACTED]`; the status shows only a count. Restart the app: the Keys field is empty | |
| D12 | Generators | JSON to C#, Python, Rust → Generate; *Save output…* | Types shown; suggested names end `.cs`, `.py`, `.rs` | |
| D13 | Find | Cmd/Ctrl+F in an input with several `name`; type `name` | Find bar above the input, focus in its field; "1 of N"; matches highlighted in bold color; the current one in a second color and scrolled into view | |
| D14 | Next / previous | Enter, Enter, Shift+Enter in the Find field; the up and down buttons | Moves forward, forward, back; wraps at the ends | |
| D15 | Replace | Ctrl+H (Windows/Linux) or Cmd+Option+F (macOS); Replace with `title`; *Replace* | Replace row shown; current match replaced and the next selected; the input is marked unsaved and the output "out of date" | |
| D16 | Replace all | *Replace all* | Confirmation "Replace N matches in the input? This cannot be undone."; Cancel keeps the text; confirming replaces all | |
| D17 | Esc | With the Find bar open and a job running, press Esc twice | First Esc closes the Find bar, the second cancels the job | |
| D18 | Large input | Open the 2.3 MB file from A40; Cmd/Ctrl+F | Find is refused with a status message (read-only preview) | |
| D19 | Existing shortcuts | Cmd/Ctrl+Shift+F/M/L/E, Cmd/Ctrl+K/B/O/S/N with the Find bar open | All work as before | |
| D20 | Themes | Repeat D13 and D7 in Cloud Light and Midnight Dark | Highlights and new toolbars readable in both themes | |
| D21 | JSON Lines empty dataset | JSON to JSON Lines on `[]`, Save output as `empty.jsonl`; then `jsonfmt validate empty.jsonl` | Empty output; the saved file is 0 bytes; the CLI prints "valid JSON Lines (0 records)". In the JSON Lines tool, Validate on an empty editor says "Valid JSON Lines (0 records)." and To JSON array gives `[]`; Format on an empty editor still says "Type, paste or open some JSON first." | |

CLI counterparts (any OS, release build): `jsonfmt validate --jsonl`, `repair --check` (exit 0
and 6), `patch` (atomic: a failing `test` writes nothing), `redact -k password` (stderr shows
only a count), `convert --to json` on `.csv` and `.yaml`. The automated CLI tests cover these.
Check them by hand only on Linux and macOS, where no person has run them yet.
