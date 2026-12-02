# JSON Formatter: product contract and conversion specification

This is the single specification that the GUI, the CLI, the code and the tests refer to
(Tasks 1066, 1067, 1068, 1070, 1071). Section numbers are cited from source comments; keep
them stable.

Status: **v0.1.0 baseline**. Items marked *decision* were engineering defaults chosen during
implementation and are listed again in [IMPLEMENTATION_STATUS.md](IMPLEMENTATION_STATUS.md)
under "Decisions to confirm".

---

## 1. Scope and interfaces (Task 1066)

| | Desktop GUI | Headless CLI |
|---|---|---|
| Binary | `jsonfmt-gui` | `jsonfmt` |
| Crate | `crates/jsonfmt-gui` (iced 0.14) | `crates/jsonfmt-cli` (clap 4) |
| Needs a display | yes | **no**: links no GUI/windowing library |
| Format / minify / validate | yes | yes |
| Convert to XML / CSV / YAML | yes | yes |
| Input | editor, paste, open file, `jsonfmt-gui FILE` | file argument or stdin (`-`) |
| Output | output pane, copy, save file | stdout or `-o FILE` |
| Batch | no | `validate` accepts many files; see [CLI.md](CLI.md#batch-and-overwrite-policy) |
| Engine | `jsonfmt-core` via `AppContext::dispatch` | the same |

**Supported targets (v0.1.0):** `x86_64-pc-windows-msvc` (Windows 10/11), `aarch64-apple-darwin`
and `x86_64-apple-darwin` (macOS 11+), `x86_64-unknown-linux-gnu` (glibc 2.35+, e.g. Ubuntu 22.04+).
Nothing else is promised. ARM64 Windows/Linux are future candidates.

**Formats:** JSON pretty/minify/validate, JSON → XML, JSON → CSV, JSON → YAML.
*Decision:* YAML **is included** in v0.1.0. It uses a small in-house emitter (§4.4), which avoids
depending on the archived `serde_yaml` crate. To drop YAML, remove `YamlConverter` from
`AppContext::with_limits`. Both interfaces derive their format lists from
`AppContext::supported_targets()`, so YAML then disappears from both consistently.

**Out of scope for v0.1.0:** other input formats, reverse conversions (XML/CSV/YAML → JSON),
JSON5/comments, streaming of inputs larger than the limit, the v0.2.0 backlog (Tasks 1058–1063).

**Privacy:** both interfaces work fully offline. They make no network requests and collect no
telemetry. Document content is never logged. See [PRIVACY.md](PRIVACY.md).

## 2. JSON parsing and serialization policy (Task 1068)

Input must be a single JSON text per RFC 8259, encoded as UTF-8.

### 2.1 Numbers

- Every digit of a number is preserved. There is no conversion to `f64`, so `u64::MAX`,
  `18446744073709551616`, `123456789012345678901234567890.123456789`, `1.50` and `-0` all
  survive format/minify exactly.
- The **exponent marker is normalized** to lowercase `e` with an explicit sign:
  `1E5` → `1e+5`, `1E-7` → `1e-7`, `1E400` → `1e+400`. The value is unchanged. This is a
  property of serde_json's `arbitrary_precision` mode, pinned by tests so any change is noticed.
- Values outside the `f64` range (`1e400`) are accepted and preserved textually.
- `NaN`, `Infinity`, leading `+`, leading zeros (`01`), `.5` and `1.` are syntax errors.

### 2.2 Key order

- Default: object keys keep **input order** everywhere: JSON, XML elements, YAML mappings, and
  CSV column discovery order.
- `sort_keys` (`--sort-keys` / "Sort keys"): sorts **recursively** (every nested object) by
  Unicode code point (byte order of UTF-8). So `"B" < "a" < "é"` and `"10" < "9"`. Array order
  is never changed.

### 2.3 Duplicate keys

An object containing the same key twice (after unescaping, so `"a"` and `"a"` collide) is
**rejected** with `DuplicateKey` (category *invalid input*) and the line/column of the second
occurrence. RFC 8259 leaves this behavior undefined. Accepting duplicates would silently drop
data, which minification must not do (Task 1016).

### 2.4 Strings

Strings are re-escaped minimally: `"` `\` and control characters (U+0000–U+001F, using `\n \r
\t \b \f` or `\u00XX`). Everything else is written literally, including non-ASCII, `/`, and
U+2028/U+2029. Therefore `"é"` becomes `"é"`, and `"\/"` becomes `"/"`: the same string
value in different bytes. Lone surrogate escapes (`"\ud800"`) are syntax errors.

### 2.5 Empty input, whitespace and BOM

- Input that is empty or contains only JSON whitespace (space, tab, LF, CR) is `EmptyInput`
  (*invalid input*, exit code 1). Other Unicode spaces (e.g. U+00A0) are syntax errors.
- A leading UTF-8 byte order mark is ignored (RFC 8259 §8.1).
- UTF-16/UTF-32 input (detected by BOM or NUL bytes) and invalid UTF-8 are rejected with
  `InvalidEncoding` and a message that names the problem (exit code 1).
- CRLF line endings in input are accepted. Output uses LF, except CSV (§4.3).

### 2.6 Diagnostics

Parse errors report a 1-based **line** and **column**. The column counts characters, not bytes.
The message comes from serde_json, e.g. `invalid JSON at line 3, column 1: trailing comma`.
Duplicate-key and nesting-depth errors also carry locations. Diagnostics never echo document
content, except an escaped, truncated (64-character) key name in duplicate-key errors.

## 3. Operations

| Operation | Result | Notes |
|---|---|---|
| Format | pretty JSON | indent: 1–16 spaces or tab (default 2). Empty `{}` / `[]` stay on one line. `"key": value` with one space. |
| Minify | compact JSON | no insignificant whitespace; optional recursive key sort |
| Validate | success + top-level type | accepts every top-level value: object, array, string, number, boolean, null |
| Convert | XML / CSV / YAML text | §4 |

All operations are deterministic: the same input and options always give byte-identical output.

## 4. Conversions (Task 1067)

### 4.1 General rules

- Conversions are **one-way** and some are **lossy**, as documented per format below.
- When a value cannot be represented, conversion fails with `UnsupportedConversion`
  (category *conversion*, CLI exit code 4). The error includes a JSONPath-like location: `$`,
  `$.key`, `$[3]`, `$["odd key"]`. Nothing is silently dropped.
- `sort_keys` applies to every format.

### 4.2 XML

| JSON | XML |
|---|---|
| document | `<?xml version="1.0" encoding="UTF-8"?>` then a single `<root>` element |
| object member `"k": v` | `<k>…</k>` if `k` is a safe XML name, otherwise `<entry name="k">…</entry>` |
| array item | `<item>…</item>`, repeated in order |
| string / number / boolean | escaped text content (`1.50` stays `1.50`) |
| `null` | `<k nil="true"/>` |
| `[]` and `{}` | `<k/>` |

A *safe name* is an XML 1.0 `Name` without `:` (reserved for namespaces) that does not begin with
`xml` in any letter case (reserved). Examples: `1st`, `a b`, `ns:x`, `""`, `xmlns` → `<entry name="…">`.

Escaping: `&` `<` `>` in text; `&` `<` `>` `"` plus TAB/LF/CR as character references in
attributes; CR in text becomes `&#xD;` so XML parsers do not normalize it away.

**Rejected:** characters XML 1.0 cannot represent at all: U+0000–U+001F except TAB/LF/CR, and
U+FFFE/U+FFFF. Example: `{"a":"x\u0001"}` → `cannot convert to XML at $.a: character U+0001
cannot be represented in XML 1.0`.

**Lossy:** XML text is untyped. `"1"` and `1`, `"true"` and `true`, `[]` and `{}`, and a
one-item array versus a scalar are not distinguishable in the output.

Example:

```json
{"name":"Ada","tags":["x",1],"none":null}
```
```xml
<?xml version="1.0" encoding="UTF-8"?>
<root>
  <name>Ada</name>
  <tags>
    <item>x</item>
    <item>1</item>
  </tags>
  <none nil="true"/>
</root>
```

### 4.3 CSV (Tasks 1026, 1071)

**Accepted shapes:** an array of objects (one row per object), or a single object (one row).
Every row value must be a string, number, boolean or `null`.

| Rule | Behavior |
|---|---|
| Header | union of all keys in first-seen order (sorted with `sort_keys`) |
| Missing key, `null` | empty cell |
| Number | exact JSON text (never formula-guarded) |
| Boolean | `true` / `false` |
| Quoting | RFC 4180: fields containing `,` `"` CR or LF are quoted, `"` doubled |
| Record separator | CRLF (RFC 4180), including after the last record |
| `[]` or objects with no keys | empty output |
| Single column, empty cell (missing, `null` or `""`) | written as `""` so the line is never blank, because many CSV readers skip blank lines and would lose the row. With two or more columns, empty cells stay empty. Since v0.2.0 prep (Phase 3). |

**Rejected (exit 4):** top-level primitives (`$`), non-object rows (`$[1]`), and nested
arrays/objects in a cell (`$[0].address`). There is no implicit flattening.

**Formula-injection protection.** A cell or header *string* that starts with `=` `+` `-` `@`,
TAB or CR can be executed as a formula by spreadsheet software (OWASP "CSV injection"). The
policy is chosen with `--csv-formula` (CLI) or the "CSV formulas" picker (GUI):

| Policy | Behavior | Reversible? |
|---|---|---|
| `escape` (**default**) | prefix the cell with `'`, e.g. `=1+1` → `'=1+1` | lossy: the `'` becomes part of the data |
| `reject` | fail with the path of the first formula-like cell | n/a |
| `off` | write unchanged. Only use when the CSV is never opened in a spreadsheet. | yes |

JSON numbers such as `-5` are never altered. The JSON *string* `"-5"` is escaped, as OWASP
recommends.

### 4.4 YAML (Task 1027)

Output is YAML 1.2 in block style, with no document markers:

- every key and every string is **double-quoted**, so `"no"`, `"on"`, `"null"`, `"1e3"`, `"~"`
  and dates stay strings in both YAML 1.1 and YAML 1.2 parsers;
- non-printable characters, NEL, U+2028/U+2029, U+FEFF/FFFE/FFFF are escaped (`\u0007`);
- numbers keep their JSON text (§2.1); `null`, `true`, `false` as-is; `{}` / `[]` for empty containers;
- indentation is the indent option in spaces (YAML forbids tabs, so `tab` → 2 spaces).

**Round trip:** parsing the YAML yields the original JSON value. This is tested with
`serde_yaml_ng` on fixtures and on property-generated values. **Lossy edge cases:** YAML
consumers may read `-0` as `0`, and numbers beyond `f64` range as floats or infinity. YAML 1.1
parsers read `1e+5` (no dot) as a string.

## 5. Options matrix

| Option | Format | Minify | Validate | XML | CSV | YAML |
|---|---|---|---|---|---|---|
| indent (1–16 spaces, tab) | ✓ | – | – | ✓ | ✗ CLI usage error | ✓ (tab → 2 spaces) |
| sort keys | ✓ | ✓ | – | ✓ | ✓ (columns) | ✓ |
| CSV formula policy | – | – | – | ✗ CLI usage error | ✓ | ✗ CLI usage error |

✗ = rejected by the CLI with exit code 2, because the option would silently do nothing. The GUI
shows the CSV picker only when CSV is selected. Its indent picker is shared with Format, and
CSV ignores it.

## 6. Input/output and file safety (Tasks 1036, 1074, 1081, 1092)

- **Text produced** by the engine never ends with a newline. When writing to **stdout or a file**,
  both the CLI and the GUI's "Save output" append exactly one `\n` unless the text already ends
  with one (CSV ends with CRLF). Files written by either interface are therefore byte-identical.
- **Atomic writes:** output is written to a temporary file in the destination directory,
  flushed to disk, then renamed over the destination. A failed or interrupted write never
  truncates or partially overwrites an existing file. No temporary file is left behind.
- **No silent overwrite:** an existing destination is replaced only with explicit consent.
  The CLI needs `--force`; the GUI asks in a confirmation dialog. The no-overwrite check is
  race-free, using an atomic no-clobber rename.
- **Same file in and out** (CLI): rejected unless `--force`. With `--force` the replacement is
  atomic, so it is safe.
- Replacing a file swaps in a new file: a symlink at the destination is replaced rather than
  followed, and hard links keep the old content. On Unix the previous permission bits are kept.
- **Errors never produce output:** if parsing or conversion fails, nothing is written to
  stdout or to the output file.

## 7. Resource limits (Task 1070)

The same `Limits` default is used by both interfaces:

| Limit | Default | Error | Exit |
|---|---|---|---|
| Input size | 64 MiB (after decoding) | `InputTooLarge` | 5 |
| Nesting depth (arrays + objects) | 100 | `NestingTooDeep` with line/column | 5 |

- File size is checked from metadata *before* reading. Streams (stdin) are read through a
  bounded reader that stops at limit + 1 byte, so memory stays bounded even for endless input.
- Depth is checked by a linear pre-scan *before* any recursive parsing, so hostile inputs like
  a million `[` cannot overflow the stack.
- Peak memory while processing is about 11–13× the input size, because the document is held
  in memory (see [BENCHMARKS.md](BENCHMARKS.md)). A 64 MiB input therefore needs roughly
  0.8 GiB of RAM.
- Output size is not separately limited; it is proportional to the input.

## 8. Error categories and exit codes (Tasks 1011, 1080)

| Category | Errors | CLI exit | GUI |
|---|---|---|---|
| (success) | | 0 | green status |
| invalid input | `EmptyInput`, `Parse`, `DuplicateKey`, `InvalidEncoding` | **1** | red status with location |
| usage | bad flag/value, unknown format, incompatible options | **2** | n/a (controls prevent it) |
| I/O | unreadable input, unwritable output, `OutputExists` | **3** | red status; overwrite → dialog |
| conversion | `UnsupportedConversion` | **4** | red status with JSON path |
| limit | `InputTooLarge`, `NestingTooDeep` | **5** | red status |

The mapping lives in `ErrorCategory::exit_code()` and is covered by tests in core and CLI.
Exit 101 would indicate a panic, i.e. a bug; none is known.

## 9. Intended presentation differences between GUI and CLI (Task 1089)

| Aspect | GUI | CLI |
|---|---|---|
| Trailing newline | shown text has none; **saved files** get one | stdout/files get one |
| Validate success | status bar "Valid JSON (top-level array)." | stderr `FILE: valid JSON (array)`, or silent with `-q` |
| Large output | pane shows the first 1 MiB; Save/Copy use the full text | full text streamed |
| Large input (> 2 MiB) | read-only preview; operations use the full file | n/a |
| Indent with CSV | ignored (picker is shared with Format) | usage error (exit 2) |
| Error prefix | `Error: …` in status bar | `jsonfmt: error: SOURCE: …` on stderr |
