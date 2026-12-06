# Test fixtures

Shared inputs for the core, CLI and GUI tests. Every file here is **byte-exact**: `.gitattributes`
marks `fixtures/**` as `-text`, so Git never converts line endings or encodings. Do not
"fix" these files; their bytes *are* the test case.

## How the directories are used

| Directory | Used by | Contract |
|---|---|---|
| `valid/` | `jsonfmt-core/tests/engine.rs` (goldens, round trips, XML/YAML checks), `jsonfmt-core/tests/generation.rs` (schema validation, TypeScript compile), `jsonfmt-cli/tests/parity.rs`, `jsonfmt-gui/src/worker.rs` | must validate; each file gets golden outputs in `expected/` |
| `invalid/` | `engine.rs::every_invalid_fixture_fails_with_a_typed_error`, `cli.rs::every_invalid_fixture_exits_one`, `parity.rs` | must be rejected with category *invalid input* (CLI exit 1) |
| `expected/` | golden outputs `<name>.{pretty.json,sorted4.json,min.json,xml,yaml,csv,ts,schema.json}` (`.ts`/`.schema.json`: TypeScript and JSON Schema generation, v0.2.0) | regenerate only for intended changes: `UPDATE_GOLDEN=1 cargo test -p jsonfmt-core --test engine golden`, then review `git diff` |
| `regression/` | named tests for specific reported bugs | never edited; one file per incident |
| `update/` | `jsonfmt-core/tests/update_assets.rs` | `github-releases.json`: a GitHub REST API "list releases" response in the real field layout (a draft v0.4.0, a pre-release v0.3.0-rc.1 and a stable v0.2.0, each with the 10 packages, `SHA256SUMS` and `manifest.json` of BUILD.md "Release assets"; v0.3.0 and v0.4.0 use the names introduced in 0.2.1, v0.2.0 keeps its published names). Not a `valid/` input; update it when the release asset names change |

Adding a file to `valid/` or `invalid/` automatically adds it to every test above. A new `valid/`
file needs goldens (command above).

## Catalog by category

| Category | Fixtures |
|---|---|
| Typical documents | `valid/people.json` (array of records, formula-like value), `valid/config.json` (mixed object), `regression/order_escaped_quote.json` (Phase 1 report) |
| Escaped characters | `valid/escapes.json` (`\"` `\\` `\/` `\n` `\r` `\t` `\uXXXX`, surrogate pair, U+2028, escaped key), `valid/unicode.json` (non-ASCII, control escape, BOM-like char) |
| Numeric edge cases | `valid/numbers.json` (`-0`, `1.50`, exponents, `u64::MAX`, > `u64`, 30-digit decimal, `1e400`); `invalid/leading_zero.json`, `invalid/nan.json` |
| Nested structures | `valid/nested.json` (20 levels of objects and arrays), `valid/config.json` |
| Line endings | `valid/crlf_line_endings.json` (CRLF throughout); other files are LF; CSV goldens contain CRLF by design |
| Duplicate keys | `invalid/duplicate_key.json`, `invalid/duplicate_key_escaped.json` (`"name"` vs `"name"`) |
| Incomplete input | `invalid/unterminated.json`, `invalid/unterminated_string.json` (ends after an escaped quote), `invalid/truncated_order.json` (document cut mid-way) |
| Syntax errors | `invalid/trailing_comma.json`, `invalid/single_quotes.json`, `invalid/comment.json`, `invalid/multiple_values.json`, `invalid/lone_surrogate.json`, `invalid/nbsp_indentation.json` (U+00A0 indentation copied from a web page) |
| Empty input | `invalid/empty.json` (0 bytes), `invalid/whitespace_only.json` |
| Byte-level / encoding | `invalid/utf16.json` (UTF-16 LE with BOM), `invalid/bad_utf8.json` (invalid UTF-8 sequence) |
| Conversion edge cases | `people.json` (CSV formula injection, sparse rows); `unicode.json` (U+0007 makes XML fail, by design); `escapes.json`/`unicode.json` (YAML/XML escaping) |
| Large inputs | generated in code, not stored: 10 MB (`edge_cases.rs`), 64 MiB + 1 (`cli.rs`), 10/50 MB (`examples/bench.rs`) |
