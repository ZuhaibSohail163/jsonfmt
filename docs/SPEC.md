# JSON Formatter: product contract and conversion specification

This is the single specification that the GUI, the CLI, the code and the tests refer to
(Tasks 1066, 1067, 1068, 1070, 1071). Section numbers are cited from source comments; keep
them stable.

Status: **v0.2.0**, the first version distributed as pre-built packages: the v0.1.0 baseline
plus the v0.2.0 features (sections marked with Tasks 1058–1063). Items marked *decision* were engineering defaults chosen during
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
| Generate TypeScript / JSON Schema (v0.2.0) | yes (Convert picker) | yes (`convert --to typescript`, `--to json-schema`) |
| JSONPath query (v0.2.0) | yes (query box) | yes (`query`) |
| Structural diff (v0.2.0) | yes (Compare with file / clipboard) | yes (`diff`) |
| Tree view, syntax highlighting (v0.2.0) | yes | n/a (GUI-only by plan) |
| Input | editor, paste, open file, `jsonfmt-gui FILE` | file argument or stdin (`-`) |
| Output | output pane, copy, save file | stdout or `-o FILE` |
| Batch | no | `validate` accepts many files; see [CLI.md](CLI.md#batch-and-overwrite-policy) |
| Engine | `jsonfmt-core` via `AppContext::dispatch` | the same |

**Supported targets (decision D3, unchanged in v0.2.0):** `x86_64-pc-windows-msvc` (Windows 10/11), `aarch64-apple-darwin`
and `x86_64-apple-darwin` (macOS 11+), `x86_64-unknown-linux-gnu` (glibc 2.35+, e.g. Ubuntu 22.04+).
Nothing else is promised. ARM64 Windows/Linux are future candidates.

**Formats:** JSON pretty/minify/validate, JSON → XML, JSON → CSV, JSON → YAML. v0.2.0 adds
TypeScript and JSON Schema generation (§4.5–4.6) and JSONPath queries (§4.7).
*Decision:* YAML **is included** in v0.1.0. It uses a small in-house emitter (§4.4), which avoids
depending on the archived `serde_yaml` crate. To drop YAML, remove `YamlConverter` from
`AppContext::with_limits`. Both interfaces derive their format lists from
`AppContext::supported_targets()`, so YAML then disappears from both consistently.

**Out of scope (v0.1.0 and v0.2.0):** other input formats, reverse conversions (XML/CSV/YAML → JSON),
JSON5/comments, streaming of inputs larger than the limit. The v0.2.0 features (Tasks
1058–1062) are specified in the sections that name them. Update checking (Task 1063) is a
user-initiated check with manual installation (§10); automatic installation is not included.

**Privacy:** both interfaces work fully offline. The only network request is the update check,
made only when the user asks for it (§10). They collect no telemetry, and document content is
never sent or logged. See [PRIVACY.md](PRIVACY.md).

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
| Convert | XML / CSV / YAML / JSON Lines text, or TypeScript / JSON Schema / C# / Python / Rust generated from the document | §4.1–4.6, §4.9, §4.10 |
| Import | pretty JSON read from JSON Lines, CSV or YAML (`convert --from … --to json`) | §4.14–4.16 |
| Query | JSON array of the values selected by an RFC 9535 JSONPath query | §4.7 |
| Diff | differences between two documents (text or JSON Patch) | §4.8 |
| Repair | strict JSON from almost-JSON, plus a list of the repairs made | §4.11 |
| Patch | the document with a JSON Patch or Merge Patch applied | §4.12 |
| Redact | the document with selected values replaced, plus their count | §4.13 |
| Validate / minify JSON Lines | record count / compact records | §4.14 |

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

### 4.5 TypeScript declarations (Task 1058)

`--to typescript` (alias `ts`) treats the document as **one sample** and describes its
structure. It does not convert data, and types inferred from one sample are not a complete
data contract; the output says so in a header comment.

- **Root:** `export interface Root { … }` for a non-empty object, otherwise
  `export type Root = …;` (for example `export type Root = RootItem[];`).
- **Nested objects** become exported interfaces named after their property in ASCII PascalCase:
  `address` → `Address`, `first_name` / `first-name` → `FirstName`. Items of an array property
  get an `Item` suffix (`orders` → `OrdersItem`). Names never start with a digit (`2d` → `T2d`),
  never reuse a common global type name (`string` → `StringType`), and are unique (`Root2`).
  Interfaces appear breadth-first from the root.
- **Types:** `string`, `number` (integers and decimals alike), `boolean`, `null`; arrays as
  `T[]` (`(A | B)[]` for unions); `unknown[]` for arrays that were always empty;
  `Record<string, unknown>` for objects that were always empty.
- **Arrays with several object shapes:** all elements of an array (and all occurrences of a
  property across array elements) are merged into **one** shape. Members present in only some
  of the objects are optional (`name?: string`). Different JSON types at one position become a
  union (`string | number | null`), with at most one object and one array member.
- **Nullability:** a member that was `null` somewhere gets `| null`; a member that was only
  ever `null` has type `null`. Optional (`?`) means "missing in some objects", which is a
  different thing from `null`.
- **Property names** that are not ASCII identifiers (`first-name`, `2x`, `é`, `""`) are quoted.
- **Options:** indentation (default 2 spaces; `tab` uses tabs); `sort_keys` orders members.
  The output is deterministic.

Verification: every generated file is type-checked with a real TypeScript compiler
(`deno check`), and each sample is checked to be assignable to its generated `Root` type
(`crates/jsonfmt-core/tests/generation.rs`, opt-in because it needs Deno).

### 4.6 JSON Schema (Task 1058)

`--to json-schema` (aliases `jsonschema`, `schema`) infers a **draft 2020-12** schema from the
document as one sample, using the same inference rules as §4.5:

- The root has `$schema` (`https://json-schema.org/draft/2020-12/schema`), a `$comment` saying
  that it describes one sample, and `"title": "Root"`.
- `type` per position. Numbers are `integer` when every observed number was written without a
  fraction or exponent, otherwise `number`. Several JSON types at one position give a type
  array, such as `["string", "null"]`. The object and array keywords of those members sit
  alongside it, because they only constrain instances of their own type.
- **Objects:** `properties` in first-seen order (sorted with `sort_keys`); `required` lists the
  members present in every observed object (omitted when none). Objects stay open: no
  `additionalProperties`, because one sample cannot show what else is allowed. Always-empty
  objects are `{"type": "object"}`.
- **Arrays:** `items` merges every observed element. It is omitted for arrays that were always
  empty, because the sample says nothing about their items.
- **Guarantee:** the sample always validates against its generated schema. Tests check this
  with an independent validator (the `jsonschema` crate) on every fixture and on generated
  values. The same tests also validate each schema against the 2020-12 meta-schema.

### 4.7 JSONPath queries (Task 1059)

`jsonfmt query QUERY [FILE]` and the GUI's JSONPath box select parts of a document with
**RFC 9535 JSONPath**. The plan's wording mentions jq-style querying. jq is a different, larger
language, so the standardized JSONPath is used instead.

Supported: the root `$`; child segments (`.name`, `['name']`, `["name"]`, `.*`, `[*]`); array
indexes including negative ones (`[0]`, `[-1]`); slices (`[1:5:2]`, `[::-1]`); unions
(`[0,2]`, `['a','b']`); descendant segments (`..name`, `..*`, `..[0]`); and filters
(`[?@.price < 10]`). Filters support comparisons (`== != < <= > >=`), `&&`, `||`, `!`,
parentheses, existence tests (`[?@.isbn]`), absolute queries (`$`) and the `length()`,
`count()` and `value()` functions.

**Not supported:** `match()` and `search()`. They need an RFC 9485 regular-expression engine,
and they fail with a clear error instead. jq syntax is not accepted.

**Semantics** follow RFC 9535 exactly:

- Selectors applied to the wrong type select nothing (`$.a` on an array is empty, not an error).
- Numbers compare by value (`1 == 1.0`) and exactly, beyond `f64` precision. Strings compare by
  code point. Values of different types are never `<` each other, and a missing value equals
  only another missing value.
- Results keep document order: arrays in index order, objects in member order.

The implementation passes all 672 applicable cases of the JSONPath Compliance Test Suite
(`crates/jsonfmt-core/tests/jsonpath_cts.rs`; the 66 cases that use `match`/`search` are
skipped).

**Result:** a JSON array of the matched values, pretty-printed with the indent and
`sort_keys` options. With `--paths` (GUI: *Show paths*), each match is
`{"path": "$['store']['book'][0]", "value": …}`, where `path` is the RFC 9535 normalized
path. **No match is not an error:** the result is `[]` with exit code 0.

**Errors:**

| Problem | Error | CLI exit |
|---|---|---|
| Invalid syntax, unsupported function, query longer than 16,384 characters or nested deeper than 64 levels | `InvalidQuery` with the 1-based character position | 2 (usage) |
| Input not valid JSON | as for every command | 1, 3 or 5 |
| More than 50,000,000 evaluation steps, more than 5,000,000 selected nodes, or a result larger than 4 × the input limit (256 MiB) | `QueryLimit` | 5 (limit) |

The CLI parses the query before reading any input, so an invalid query costs no I/O. The CLI
is strict: whitespace around the query is an error, as RFC 9535 requires. The GUI trims it
from the text box. Inside a query, whitespace is allowed where RFC 9535 allows it (between
segments, inside brackets, around operators), with one exception the RFC also makes: a query
compared in a filter must be a singular query, whose brackets hold no whitespace
(`$[?@[0] == 1]` and `$[?@['a'] == 1]` are valid, `$[?@[ 0 ] == 1]` is an `InvalidQuery`;
`$[?@[ 0 ]]`, an existence test, is valid). Query expressions are only evaluated as data selectors. Nothing in a
query can execute code, read files or access the network.

### 4.8 Structural comparison (Task 1060)

`jsonfmt diff LEFT RIGHT` and the GUI's *Compare with file…* / *Compare with clipboard*
(the input is the left document) compare two documents by **structure and value**, never by
text. Formatting, whitespace and member order cannot cause a difference.

- **Objects** are matched by member name; **member order is not significant**.
- **Arrays** are compared **by position**: element `i` with element `i`. Extra elements are
  reported as added or removed at the end. Inserting an element at the front therefore shows
  as changed elements plus one addition. Positional comparison keeps the work linear in the
  document size and the result predictable for large inputs. No sequence alignment is
  attempted.
- **Scalars** are equal when their JSON values are equal. Numbers compare by value and exactly
  (`1`, `1.0` and `1e0` are equal); strings compare exactly.
- **Missing versus null:** a member present on only one side is *added* or *removed*. A member
  that is `null` on one side and has a value on the other is *changed*.
- **Type changes** are *changed* entries. The text format names both types, for example
  `(string → number)`.

**Text format** (default, and in the GUI): one line per difference, then a summary line.

```
~ $['age']: 30 → 31
- $['tags'][1]: "b"
+ $['email']: null
3 differences (1 added, 1 removed, 1 changed).
```

Paths are RFC 9535 normalized paths, as in query results. Values are compact JSON, shortened
after 200 characters. Equal documents give
`No differences: the documents are structurally equal.` Removed array elements are listed
from the highest index down.

**JSON Patch format** (`--format json-patch`): an RFC 6902 array of `add` / `remove` /
`replace` operations with RFC 6901 JSON Pointer paths. Applying it to the left document yields
the right one; a property test checks this on generated document pairs. Each `remove` and
`replace` also carries the left value as `"old"`, which patch processors ignore. Equal
documents give `[]`. `--indent` applies to this format only.

**Exit status (CLI):** 0 when the documents are equal, **6 when they differ** (not an error),
and the usual 1–5 when an input cannot be read or parsed. The error names the file it belongs
to. Code 1 cannot be used for "different", because it already means invalid input.

**Limits:** each document is subject to the normal input limits (§7). Output is proportional
to the inputs: at most one line or operation per value in either document.

### 4.9 JSON Lines output (Task 1128)

`--to jsonl` (aliases `ndjson`, `jsonlines`) writes every element of a top-level array as one
line of compact JSON, in order, joined with LF. Numbers keep their exact text and `sort_keys`
applies inside each record. Records are compact, so indentation does not apply (CLI usage error,
like CSV).

- The document must be an **array**; any other root is a conversion error at `$`. An **empty
  array** is an empty dataset: the output is empty text (zero records), and an empty file or
  stdout gets **no** newline (§6), so it reads back as `[]` (§4.14).
- As for every output, the engine adds no final newline; files and stdout get one (§6).
- Round trip: JSON Lines → JSON (§4.14) → JSON Lines gives the records back byte for byte
  when they were compact (property test `json_lines_round_trip`).

### 4.10 C#, Python and Rust types (Tasks 1134–1136)

`--to csharp` (`cs`, `c#`), `--to python` (`py`) and `--to rust` (`rs`) generate types from
the document as **one sample**. They use the same inference as TypeScript (§4.5): one merged
shape per array, optional members for keys missing in some objects, nullable members for
values that were `null` somewhere, and the same type names (`Root`, `Address`, `OrdersItem`).
Each output starts with a header comment saying that it describes one sample. The output is
deterministic plain ASCII: keys are escaped in string literals. Integers that do not fit in 64
bits use a wider type in C# and Rust, as noted below.

| | C# (System.Text.Json, .NET 8, C# 11) | Python 3.11+ (`typing.TypedDict`) | Rust (serde) |
|---|---|---|---|
| Object | `public sealed record Name` with `init` properties | `class Name(TypedDict)`; the functional form `Name = TypedDict("Name", {...})` when a key is not a plain identifier, a keyword or starts with `__` | `pub struct Name` deriving `Debug, Clone, PartialEq, Serialize, Deserialize` |
| Key | `[JsonPropertyName("key")]` on a PascalCase property | the key itself | `snake_case` field, `#[serde(rename = "key")]` when different; keywords are raw (`r#type`); `self`/`super`/`crate`/`Self` get `_` |
| Member in every object | `required` | plain | plain |
| Member missing in some objects | nullable `T?` | `NotRequired[T]` | `Option<T>` with `#[serde(default, skip_serializing_if = "Option::is_none")]` |
| `null` somewhere | nullable `T?` | `T \| None` | `Option<T>` |
| Integer / decimal | `long` / `double` (`decimal` when an integer exceeds 64 bits) | `int` / `float` | `i64` / `f64` (`serde_json::Number` when an integer exceeds 64 bits) |
| Mixed types, unknown items | `JsonElement` | union (`str \| int`), `Any` | `serde_json::Value` |
| Always-empty object | `Dictionary<string, JsonElement>` | `dict[str, Any]` | `serde_json::Map<String, serde_json::Value>` |
| Non-object root | no type; a comment names `JsonSerializer.Deserialize<List<RootItem>>(json)` | `Root = list[RootItem]` | `pub type Root = Vec<RootItem>;` |
| Order | breadth-first from `Root` | dependencies first (no forward references) | breadth-first from `Root` |

Type names never clash with keywords or common framework types (`String` → `StringType`) and
are unique. Member names are unique within a type and never equal the type's own name (C#).
`sort_keys` orders members; indentation applies.

Verification: golden files for every fixture (`fixtures/expected/*.cs|py|rs`). The opt-in
compiler tests in `crates/jsonfmt-core/tests/generation.rs` also build every fixture and
sample:

- C# with `dotnet build` (LangVersion 11, warnings as errors), then deserialize each sample with
  System.Text.Json;
- Python by running `py_compile` and executing the module, plus mypy `--strict` when installed;
- Rust with `cargo run --offline` in a temporary crate, deserializing each sample with
  serde_json.

`numbers.json` is compiled but not deserialized: it holds `1e400` on purpose, which no 64-bit
float can hold.

### 4.11 Repair (Task 1129)

`jsonfmt repair` turns almost-JSON into strict JSON with exactly four **conservative** repairs,
each outside strings only:

| Repair | Example | Result |
|---|---|---|
| trailing comma before `]` or `}` (whitespace and comments may sit between) | `[1, 2,]` | `[1, 2]` |
| `//` line comment and `/* */` block comment | `{ /* c */ "a": 1 }` | `{   "a": 1 }` |
| single-quoted string (`\'` → `'`, `"` → `\"`; other escapes kept) | `{'a': 'it\'s'}` | `{"a": "it's"}` |
| unquoted object key: an ASCII identifier (letters, digits, `_`, `$`, not starting with a digit) directly followed by `:` | `{name: 1}` | `{"name": 1}` |

- **Valid JSON is returned byte for byte**, with no repairs reported.
- Everything else is copied unchanged: layout, numbers, key order and escapes. A block comment
  becomes one space, or its own line breaks, so line numbers never change.
- The result is checked with the strict parser. If it is still invalid (for example a missing
  comma, `undefined`, `NaN`, or a duplicate key after quoting), repair fails with the strict
  parser's error at its position **in the original input**. Nothing is guessed. Unterminated
  single-quoted strings and block comments are errors.
- Repair is idempotent: the repaired output is valid JSON, so repairing it again changes
  nothing (property test).
- **Report:** one entry per repair with line, column (1-based characters, as in §2.6) and kind,
  for example `line 3, column 9: removed a trailing comma`. Never with content.
- Size, encoding and depth limits apply as for parsing (§7).
- CLI: the repaired JSON goes to stdout or `-o`, the report to stderr. `--check` writes nothing
  and exits 0 when the input is valid JSON, **6** when it needs repairs, and 1 when it cannot be
  repaired (§8).
- GUI: the repaired JSON goes to the output and the report to the status bar. The input changes
  only through the explicit "Use as input" action, which asks first when the input has unsaved
  edits. Save writes the output.

### 4.12 JSON Patch and Merge Patch (Task 1130)

`jsonfmt patch DOC PATCH` applies an RFC 6902 **JSON Patch** (an array of operations), or with
`--merge` an RFC 7396 **JSON Merge Patch**. The result is formatted like `format` (indent and
`sort_keys`).

- All six operations are supported: `add`, `remove`, `replace`, `move`, `copy`, `test`.
  Operations apply in order.
- The patch is **atomic**: the first failing operation fails the whole patch and nothing is
  written.
- Pointers follow RFC 6901: `~1` is `/`, `~0` is `~`, and any other `~` sequence is an error.
  Array indexes are `0` or have no leading zero. `-` means "after the last element" and is
  valid for `add` only (and as the target of `move` and `copy`).
- The root (`""`) can be replaced or added (both replace the whole document) but not removed.
  A value cannot be moved into one of its own children.
- `test` compares like `diff` (§4.8): numbers by exact value (`1.0` equals `1`), objects without
  regard to member order.
- A patch document that is not an array of operation objects with a string `op` and `path` (and
  `from` or `value` where required) is an error. Unknown members are ignored, as RFC 6902
  requires.
- **Merge Patch:** an object patch merges recursively, a `null` member removes that member,
  and any other patch replaces the target.
- **Errors** are invalid input (exit 1) and name the operation index (from 0) and its pointer,
  never values: `cannot apply patch: operation 0 ("/b/0"): test failed: the value differs`.
- **Limits:** both documents are subject to §7. One patch may insert, copy or compare at most
  50,000,000 values (counted recursively), charged before anything is copied, and the result must
  stay within the depth limit. Repeated `copy` operations are therefore bounded, and cannot
  overflow the stack. The bound is large: the worst case (a small document doubled by `copy`
  until the limit) peaked at 2.9 GB on Windows, about the same as a 64 MiB input of small
  numbers (3.2 GB). A patch error from the limit is exit 1, like every patch error.
- Round trip: the JSON Patch that `diff --format json-patch` prints for A and B turns A into B
  (property test `diff_patch_transforms_left_into_right`).

### 4.13 Redaction (Task 1131)

`jsonfmt redact` replaces sensitive values with a string. The result is formatted like `format`.

- `--key NAME` (repeatable) matches object members named `NAME` at any depth. Matching ignores
  letter case (Unicode lower-casing) unless `--case-sensitive` is given. The member's whole
  value, including any nested object or array, is replaced.
- `--path QUERY` (repeatable) is an RFC 9535 JSONPath query (§4.7). Every node it selects is
  replaced; `$` replaces the whole document.
- `--replacement TEXT` sets the replacement string (default `[REDACTED]`). The replacement is
  always a JSON string, whatever the original type.
- At least one `--key` or `--path` is required (usage error, exit 2, checked before reading
  input).
- **Overlaps are deterministic:** when one selected location lies inside another, only the
  outer one is replaced. The reported count is the number of **distinct locations** replaced.
- Redaction is best-effort: it changes exactly the matched locations, and secrets elsewhere
  (for example inside a free-text value) stay. The CLI prints only the count to stderr (`-q`
  hides it); original values are never printed, logged or stored. The GUI does not save the
  redaction fields between sessions.

### 4.14 JSON Lines input (Task 1128)

JSON Lines (NDJSON) input is read by `validate --jsonl`, `minify --jsonl` and
`convert --from jsonl --to json`. Files named `*.jsonl` or `*.ndjson` are read as JSON Lines
automatically by `validate`, `minify` and `convert --to json`.

- Each line is one record and may hold **any JSON value**. The rules of §2 apply per record:
  exact numbers, duplicate keys rejected, depth limit per record.
- Lines end with LF or CRLF (mixed is fine). The newline after the last record is optional, and
  a UTF-8 BOM at the start is ignored.
- **Empty input** (0 bytes, or only a BOM) is an **empty dataset**: zero records. `validate`
  reports 0 records, `minify` writes empty output and `convert --to json` writes `[]`.
- A **blank line** (empty, or only whitespace) is an error, except the empty string after the
  final newline. Input that is not empty but holds no value (a lone line break, or only spaces)
  is therefore a blank record at line 1, not an empty dataset. Plain JSON input is unchanged:
  empty input is still `EmptyInput`.
- Errors give the record's own line and column in the input:
  `invalid JSON at line 3, column 6: …`, and `blank line; every JSON Lines record must be a JSON
  value`. Nothing is written when any record is invalid.
- `validate` reports the number of records. `minify` writes every record compact on its own
  line (LF), with optional `sort_keys`. `--to json` writes one pretty JSON array of the records.
- The size limit applies to the whole input.

### 4.15 CSV input (Task 1132)

`convert --from csv --to json` (or a `*.csv` file with `--to json`) reads RFC 4180 CSV into a
JSON array of objects, members in column order.

- **Quoting:** `"` quotes fields, `""` is a quote inside a quoted field, and quoted fields may
  span lines. Text after a closing quote, or an unclosed quoted field, is an error. A `"` inside
  an unquoted field is data. LF and CRLF both work, and a UTF-8 BOM is ignored.
- **Delimiter:** `--csv-delimiter comma` (default), `semicolon` or `tab` (`,`, `;` and `\t` are
  accepted too).
- **Header:** by default the first row names the columns, and names must be unique (an error
  names both columns). With `--csv-header false`, every row is data and the columns are named
  `column1`, `column2`, …
- **Rows** must have as many fields as the header, or as the first row without a header. A
  ragged row is an error naming its line and its data row (counted from 1 after the header):
  `invalid CSV at line 2, column 1: row 1 has 3 fields but the header has 2`.
- **Values** are strings by default, so nothing is lost. With `--csv-types` a cell that is
  exactly a JSON number becomes that number (text kept exactly), `true` and `false` become
  booleans, and an empty cell becomes `null`. `007`, `+1`, `1,5` and `TRUE` stay strings.
- A header without rows gives `[]`. Empty input is `EmptyInput`.
- Messages never contain data cells. A duplicate header name is shown shortened and escaped,
  as duplicate JSON keys are. The depth limit must allow an array of objects (2).

### 4.16 YAML input (Task 1133)

`convert --from yaml --to json` (or a `*.yaml` / `*.yml` file with `--to json`) reads
**exactly one** YAML 1.2 document with the parser `saphyr-parser` (pure Rust, no I/O).

- A second document (`---`) is an error.
- **Core schema:**
  - null: `null`, `~` or empty;
  - booleans: `true` and `false` in any of `true`, `True`, `TRUE`;
  - integers: decimal, `0o` octal and `0x` hex;
  - floats: decimal.
  Numbers become exact JSON number text: `+1` → `1`, `007` → `7`, `1.` → `1.0`, `.5` → `0.5`,
  `0x1F` → `31`. Everything else is a string, and quoted and block scalars are always strings.
- **Not representable in JSON, so errors:** `.inf`, `.nan`, integers beyond 128 bits in octal
  or hex, and tags other than the core tags `!!str`, `!!int`, `!!float`, `!!bool`, `!!null`,
  `!!seq`, `!!map` (which are honored and checked).
- **Keys** must be scalars: a sequence, mapping or alias as a key is an error. The key text is
  used as written (`1: a` gives `"1"`), and two keys with the same text (including `1` and
  `"1"`) are an error, as duplicate keys are in JSON.
- **Anchors and aliases** are expanded, but alias expansion may produce at most 1,000,000 values.
  Beyond that it is a limit error (exit 5), which stops "billion laughs" input. Nesting deeper
  than the depth limit is a limit error.
- **Characters:** only YAML 1.2 printable characters (`c-printable`, §5.1) are accepted: tab,
  line breaks, printable ASCII, NEL and the rest of Unicode except C0 and C1 controls, DEL and
  U+FFFE/U+FFFF. A raw control character is an error anywhere, even in a quoted string or a
  comment (`the character U+001B is not allowed in YAML`); the escape `"\e"` or `"\x1b"` in a
  double-quoted string is the way to write one.
- Errors give line and column. Messages contain keys (shortened and escaped, as for duplicate
  JSON keys) but never scalar values.
- `convert --to yaml` (§4.4) followed by `--from yaml` gives the same JSON (property test
  `yaml_import_round_trips_the_yaml_converter`).

## 5. Options matrix

| Option | Format | Minify | Validate | XML | CSV | YAML | TypeScript | JSON Schema | Query |
|---|---|---|---|---|---|---|---|---|---|
| indent (1–16 spaces, tab) | ✓ | – | – | ✓ | ✗ CLI usage error | ✓ (tab → 2 spaces) | ✓ | ✓ | ✓ |
| sort keys | ✓ | ✓ | – | ✓ | ✓ (columns) | ✓ | ✓ (members) | ✓ (properties) | ✓ (inside values) |
| CSV formula policy | – | – | – | ✗ CLI usage error | ✓ | ✗ CLI usage error | ✗ CLI usage error | ✗ CLI usage error | – |
| paths | – | – | – | – | – | – | – | – | ✓ |

v0.3.0 operations:

| Option | JSON Lines output | C# / Python / Rust | Import (`--to json`) | CSV import options | Repair | Patch | Redact |
|---|---|---|---|---|---|---|---|
| indent | ✗ CLI usage error | ✓ | ✓ | – | – (layout kept) | ✓ | ✓ |
| sort keys | ✓ (inside records) | ✓ (members) | ✓ | – | – | ✓ | ✓ |
| `--csv-header`, `--csv-types`, `--csv-delimiter` | ✗ | ✗ | ✓ with `--from csv` only, else ✗ | ✓ | – | – | – |
| `--from` other than json | ✗ (only `--to json`) | ✗ | ✓ | – | – | – | – |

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
- Output size is not separately limited for format, minify, validate and convert; it is
  proportional to the input. Query results can repeat data (`$..*`), so they are limited to
  4 × the input limit, together with a bound on evaluation work (§4.7).

## 8. Error categories and exit codes (Tasks 1011, 1080)

| Category | Errors | CLI exit | GUI |
|---|---|---|---|
| (success) | | 0 | green status |
| (documents differ, `diff`; repairs needed, `repair --check`) | | 6 | green status with the summary |
| invalid input | `EmptyInput`, `Parse`, `DuplicateKey`, `InvalidEncoding`, `Import` (JSON Lines blank line, CSV, YAML), `Patch` | **1** | red status with location |
| usage | bad flag/value, unknown format, incompatible options, `InvalidQuery` | **2** | n/a for options (controls prevent it); red status for an invalid query |
| I/O | unreadable input, unwritable output, `OutputExists` | **3** | red status; overwrite → dialog |
| conversion | `UnsupportedConversion` | **4** | red status with JSON path |
| limit | `InputTooLarge`, `NestingTooDeep`, `QueryLimit`, `ImportLimit` (YAML alias expansion) | **5** | red status |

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
| Diff | colored lines in the output pane (also marked `+`/`-`/`~`) | same text on stdout; exit 6 when different |
| Query with whitespace around it | trimmed | usage error (RFC 9535 is strict) |
| Repair report | status bar (first 3 repairs, then "N more") | one stderr line per repair |
| Redact selectors | comma-separated keys and one JSONPath box | repeatable `--key` and `--path` |
| Opening `*.jsonl`, `*.csv`, `*.yaml` | selects the JSON Lines, CSV to JSON or YAML to JSON tool | `validate`, `minify` and `convert --to json` read the format |

## 10. Update checking (Task 1063)

**Status: in v0.2.0 as a user-initiated check with manual installation (decision D20,
2026-12-03, superseding D18; [ADR 0012](architecture/decisions/0012-update-checking.md)).**
Automatic installation is not part of v0.2.0 or v0.3.0 (Task 1117, deferred to v0.4.0).

- **Only on request.** The check runs when the user runs `jsonfmt update` (CLI) or chooses
  *Help → Check for updates…* (GUI). Nothing is checked at startup or in the background, so
  there is nothing to switch off and no setting is stored. Every other command and view makes
  no network connection (enforced by `tests/architecture.rs` and a CLI test).
- **Source.** One HTTPS `GET` to the GitHub REST API "list releases" endpoint of the official
  repository: `https://api.github.com/repos/ZuhaibSohail163/jsonfmt/releases?per_page=10`
  (owner and name from the Git remote). Headers: `Accept: application/vnd.github+json`,
  `X-GitHub-Api-Version: 2022-11-28`, `User-Agent: jsonfmt/<version>`. No body, cookies,
  account, token, document content, file names or other identifiers. Proxy settings come from
  `HTTPS_PROXY` / `ALL_PROXY` / `NO_PROXY`. Certificates are checked against the Mozilla root
  store built into the program.
- **Transport limits.** HTTPS only, including redirects (at most 3). 10-second limit for the
  whole request. The status must be 200 and the content type JSON, and bodies over 2 MiB are
  rejected unread.
- **Errors** never affect anything else in the program. CLI: one line on stderr, exit status
  3. GUI: a message in the update dialog with *Try again*. Kinds: `offline` (no connection),
  `timeout`, `rate-limited` (HTTP 429, or 403 with no requests left), `network` (TLS, other
  HTTP status, redirects), `bad-response` (not a release list). HTTP 404 means the repository
  is not publicly visible.
- **Reading the list (untrusted input).** Entries that are not objects, drafts, tags that are
  not SemVer versions or contain characters other than letters, digits, `.`, `_` and `-`, and
  release pages outside `https://github.com/ZuhaibSohail163/jsonfmt/releases/` are skipped.
  Assets are kept only if the name uses that same safe alphabet and the link is exactly
  `…/releases/download/<tag>/<name>`. A `digest` is used only in the form `sha256:` + 64 hex
  digits. Release notes lose control characters (no terminal escape sequences), CRLF becomes
  LF, and notes are cut at 20,000 characters.
- **Versions and channels.** Semantic Versioning 2.0.0 precedence, including pre-releases
  (`1.0.0-rc.1 < 1.0.0`). A leading `v` is accepted, and build metadata is ignored.
  *Stable* (default) offers only releases that are neither marked pre-release nor have a
  pre-release suffix. *Pre-release* (`--pre`, or the dialog's checkbox, not remembered)
  offers both. Drafts are never offered (the public API does not list them, and the parser
  drops them as well).
- **Installation and platform.** The platform comes from the build (`OS`/`ARCH`). The
  installation method is detected from the executable's real path and its neighbours:
  - Windows installer: `uninstall.exe` next to the program;
  - portable archive: `jsonfmt-gui` next to it;
  - Debian package: listed by dpkg;
  - macOS app: inside `.app/Contents/MacOS`;
  - Homebrew: `Cellar`/`Caskroom`, or the `jsonfmt-gui` cask is installed;
  - WinGet: `Microsoft\WinGet` paths;
  - development build: a Cargo output directory, so custom target directories count too.
    That is a profile directory (`debug`, `release`, …) holding Cargo's lock files or
    `.fingerprint`, with the program directly in it, in its `deps/`, or in
    `build/<package>/<hex hash>/out/` (no other ancestors are examined); also any
    `target/debug/` or `target/release/` path;
  - otherwise a CLI archive. A desktop program is never classified as a CLI archive.
- **Result.** The installed and newest versions, release date, release notes, and the matching
  download: the asset named as in [BUILD.md](../BUILD.md#release-assets) for the installation
  method and platform, with size and GitHub's SHA-256. Package managers get their command
  instead (`brew upgrade …`, `winget upgrade …`), and development builds are pointed at a
  rebuild. A missing asset or a platform without builds sends the user to the release page.
  The result also lists numbered manual steps: download, compare the SHA-256, optionally
  `gh attestation verify`, then install the way the copy was installed. Nothing is
  downloaded, replaced, installed or executed by jsonfmt.
- **Desktop presentation (v0.3.0).** The desktop app shows the result without the release
  notes: the installed and latest versions, a link to the release page, and on request the
  update instructions for the detected platform and installation (the install script for the
  locations it installs to, the package manager's command, the `.deb` command, or the manual
  steps). The CLI output, `--json` fields and release notes in the CLI are unchanged.
- **Machine-readable output.** `jsonfmt update --json` prints one JSON object with the fields
  `current`, `channel`, `status` (`update-available` | `up-to-date` | `no-releases`),
  `update_available`, `latest` (`version`, `prerelease`, `published`, `url`, `notes`), and
  `installation` (`method`, `path`, `target`). It also has `download` (`kind`: `asset` with
  `name`, `url`, `size`, `sha256`, or `missing`, `package-manager` or `release-page`) and
  `steps`. Field names are a contract.
