# SyntaxDesk desktop app (`jsonfmt-gui`)

The desktop app is built with [iced](https://iced.rs) 0.14 and uses the same engine as the
`jsonfmt` CLI (see [SPEC.md §9](SPEC.md#9-intended-presentation-differences-between-gui-and-cli-task-1089)
for the few intentional presentation differences).

## Launching

- From the Start menu / Applications / desktop entry: **SyntaxDesk** (releases up to v0.2.x:
  *JSON Formatter*). The program is still called `jsonfmt-gui`.
- From a terminal: `jsonfmt-gui` or `jsonfmt-gui data.json` (opens the file).
  `jsonfmt-gui --help` lists the keyboard shortcuts.
- Each launch opens its own window. *Decision (Task 1042):* there is no single-instance
  forwarding. A second launch opens a second, independent window, and CLI
  invocations are never affected.

## Layout

*v0.3.0 (in development):* the window is titled **SyntaxDesk** and uses the SyntaxDesk shell
(reference design UI2, [assets/design/](../assets/design/README.md); screenshots in
[assets/design/screenshots/](../assets/design/screenshots/)). Installed names (Start menu,
Installed apps, `SyntaxDesk.app`, the Linux launcher) say SyntaxDesk. `jsonfmt-gui --help`
starts with "SyntaxDesk <version> (desktop app)", while `jsonfmt-gui --version` still prints
`jsonfmt-gui <version>` because scripts compare it. The formatter tool keeps the name
*JSON Formatter*.

```
┌──────────────────────────────────────────────────────────────────────────────────────┐
│ { } SyntaxDesk │ File  Edit  View  Tools  Help                              [☀/☾]    │
├──────────────────┬───────────────────────────────────────────────────────────────────┤
│ [🔍 Search tools]«│ [{}] JSON Formatter                                               │
│ JSON           ˄ │      Format, indent and organize JSON data.                       │
│  {} Formatter    │ [Format] [Minify] [Validate] [Convert ▾] [Generate ▾] [Compare ▾] │
│  ⇲  Minify       │ │ Indentation: [2 spaces ▾] [☐ Sort keys]                            │
│  …               ├────────────────────────────────┬──────────────────────────────────┤
│ CONVERTERS     ˄ │ Input · Untitled • unsaved 📂📋+│ Output · Format · JSON · 202 B ⧉💾│
│ GENERATORS     ˄ │ editable, highlighted text     │ [Text][Tree] read-only text/tree │
│                  ├────────────────────────────────┴──────────────────────────────────┤
│ ⚙ Settings       │ 🔍 JSONPath [$.items[*].name]              [▷ Run Query] ☐ paths  │
│ ↻ Check for Upd. │ ✓ Format done in 7 ms.  ✕   Ln 1, Col 1 | 14 lines | 202 bytes | … │
│ ⓘ About  v0.3.0  │                                                                   │
└──────────────────┴───────────────────────────────────────────────────────────────────┘
```

- **Menu bar** (in the window, below the native OS title bar): File (New, Open…, Save output
  as…, Exit), Edit (Paste (replace input), Copy output, Select all input, Find…, Replace…), View (Search tools,
  Collapse/Expand sidebar, Output as text, Input as tree, Theme: System / Cloud Light /
  Midnight Dark), Tools (Format, Minify, Validate, Convert, JSONPath query… (opens that
  workspace), Tree view of the input, Compare with file/clipboard, Cancel), Help (Keyboard
  shortcuts and the existing Help items, About SyntaxDesk). The sun/moon button at the right
  toggles light and dark. Menus close on Esc, on a click outside and on any shortcut.
  Disabled entries follow the same rules as the toolbar.
- **Sidebar**: tools grouped as JSON (Formatter, Minify, Validator, Tree Viewer, JSONPath Query,
  Diff, and since v0.3.0 JSON Lines, Repair, Patch, Redact), Converters (to XML, CSV, YAML,
  JSON Lines; CSV to JSON, YAML to JSON) and Generators (to TypeScript, JSON Schema, C#, Python,
  Rust); each group collapses. The search box (Cmd/Ctrl+K, shown in the empty field as in UI2) filters by name, group and keywords; Enter opens the
  first match. The footer holds Settings, Check for Updates and About SyntaxDesk with the
  version. Cmd/Ctrl+B or the « button collapses it to an icon rail with tooltips.
- **Selecting a tool never changes your data**: the input, its unsaved state, the output, a
  running operation, the last validation verdict and a comparison all stay. Each tool has its
  own workspace (below); the output panel names the operation that produced it, and output
  from another tool's operation is labeled "Previous operation: …". Only an explicit action
  (a primary button, a menu entry or a shortcut) runs anything.
- **Toolbar**: one primary (blue) action per workspace and only the options that change its
  result. Secondary buttons are neutral. In the Formatter, when the workspace is narrower than
  900 px, Convert, Generate and Compare move into a **More ▾** menu; below 720 px Minify and
  Validate move there too, so the toolbar fits on one row from 1280 px down (also at 1100 px
  with the sidebar expanded). Every entry hidden from the toolbar is in More and in the Tools
  menu.
- **Panels**: Input and a result panel side by side with a draggable divider (25–75 %; the
  position is remembered). In the Formatter the JSONPath bar sits below them.
- **Status bar**: the last status message (dismissable) or the running operation with Cancel;
  on the right, facts about the **input**: cursor line and column (columns count characters,
  not bytes), line count, size, UTF-8, indentation setting and the format the active tool
  reads the input as (JSON, JSON Lines, CSV or YAML). A large file
  shown as a preview reports its full size and line count, labeled "Preview: first 1 MiB"; the
  read-only output has no cursor position. Counts are updated when the input changes, never
  while drawing.
- **Responsive**: the sidebar collapses to the rail automatically below 960 px of width (it can
  still be opened; it then takes its width from the workspace until collapsed again); below 760 px the panels stack vertically; below 600 px
  of height the header is compact. The minimum window size is 640×420.
- **Settings** (sidebar footer): theme, indentation, sort keys and CSV formula safety, plus
  *Reset to defaults*. They are remembered between launches, together with the sidebar state
  and the divider position ([Preferences](#preferences-v030)).
- Nothing is cut off at the right edge. The toolbar wraps onto further lines in narrow windows.
  Status messages wrap, including long file paths. The input and output text wraps inside its
  pane, also compact (minified) JSON without spaces, which wraps inside long tokens when
  needed; the panes scroll vertically, so there is no horizontal scrolling.
- Unavailable actions are disabled, and their tooltip says why (e.g. "Type, paste or open JSON
  to enable", "Run an operation to produce output first").
- The output header shows "out of date (input changed)" after you edit the input.

## Workspaces (v0.3.0)

Every tool in the sidebar opens its own workspace over the same input and output. Screenshots:
[assets/design/screenshots/phase3/](../assets/design/README.md#screenshots).

| Workspace | Primary action | Options | Result panel |
|---|---|---|---|
| JSON Formatter | Format | Minify, Validate, Convert ▾, Generate ▾, Compare ▾ (or More ▾), Indentation, Sort keys; JSONPath bar below the panels (query field, Run Query, Show paths) | Output with *Text* / *Tree* |
| JSON Minify | Minify | Sort keys | Output |
| JSON Validator | Validate | – | Verdict card: "Valid JSON" with the top-level type, or "Invalid JSON" with line, column and the message. Nothing is shown as valid before validation has finished; a cancelled, superseded or crashed run leaves no verdict, and an edit marks the verdict out of date |
| JSON Tree Viewer | Build tree / Refresh tree | Collapse all | Tree (lazy rows, 500-child chunks, virtual scrolling as below). The tree is rebuilt only when you ask; switching to the workspace or editing the input never rebuilds it |
| JSONPath Query | Run Query (Enter also runs) | query field, Show paths | Results |
| JSON Diff | Compare with file… | Compare with clipboard, Patch indentation | *Differences* / *JSON Patch* |
| JSON to XML / CSV / YAML | Convert to XML / CSV / YAML | Indentation (not for CSV), Sort keys, CSV formulas (CSV only) | Output |
| JSON to TypeScript / JSON Schema | Generate TypeScript / JSON Schema | Indentation, Sort keys | Output |
| v0.3.0 tools | see [Transformations and import](#transformations-and-import-v030-tasks-11281136) | | |

The options are the same settings as in the Formatter and in Settings, and they are
remembered between launches. They mean the same as in the CLI. YAML always indents with
spaces: Tab is written as 2 spaces (the tooltip says so).

**Indentation** offers 2, 4 and 8 spaces, Tab and *Custom…*. Custom shows a second drop-down
with every width from 1 to 16 spaces, the same range as the CLI's `--indent`. The setting
applies to every operation that indents: Format, the XML, YAML, TypeScript and JSON Schema
conversions, query results and the JSON Patch view. The default is 2 spaces.

**JSONPath** is available in two places, with the same engine and options:

- the bar under the Formatter's panels;
- the JSONPath Query workspace (sidebar, or Tools → JSONPath query…), whose toolbar has the
  query field, Run Query and Show paths.

Both run the query on the input and show the matches in the result panel.

## Type generation and JSONPath queries (Tasks 1058, 1059)

- **TypeScript / JSON Schema:** pick *to TypeScript* or *to JSON Schema* in the Convert
  picker and press Convert. The output is TypeScript declarations or a draft 2020-12 schema
  inferred from the input as one sample (rules in [SPEC.md §4.5–4.6](SPEC.md#45-typescript-declarations-task-1058)).
  *Save output…* suggests `name.ts` or `name.schema.json`. The indent and *Sort keys*
  settings apply.
- **JSONPath query:** type an RFC 9535 query in the *JSONPath* box (for example
  `$.store.book[?@.price < 10].title`) and press Enter or *Run query*. The output pane shows a
  JSON array of the matches, and the status bar shows how many matched. *Show paths* adds each
  match's normalized path (`$['store']['book'][0]`). An invalid query is reported in the
  status bar with its character position, and nothing runs. Queries use RFC 9535 JSONPath;
  jq syntax is not supported. Whitespace around the query is
  ignored in the GUI. Queries run on a background thread like every other operation, and
  their work and output are bounded ([SPEC.md §4.7](SPEC.md#47-jsonpath-queries-task-1059)).

## Transformations and import (v0.3.0, Tasks 1128–1136)

New sidebar tools. Each opens a workspace from the existing templates; nothing changes the input
without an explicit action. The rules are the CLI's ([SPEC.md §4.9–4.16](SPEC.md#49-json-lines-output-task-1128)).

| Workspace (group) | Primary action | Options | Result |
|---|---|---|---|
| JSON Lines (JSON) | Validate | Minify, To JSON array, Indentation, Sort keys | Status "Valid JSON Lines (N records)", or the output. Errors give the record's line. Validate, Minify and To JSON array accept an empty editor as an empty dataset ("Valid JSON Lines (0 records).", empty output, `[]`); blank lines alone are a blank record. Every other tool still refuses an empty editor; JSON to JSON Lines on `[]` gives empty output, saved as a 0-byte file |
| JSON Repair (JSON) | Repair | Use as input | The repaired JSON; the status bar lists the first 3 repairs by line, column and kind ("N more"), or says that the input is already valid |
| JSON Patch (JSON) | Apply patch file… | Apply from clipboard, *JSON Patch (RFC 6902)* / *Merge Patch (RFC 7396)*, Indentation, Sort keys | The patched document. An error names the operation (from 0) and its pointer |
| JSON Redact (JSON) | Redact | Keys (comma-separated), JSONPath, Replace with (default `[REDACTED]`), Match case, Indentation, Sort keys | The redacted document; the status bar gives only the count |
| JSON to JSON Lines (Converters) | Convert to JSON Lines | Sort keys | One compact record per line |
| CSV to JSON / YAML to JSON (Converters) | Convert to JSON | CSV: Field delimiter, Header row, Detect types; both: Indentation, Sort keys | A JSON document |
| JSON to C# / Python / Rust (Generators) | Generate C# / Python / Rust | Indentation, Sort keys | Types inferred from the input as one sample |

- **Repair → Use as input** replaces the input with the repaired JSON, keeping the file name.
  When the input has unsaved edits, a confirmation asks first ("Replace the whole input with the
  repaired JSON"). Saving stays a separate, deliberate step: *Save output…* writes the repaired
  text and never overwrites the input file without the usual overwrite confirmation.
- **Patch** reuses Compare's second-document handling: *Apply patch file…* opens a file dialog
  and *Apply from clipboard* reads text from the clipboard. The patch is applied to the input on
  a background thread.
- **Redact** fields are not remembered between launches. Redaction is best-effort, as in the CLI.
- **Opening a file** whose name ends in `.jsonl`/`.ndjson`, `.csv` or `.yaml`/`.yml` selects the
  JSON Lines, CSV to JSON or YAML to JSON tool and says so in the status bar
  ("… Showing CSV to JSON."). The Open dialog has filters for these types.
- *Save output…* suggests `.jsonl`, `.cs`, `.py` or `.rs` for those outputs.

## Find and Replace (Task 1137)

Find and Replace work in the **input** editor while it is editable (up to 2 MiB). In large-file
mode the input is a read-only preview, so Find is refused with a status message.

- **Cmd/Ctrl+F** opens the Find bar above the input. **Ctrl+H** (Windows, Linux) or
  **Cmd+Option+F** (macOS) opens it with the Replace row. The Edit menu has *Find…* and
  *Replace…*. A selection within one line becomes the search text.
- Matching is literal text, case-insensitive unless *Match case* is on, and never crosses a
  line. The bar shows "2 of 7", "No matches" or "10000+" (counting stops at 10,000).
- **Enter** in the Find field goes to the next match and **Shift+Enter** to the previous one,
  also with the up and down arrow buttons. The search wraps around the document. The current match is selected
  in the editor and scrolled into view.
- Matches are shown in the input as bold text in a highlight color, and the current match in a
  second color of a different hue (in Midnight Dark, the theme's blue accent text against
  orange). The editor draws its selection only while it has focus, so the colors keep the
  matches visible while you type in the Find field.
- **Replace** replaces the current match and moves to the next one. Each replacement is a
  normal edit, so the input becomes unsaved.
- **Replace all** asks first: "Replace N matches in the input? This cannot be undone." The
  editor has no undo history, so this is the only protection. Line endings are kept.
- **Esc** closes the Find bar first, before it cancels a running operation.

## Comparing documents (Task 1060)

*Compare with file…* (or *Compare with clipboard*) compares the input, as the left document,
with a second document. The comparison is structural: formatting and member order never
count, arrays are compared by position, and numbers by value
([SPEC.md §4.8](SPEC.md#48-structural-comparison-task-1060)). The output pane shows one line
per difference, colored by kind: `+` added (green), `-` removed (red), `~` changed (amber).
The line prefix also marks the kind, so the colors are not the only cue. A summary line ends
the list. *Save output…* suggests `name.diff.txt`. If either document is not valid JSON, the
status bar names it, for example `clipboard text: invalid JSON at line 1, column 4: …`. The
comparison runs on a background thread, and an edit to the input while it runs discards the
result, as for every operation.

In the JSON Diff workspace the result panel has two views of the same comparison:
*Differences* (the list above) and *JSON Patch* (an RFC 6902 patch from the input to the second
document, produced by the core exactly as `jsonfmt diff --format json-patch`, with the
informational `"old"` values of [SPEC.md §4.8](SPEC.md#48-structural-comparison-task-1060),
indented with the *Patch indentation* setting). Both are computed in one background run, so switching views is
instant and runs nothing. *Copy output* and *Save output…* use the view that is shown; the
save dialog suggests `name.diff.txt` or `name.patch.json`. The output header names the view,
the second document and the counts. Running another operation ends the comparison, and an edit
to the input marks it out of date.

## Tree view (Task 1061)

*Tree view* (from the Formatter or the Tree Viewer; from any other workspace it opens the
Tree Viewer), the *Build tree* button, or the *Tree* switch above the Formatter's output,
parses the input on a background thread and shows it as an expandable tree. Each row shows the member name or `[index]`, the
value (scalars) or a count (`{3 members}`, `[120 items]`), and the JSON type. Click ▸ or ▾ to
expand or collapse a node; *Collapse all* folds everything except the root. The tree is
read-only: expanding and collapsing never changes the input.

- **Large documents:** only expanded nodes produce rows, and a node shows its children 500 at
  a time with a *Show 500 more* row. Only the rows inside the visible area are built as
  widgets, so a document with a million elements opens immediately and scrolls smoothly.
  Large-file preview mode (inputs over 2 MiB) works too, because the tree uses the whole
  document.
- After you edit the input, the header says the tree is out of date. *Tree view* or the
  *Tree* switch rebuilds it. Invalid input shows the usual error in the status bar.
- *Text* switches back to the output text; running any operation also shows its output.

## Syntax highlighting (Task 1062)

The input editor and JSON outputs (Format, Minify, JSON Schema, query results, JSON Patch) are
highlighted: member names, strings, numbers, booleans, `null`, punctuation and invalid text
each have their own color. Invalid text is also bold. Comparison output uses the `+`/`-`/`~`
colors above.

Since v0.3.0, XML, YAML and TypeScript output has its own lexical highlighting:

- **XML:** tags, attribute names and values, comments, CDATA and entity references.
- **YAML:** keys, strings, numbers, booleans, null, comments, anchors, tags and indicators.
- **TypeScript:** keywords, type names, member names, strings, numbers and comments.

CSV output stays plain text. JSON Lines is highlighted as JSON. C#, Python and Rust output is plain
text in v0.3.0. The language follows the format of the output itself, not the
selected tool, so output from a previous operation keeps its colors. The colors have
separate light and dark sets, each checked by a test to reach at least 4.5:1 contrast (WCAG AA)
on the theme's editor background. Highlighting uses iced's built-in editor highlighter
interface. It is incremental (only changed lines are re-colored) and does not change editing,
selection, cursor movement, copy or paste.

**Limits:** highlighting is lexical, line by line, and never parses the document.

- A member name whose `:` is on the next line is colored as a string.
- An XML comment, a CDATA section or a YAML block scalar that spans several lines is colored
  line by line.
- Structural errors such as a missing comma are not marked; Validate reports them with a
  location.

The tokenizers live in `jsonfmt-core` (`domain/syntax/`). Tests run them on every prefix of
every line, so truncated or malformed text never makes them fail.

## Help menu and update checks (Task 1063)

The *Help* menu (and the sidebar footer) has **Check for updates…** and **About
SyntaxDesk**. Both open the same dialog, which shows the installed version. *Check for updates*
starts a check at once, and *About* waits until you press *Check for updates*.

- **Only when you ask.** The app never checks at startup or in the background, stores no
  setting, and sends nothing from your documents. The check reads the public release list from
  GitHub over HTTPS on a background thread; the window stays responsive
  ([SPEC.md §10](SPEC.md#10-update-checking-task-1063), [PRIVACY.md](PRIVACY.md)).
- **Result** (v0.3.0: a compact software-update dialog; the release description is **not**
  shown in the app, it stays on the GitHub release page):
  - *A new update is available*: the installed and latest versions side by side (with how this
    copy was installed and the release date), one line of guidance, and **Later**, **Update
    instructions** and **Open GitHub Releases** (the release's page in your web browser);
  - *You're up to date*: the installed version and **OK**;
  - *Update instructions* shows only what fits this platform and installation, with **Copy
    command** where there is a command. Nothing is run, and opening the instructions changes
    nothing:

    | Installation | Instructions |
    |---|---|
    | Windows installer in `%LOCALAPPDATA%\SyntaxDesk` | `irm https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.ps1 \| iex` in PowerShell |
    | macOS app in `~/Applications`, Linux portable copy in `~/.local/share/jsonfmt` (where `install.sh` installs) | `curl -fsSL https://raw.githubusercontent.com/ZuhaibSohail163/jsonfmt/main/install.sh \| sh` |
    | Debian package | download the `.deb`, then `sudo apt install ./jsonfmt-<version>-linux-x64.deb` |
    | Homebrew cask / WinGet | `brew upgrade --cask jsonfmt-gui` / `winget upgrade --id ZuhaibSohail.JSONFormatter` |
    | Windows portable copy, an app or installation in another folder, any pre-release | no command: the numbered download steps (file, SHA-256 check, install as before) |
    | development build | update the source and rebuild |
    | not detected | **Installation guide** ([INSTALL.md](INSTALL.md#upgrade)) and GitHub Releases |

    The install scripts verify the signed `SHA256SUMS` before changing anything
    ([INSTALL.md](INSTALL.md#what-the-scripts-check)); they install the latest stable release,
    so pre-releases are always downloaded by hand.
- **Links** open only this project's GitHub release pages and the installation guide. The app
  itself never downloads, installs or runs an update.
- **Include pre-releases** (checkbox) also offers release candidates. It applies to this
  dialog only and is not remembered.
- **Cancel / Later / Esc** close the dialog; a check still running is abandoned and its result
  ignored. While the dialog is open, the toolbar and shortcuts are inactive.
- **Errors** appear in the dialog with *Try again* and a title for the kind of problem: no
  connection or timeout (*Couldn't connect to GitHub*), rate limit or another HTTP failure
  (*GitHub couldn't answer the update check*), an unreadable answer (*The release information
  couldn't be read*), or a crashed check (a bug); see
  [TROUBLESHOOTING.md](TROUBLESHOOTING.md#update-checks). Nothing else in the app is affected.

## Keyboard shortcuts (Task 1037)

`Cmd` on macOS, `Ctrl` on Windows and Linux. They work while either editor has focus.

| Shortcut | Action |
|---|---|
| Cmd/Ctrl+Shift+F | Format |
| Cmd/Ctrl+Shift+M | Minify |
| Cmd/Ctrl+Shift+L | Validate |
| Cmd/Ctrl+Shift+E | Convert to the selected format |
| Cmd/Ctrl+O | Open file |
| Cmd/Ctrl+S | Save output as… |
| Cmd/Ctrl+Shift+C | Copy output |
| Cmd/Ctrl+N | New (clear input and output) |
| Cmd/Ctrl+K | Search tools (focuses the sidebar search; opens the sidebar if needed) |
| Cmd/Ctrl+B | Collapse or expand the sidebar |
| Cmd/Ctrl+F | Find in the input |
| Ctrl+H (Windows, Linux), Cmd+Option+F (macOS) | Find and Replace in the input |
| Esc | In order: close the confirmation, update or Settings/shortcuts dialog, then an open menu, then the Find bar; otherwise cancel the running operation |
| Enter | Confirm the dialog; in the Find field, next match |
| Shift+Enter | In the Find field, previous match |
| Cmd/Ctrl+C, X, V, A | Standard editor copy, cut, paste, select all |

The mapping is one table (`crates/jsonfmt-gui/src/shortcuts.rs`), covered by unit tests that use
the platform's command modifier. Verified by hand on Windows 11 (Ctrl+Shift+F); macOS and Linux
are pending manual checks (see [TESTING.md](TESTING.md#manual-gui-smoke-test)).

## Processing, cancellation and stale results (Tasks 1031, 1040, 1073)

- Every operation and every file read/write runs on a dedicated background thread, never on
  the UI thread, so the window keeps handling events while work is in progress. For scale,
  the engine formats 50 MB in about 1.5 s on the reference machine ([BENCHMARKS.md](BENCHMARKS.md)).
- Each run gets a fresh job id and records the input revision it started from:
  - **Cancel** (button or Esc) forgets the job; its eventual result is ignored.
  - Starting a new run while one is active supersedes it; the older result is ignored.
  - If you **edit the input while a run is in progress**, the result is discarded with
    "The input changed while … was running; result discarded", so old work never overwrites
    the output of newer input.
  - Cancellation is cooperative: the background thread finishes its current parse, but the
    result is dropped. The engine has no mid-parse interruption.
- **Large inputs:** files over 2 MiB open in read-only "large file" mode. The editor shows the
  first 1 MiB as a preview (the notice says so), and operations use the whole file. Choose
  **New** to return to editing. Editing multi-megabyte text in place is a later topic.
- **Large outputs:** the output pane shows at most the first 1 MiB; **Save output** and
  **Copy output** always use the complete result, and the status line says when the view is
  shortened.
- Why 1 MiB: the editor widget loads its text on the UI thread, which takes about 1.3 s per MiB
  of formatted JSON (0.26 s for minified JSON) on a current desktop. Larger previews would make
  the window stop responding for several seconds ([BENCHMARKS.md](BENCHMARKS.md)).
- The 64 MiB / depth-100 limits are the same as the CLI's ([SPEC.md §7](SPEC.md#7-resource-limits-task-1070)).

## Files and unsaved work (Tasks 1036, 1074)

- **Open** reads UTF-8 (a BOM is accepted). UTF-16 or invalid UTF-8 shows an explanatory error
  and leaves the current input untouched. Cancelling the file dialog changes nothing.
- **Unsaved edits** (typed or pasted text) are tracked. A "•" appears in the window title and
  "• unsaved" after the file name in the input header. **Open**, **New** and **closing the window** ask
  "Discard them?" first. Answering *Cancel* keeps everything as it was.
- **Save output** writes the full output plus a trailing newline, byte-identical to
  `jsonfmt … -o FILE`. The suggested name is never the input file (`data.formatted.json`,
  `data.csv`, …).
- **Overwrite confirmation:** if the chosen file exists, the app asks "Replace it?" before
  writing. Native save dialogs on Windows and macOS also ask, so you may be asked twice there.
  The app's own check guarantees confirmation on every platform, including Linux portals.
- Writes are atomic (temporary file plus rename): a failed save reports
  "Save failed; any existing file was left unchanged."

## Clipboard (Task 1035)

- **Copy output** copies the full output (not just the visible preview) and reports the size.
  With no output it says "Nothing to copy".
There are two ways to paste, and they behave differently on purpose:

| | Toolbar **Paste (replace)** | **Cmd/Ctrl+V** in the input editor |
|---|---|---|
| Effect | replaces the **whole** input with the clipboard text | standard editor paste: inserts at the cursor, or replaces the selected text |
| Cursor afterwards | start of the document | end of the inserted text |
| Unsaved edits in the input | asks "Replace the whole input with the clipboard text?" first; Cancel keeps everything | no question (normal editing; undo is not available) |
| Clipboard text identical to the input | nothing changes ("already matches"), so a double click is harmless | inserts again, like any editor |
| Large text (> 2 MiB) | opens the read-only large-input preview | inserted into the editor |
| Result | an **untitled, unsaved** document (title shows "•") | the edited current document |

Why the toolbar button replaces: it used to insert at the cursor too. Because the editor is not
focused when you click a toolbar button, that cursor is invisible, so pasting a document a
second time could splice the copy into the middle of the existing text. The result was a
concatenated, invalid document ("unexpected end of input …"). To build a document from several
pieces, click into the editor where you want the text and use Cmd/Ctrl+V.

Both paths deliver the clipboard text exactly once per action (covered by regression tests). An
empty, non-text or unreadable clipboard is reported in the status bar and leaves the input
unchanged. Any operation still running when the input is replaced is discarded, so its result
never overwrites the new content.

## Preferences (v0.3.0)

SyntaxDesk remembers six preferences between launches:

- theme;
- default indentation, including a custom width;
- sort keys;
- CSV formula safety;
- whether the sidebar is collapsed;
- the divider position.

Nothing else is stored: no documents, results, file paths, recent files, queries, comparison
inputs or clipboard contents. Settings shows where the file is. *Reset to defaults* restores
the defaults and rewrites the file with them.

| System | File |
|---|---|
| Windows | `%APPDATA%\SyntaxDesk\settings.toml` |
| macOS | `~/Library/Application Support/SyntaxDesk/settings.toml` |
| Linux | `$XDG_CONFIG_HOME/syntaxdesk/settings.toml`, or `~/.config/syntaxdesk/settings.toml` |

- **Reading.** The file is read once before the window opens, so the window starts in the
  remembered theme. A file over 16 KiB, or one that cannot be read, is ignored, and the status
  bar says so. An invalid value (for example `indent = 40`) falls back to its default while
  the other values still apply. Unknown keys are ignored. A file that was ignored is left as
  it is until you change a setting; that change replaces it with a complete, valid file.
- **Saving.** Changes are saved 400 ms after the last change, on a background thread. The app
  writes a temporary file in the same folder and then replaces the old file, so a failed save
  keeps the previous file; the status bar reports the failure. Closing the window saves any
  pending change first. An older save never overwrites a newer one.
- **Narrow windows.** When the window is too narrow and the sidebar collapses automatically,
  that is not saved as your choice.
- **Upgrades and uninstalls** keep the file. On macOS, `brew uninstall --zap` removes it.

The app writes the file in this format, with a comment line at the top:

```toml
version = 1
theme = "light"        # "system", "light" or "dark"
indent = 4             # 1-16, or "tab"
sort_keys = false
csv_formulas = "escape" # "escape", "reject" or "off"
sidebar = "expanded"   # or "collapsed"
split = 0.5            # 0.25-0.75
```

## Themes (Task 1038)

Two SyntaxDesk themes, **Midnight Dark** and **Cloud Light** ([DESIGN_SYSTEM.md](DESIGN_SYSTEM.md)),
plus **System** (the default), which follows the OS light/dark setting through iced's
detection on Windows, macOS and Linux (XDG portal) and switches while the app runs when the OS
setting changes. If the OS reports no preference or detection fails, System uses Midnight
Dark. Choose a theme in View → Theme, in Settings, or toggle light/dark with the sun/moon
button in the menu bar. Every text and status color has tested WCAG AA contrast on both
themes.

## Accessibility (Task 1075): current state

- All primary tasks (open, format, minify, validate, convert, save, copy, cancel, confirm or
  dismiss dialogs) can be done from the keyboard with the shortcuts above.
- Text uses the theme's contrast-checked palette; errors are labelled with the word "Error:",
  not only with color, and success with a "✓".
- **Limitations (toolkit):** iced 0.14 has no screen-reader / platform accessibility API
  support (no AccessKit integration), and buttons and pick-lists are not reachable with Tab.
  Choosing a conversion target or indent therefore needs a mouse. These are tracked as
  known limitations, not as passed criteria.
- **v0.2.0 features:** the JSONPath box is a text field you can type in after clicking it;
  the comparison and tree buttons, the tree's expand and collapse controls, and *Show more*
  need a mouse (no keyboard focus traversal in iced 0.14). Tree rows have no screen-reader
  semantics. Highlight colors are never the only cue: diff lines carry `+`/`-`/`~`, and
  invalid text is bold.

## Error feedback (Task 1034)

The status bar shows one message at a time:
- Errors use a red background, e.g. `Error: invalid JSON at line 3, column 1: trailing comma`
  or a JSON path for conversion errors.
- Editing the input clears a stale error.
- After a failure the previous output is not replaced, and no success message appears.
