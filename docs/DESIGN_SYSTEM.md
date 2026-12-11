# SyntaxDesk design system

The SyntaxDesk desktop app ([ADR 0015](architecture/decisions/0015-syntaxdesk-design-system.md))
styles every widget from one set of tokens and style functions:

| Code | Holds |
|---|---|
| `crates/jsonfmt-gui/src/theme/mod.rs` | color tokens (`MIDNIGHT`, `CLOUD`), `tokens(&Theme)`, `metrics`, `fonts`, contrast tests |
| `crates/jsonfmt-gui/src/theme/styles.rs` | the style function of every widget kind, with state tests |
| `crates/jsonfmt-gui/src/ui/icons.rs` | the `Icon` table, `glyph`, `icon_button` (always with a tooltip) |
| `crates/jsonfmt-gui/examples/design_preview.rs` | a window showing tokens, states, icons in both themes; `--screenshot FILE` captures it |

References: the approved UI layout is UI2,
[`assets/design/syntaxdesk-ui-reference.png`](../assets/design/syntaxdesk-ui-reference.png); branding and
the dark palette come from [`assets/design/syntaxdesk-branding-reference.png`](../assets/design/syntaxdesk-branding-reference.png)
(UI1, layout superseded). Review images: [`assets/design/`](../assets/design/README.md).

Rule: views never set colors, borders or sizes directly; they call a style function and use
`metrics` and `fonts`. A new widget kind gets a new style function here first.

## Colors

The approved values are kept. `*_text` tokens are readable shades for **text**; the base status
colors stay in use for icons, fills and outlines.

| Token | Midnight Dark | Cloud Light | Used for |
|---|---|---|---|
| background | `#0D1117` | `#FFFFFF` | window, sidebar, editors |
| surface | `#161B22` | `#F6F8FA` | panel headers, controls, status bar |
| elevated | `#21262D` | `#EAEFF5` | hovered controls, open menus |
| border | `#30363D` | `#D0D7DE` | separators, outlines (decorative) |
| accent | `#2563EB` | `#2563EB` | primary button, checked box, active tool |
| accent hover | `#3B82F6` | `#1D4ED8` | focus ring, hovered outlines |
| accent fill hover / pressed | `#1D4ED8` / `#1E40AF` | `#1D4ED8` / `#1E40AF` | primary button states (label stays ≥ 4.5:1); approved 2026-12-11 |
| accent text | `#60A5FA` | `#1D4ED8` | accent-colored text, selected view |
| text / muted / disabled | `#E6EDF3` / `#8B949E` / `#6E7681` | `#24292F` / `#57606A` / `#8C959F` | |
| success (text) | `#22C55E` (`#22C55E`) | `#15803D` (`#166534`) | |
| warning (text) | `#F59E0B` (`#F59E0B`) | `#B45309` (`#92400E`) | light warning added: `#F59E0B` is 2.1:1 on white |
| error (text) | `#EF4444` (`#F87171`) | `#DC2626` (`#B91C1C`) | |
| selection | accent at 45 % | accent at 25 % | |

**Contrast corrections and why** (all measured by the tests in `theme/mod.rs`):

- Accent as text: `#2563EB` is 3.7:1 on the dark background and 4.48:1 on the light elevated
  surface, so accent text uses `#60A5FA` (the logo's brace blue) and `#1D4ED8`.
- Primary button hover: a white label on the approved `#3B82F6` is 3.7:1, so the hovered
  button fill is `#1D4ED8`; `#3B82F6` remains the dark theme's focus and hover-outline color.
- Status text: `#EF4444` (dark) and `#15803D`, `#DC2626` (light) fall below 4.5:1 on the
  elevated surface, hence the `*_text` shades.
- Syntax colors: the existing light-theme number color `#098658` was 4.32:1 on the new light
  surface and is now `#00704A` (approved 2026-12-11). All other syntax colors already passed.
- Syntax colors for XML, YAML and TypeScript output (Phase 4) reuse the JSON colors (key,
  string, number, boolean, null, punctuation) and add four, light / dark:

  | Role | Light | Dark | Used for |
  |---|---|---|---|
  | comment | `#3B7A2E` | `#8FBF7A` | XML, YAML and TypeScript comments |
  | keyword | `#AF00DB` | `#D19FE8` | TypeScript keywords, YAML anchors/tags, XML entity references |
  | tag | `#800000` | `#569CD6` | XML element names |
  | type | `#1F6F8B` | `#4EC9B0` | TypeScript type names |

- Status messages have a **warning** level (Phase 4; triangle icon, warning text color), used
  when the preferences file could not be read or saved.

**Tested guarantees:** every text token ≥ 4.5:1 on background, surface and elevated; labels on
every accent fill state ≥ 4.5:1; status colors, focus ring and accent fills ≥ 3:1 where they
appear; every syntax color ≥ 4.5:1 on both editor backgrounds; hover, pressed and disabled
differ from rest. Borders are decorative: controls are told apart by their fill and labels,
not by a 3:1 outline. This is not a claim of full accessibility compliance: iced 0.14 has no
screen-reader support and no keyboard focus for buttons ([GUI.md](GUI.md#accessibility-task-1075-current-state)).

## Spacing, sizes, type

- 4 px grid: 4, 8, 12, 16, 24. Controls 32 px high, radius 6 px (4 px for small elements).
- Sidebar 220 px, 48 px when collapsed; status bar 28 px.
- Text: title 22, body 14, small 12, category headings 11 (upper case), editor 14.
- Fonts (native, nothing bundled): Segoe UI and Consolas on Windows; Helvetica Neue and Menlo
  on macOS; the desktop's default sans-serif and monospace on Linux. Semibold for headings,
  panel titles and the active tool.

## Icons

Lucide, from the bundled font ([assets/fonts/lucide](../assets/fonts/lucide/README.md)):
16 px in rows and buttons, 20 px in the workspace header tile. Icons take the text color of
their context. Every icon-only button has a tooltip (`icon_button` requires the label).
Add an icon by adding a line to the `icons!` table with its Lucide name and the codepoint from
the package's `font/codepoints.json`; the tests check that the font has that glyph.

## Shell components (Phases 2 and 3)

| Component | Code | Notes |
|---|---|---|
| Menu bar and menus | `view/chrome.rs`, `ui/dropdown.rs`, styles `menu_bar`, `menu_title`, `menu_item` | 40 px bar on `surface`; menus open on `elevated` below their title (above it if there is no room, always inside the window); hovered item uses the accent fill with a white label; a check mark shows the current theme |
| Sidebar and rail | `view/chrome.rs` | 220 px; group headings 11 px upper case and collapsible; active tool uses the accent fill; the 48 px rail shows icons with tooltips |
| Workspace header | `view/workspace.rs` | 44 px accent tile with the tool icon, title 22 px, description muted; below 600 px of window height a single line with a 28 px tile |
| Toolbar | `view/workspace.rs`, `app/shell.rs` (`ToolbarFit`) | exactly one primary (accent) action per workspace, other buttons secondary (neutral); only the options that change that tool's result (`Tool::options`); drop-down buttons end with a chevron; in the Formatter a **More ▾** menu takes Convert/Generate/Compare below a 900 px workspace and also Minify/Validate below 720 px, so the toolbar stays on one row |
| Result tabs | `view/workspace.rs` | *Text / Tree* (Formatter) and *Differences / JSON Patch* (Diff) below the panel header; the active tab in the accent color; disabled until there is something to show |
| Notice cards | `view/workspace.rs` (`notice`) | centered 32 px icon, title and muted lines inside the result panel: Validator verdicts (success, error with line and column, running, out of date) and the Tree Viewer's empty and building states |
| Panels | `view/workspace.rs`, style `split` | header 40 px on `surface` with icon, title, muted detail (one line, clipped before the buttons) and icon buttons; draggable divider drawn in `accent hover` while hovered and `accent` while dragged |
| Status bar | `view/status.rs` | status icon and message in the status text color on the left, input facts muted on the right, separated by `|` |

Screenshots of the running shell in both themes: [`assets/design/screenshots/`](../assets/design/README.md#screenshots).

## Editor line numbers

Deferred (ADR 0015 §6): iced 0.14's editor does not expose its scroll offset or wrapped lines,
so a gutter could not stay aligned. The status bar shows the line count and the cursor's
line and column instead.
