# JSON Formatter desktop app (`jsonfmt-gui`)

The desktop app is built with [iced](https://iced.rs) 0.14 and uses the same engine as the
`jsonfmt` CLI (see [SPEC.md §9](SPEC.md#9-intended-presentation-differences-between-gui-and-cli-task-1089)
for the few intentional presentation differences).

## Launching

- From the Start menu / Applications / desktop entry: **JSON Formatter**.
- From a terminal: `jsonfmt-gui` or `jsonfmt-gui data.json` (opens the file).
  `jsonfmt-gui --help` lists the keyboard shortcuts.
- Each launch opens its own window. *Decision (Task 1042):* there is no single-instance
  forwarding. A second launch opens a second, independent window, and CLI
  invocations are never affected.

## Layout

```
┌───────────────────────────────────────────────────────────────────────────────────┐
│ [Format] [Minify] [Validate] [Convert] [to XML ▾] [Indent: 2 ▾] [☐ Sort keys]       │
│ [Open…] [Paste (replace)] [New] [Save output…] [Copy output] [Help ▾] [System theme ▾] │
│ JSONPath [$.items[*].name] ☐ Show paths [Run query] [Compare with file…] [Compare with clipboard] [Tree view] │
│ ✓ Format done in 7 ms.                                                [Dismiss]   │
├──────────────────────────────────────┬────────────────────────────────────────────┤
│ Input · people.json (unsaved edits)  │ Output · JSON · 342 bytes      [Text][Tree] │
│ editable, syntax-highlighted text    │ read-only text, or the read-only tree       │
└──────────────────────────────────────┴────────────────────────────────────────────┘
```

- Below 760 px of width the panes stack vertically. The minimum window size is 480×360.
- The "CSV formulas" picker appears only when CSV is the selected target.
- Nothing is cut off at the right edge. The toolbar and tools rows wrap onto further lines in
  narrow windows; the JSONPath box has a fixed width so the row can wrap. Status messages wrap,
  including long file paths. The input and output text wraps inside its pane, also compact
  (minified) JSON without spaces, which wraps inside long tokens when needed; the panes scroll
  vertically, so there is no horizontal scrolling.
- Unavailable actions are disabled, and their tooltip says why (e.g. "Type, paste or open JSON
  to enable", "Run an operation to produce output first").
- The output header shows "out of date (input changed)" after you edit the input.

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

## Tree view (Task 1061)

*Tree view*, or the *Tree* switch above the right pane, parses the input on a background
thread and shows it as an expandable tree. Each row shows the member name or `[index]`, the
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

The input editor and JSON outputs (Format, Minify, JSON Schema, query results) are
highlighted: member names, strings, numbers, booleans, `null`, punctuation and invalid text
each have their own color. Invalid text is also bold. Comparison output uses the `+`/`-`/`~`
colors above; XML, CSV, YAML and TypeScript output is not highlighted. The colors have
separate light and dark sets, each checked by a test to reach at least 4.5:1 contrast (WCAG AA)
on the theme's editor background. Highlighting uses iced's built-in editor highlighter
interface. It is incremental (only changed lines are re-colored) and does not change editing,
selection, cursor movement, copy or paste.

**Limits:** highlighting is lexical, line by line. A member name whose `:` is on the next line
is colored as a string. Structural errors such as a missing comma are not marked; Validate
reports them with a location.

## Help menu and update checks (Task 1063)

The *Help* menu (toolbar, next to the theme picker) has **Check for updates…** and **About JSON
Formatter**. Both open the same dialog, which shows the installed version. *Check for updates*
starts a check at once, and *About* waits until you press *Check for updates*.

- **Only when you ask.** The app never checks at startup or in the background, stores no
  setting, and sends nothing from your documents. The check reads the public release list from
  GitHub over HTTPS on a background thread; the window stays responsive
  ([SPEC.md §10](SPEC.md#10-update-checking-task-1063), [PRIVACY.md](PRIVACY.md)).
- **Result:** whether you are up to date, the newest version and its date, how this copy was
  installed (and where), and for an update:
  - the release notes, the file that fits your installation and its size;
  - numbered steps: download, compare the SHA-256, install as before.
- **Buttons:**
  - *Download* opens the file's link in your web browser (installer, portable archive, `.deb`
    or `.dmg`, never the CLI-only archive for the desktop app);
  - *Copy command* for Homebrew or WinGet installations;
  - *Release page*, *Copy link*, *Later*.

  The app itself never downloads, installs or runs an update. Links are opened only if they
  point to this project's GitHub releases.
- **Include pre-releases** (checkbox) also offers release candidates. It applies to this
  dialog only and is not remembered.
- **Cancel / Later / Esc** close the dialog; a check still running is abandoned and its result
  ignored. While the dialog is open, the toolbar and shortcuts are inactive.
- **Errors** (offline, timeout, rate limit, unreadable answer, missing file for your system)
  appear in the dialog with *Try again*; see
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
| Esc | Cancel the running operation / close the dialog (also the update dialog) |
| Enter | Confirm the dialog |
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
  "(unsaved edits)" in the input header. **Open**, **New** and **closing the window** ask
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

## Themes (Task 1038)

"System theme" (the default) follows the OS light/dark setting via iced's built-in detection
on Windows, macOS and Linux (XDG portal). If detection fails, iced falls back to its default
light theme, which is fully readable. Light and Dark can be forced from the picker. Status
colors come from the theme's semantic palette (success, danger), with text colors chosen by
the theme for contrast.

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
