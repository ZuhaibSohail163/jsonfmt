# Benchmarks (Task 1076)

## How to run

```bash
# Engine: generated 10 MB and 50 MB documents through AppContext (the path GUI and CLI share)
cargo run --release --locked -p jsonfmt-core --example bench
# Also write the generated inputs to disk, e.g. for timing the CLI end to end:
cargo run --release --locked -p jsonfmt-core --example bench -- --write-fixtures /tmp/jf-bench
# GUI editor cost and virtualised-viewer building blocks (Task 1040)
cargo run --release --locked -p jsonfmt-gui --example viewer_feasibility
```

CLI wall time and peak memory: run `target/release/jsonfmt` on the written files and sample the
process's peak working set. On Windows, use `Get-Process … PeakWorkingSet64`, as was done
for the table below. On Linux and macOS, use `/usr/bin/time -v` (Linux) or `/usr/bin/time -l`
(macOS).

The fixture is an array of flat objects (7 fields, strings with escapes and non-ASCII,
booleans, decimals): a typical API/log export shape.

## Pass thresholds (release gate)

| Metric | Threshold | Rationale |
|---|---|---|
| Engine throughput, release build, 10 MB, any operation | ≥ 10 MB/s | a 10 MB file completes in about a second |
| CLI end-to-end, 50 MB format | ≤ 10 s | interactive use stays tolerable at near-limit sizes |
| CLI peak memory | ≤ 16 × input size | the in-memory model costs about 11–13×; this bound catches regressions |
| CLI startup (`--version`) | ≤ 100 ms | scripting overhead |
| GUI | no processing on the UI thread | all parse/convert/file work runs in `worker::off_thread`, enforced by design and by `Effect` tests |

## Results

### Windows 11 Pro x64: Intel Core i7-9850H (2.6 GHz, 6 cores), 32 GB RAM, Rust 1.99.1, 2026-11-21

Engine (`--example bench`):

| Operation | 10 MB | 50 MB |
|---|---|---|
| validate | 254 ms (39 MB/s) | 1,240 ms (40 MB/s) |
| format (2 spaces) | 311 ms (32 MB/s) | 1,477 ms (34 MB/s) |
| format --sort-keys | 328 ms (31 MB/s) | 1,577 ms (32 MB/s) |
| minify | 336 ms (30 MB/s) | 1,408 ms (36 MB/s) |
| convert xml | 356 ms (28 MB/s) | 1,420 ms (35 MB/s) |
| convert csv | 378 ms (26 MB/s) | 1,572 ms (32 MB/s) |
| convert yaml | 408 ms (25 MB/s) | 1,447 ms (35 MB/s) |

CLI end to end (`target/release/jsonfmt`, file input, stdout redirected to a file):

| Command | 10 MB time | 10 MB peak RAM | 50 MB time | 50 MB peak RAM |
|---|---|---|---|---|
| `validate -q` | 287 ms | 114 MiB | 1,256 ms | 522 MiB |
| `format` | 355 ms | 130 MiB | 1,629 ms | 651 MiB |
| `minify` | 362 ms | 130 MiB | 1,511 ms | 587 MiB |
| `convert --to csv` | 366 ms | 123 MiB | 1,681 ms | 558 MiB |

CLI startup (`--version`): 14 ms. **All thresholds pass on this machine.**

Optimization history: the first measurement was about 10 MB/s for validate. Making the
duplicate-key pass borrow keys from the input, and use a linear scan for small objects instead
of allocating a `String` and a `HashSet` per object, raised it to about 39 MB/s.

### v0.3.0 operations, Windows 11 Pro x64 (same machine), Rust 1.99.1, 2026-12-16

Measured on Windows only. Linux and macOS have not been measured (see below). One run each;
the earlier rows of the same run agree with the 2026-11-21 table within ±25%, which shows the
run-to-run noise on this laptop.

Engine (`--example bench`). The JSON Lines, CSV and YAML inputs are the same records converted
by the engine, so their sizes differ from the JSON document:

| Operation | 10 MB | 50 MB |
|---|---|---|
| convert jsonl | 401 ms (25 MB/s) | 1,983 ms (25 MB/s) |
| convert csharp | 340 ms (29 MB/s) | 1,556 ms (32 MB/s) |
| convert python | 435 ms (23 MB/s) | 1,445 ms (35 MB/s) |
| convert rust | 341 ms (29 MB/s) | 1,378 ms (36 MB/s) |
| JSON Lines validate (10.1 / 50.8 MB) | 385 ms (25 MB/s) | 1,392 ms (35 MB/s) |
| JSON Lines minify | 512 ms (19 MB/s) | 1,845 ms (26 MB/s) |
| JSON Lines → JSON | 370 ms (26 MB/s) | 1,680 ms (29 MB/s) |
| repair, valid input (returned unchanged) | 250 ms (40 MB/s) | 1,254 ms (40 MB/s) |
| repair, a trailing comma in every object (84,566 / 414,179 repairs) | 302 ms (33 MB/s) | 1,510 ms (33 MB/s) |
| redact `--key email` | 426 ms (24 MB/s) | 2,452 ms (20 MB/s) |
| patch, 3 operations | 326 ms (31 MB/s) | 988 ms (51 MB/s) |
| CSV → JSON (5.7 / 28.6 MB) | 269 ms (21 MB/s) | 1,251 ms (23 MB/s) |
| YAML → JSON (11.0 / 54.8 MB) | 841 ms (13 MB/s) | 3,972 ms (14 MB/s) |

CLI end to end, 10 MB (`target/release/jsonfmt`, file input, stdout redirected; peak working
set sampled with `Get-Process`):

| Command | Time | Peak RAM |
|---|---|---|
| `validate -q` on `.jsonl` | 331 ms | 116 MiB |
| `minify` on `.jsonl` | 397 ms | 138 MiB |
| `convert --to json` on `.jsonl` | 406 ms | 131 MiB |
| `convert --to json` on `.csv` | 282 ms | 116 MiB |
| `convert --to json` on `.yaml` | 688 ms | 132 MiB |
| `repair`, valid input | 316 ms | 124 MiB |
| `repair`, 84,566 repairs (stderr to a file) | 371 ms | 128 MiB |
| `redact -k email` | 449 ms | 132 MiB |
| `convert --to rust` | 326 ms | 114 MiB |

Throughput: every operation is above the 10 MB/s threshold. Peak memory against the size of the
input file: JSON and YAML inputs 11.4–12.8×, JSON Lines up to 14.3× (`minify`), all within 16×.
**CSV import is 20.2×** (116 MiB for a 5.7 MiB file), over the 16× bound. CSV is much more
compact than the JSON it becomes, because column names are not repeated per row. The same peak
is 11.6× the 10 MB JSON document it produces, which is the size the bound was set for. Recorded
as a known cost rather than a regression. See [CSV import memory](#csv-import-memory-windows-11-same-machine-rust-1991-2026-12-17)
for the investigation and the proposed CSV criterion, a release decision noted in
IMPLEMENTATION_STATUS (Task 1076).

Found and fixed by these measurements:

- Repair positions were counted from the start of the line for every repair. That is
  quadratic on minified (one-line) input: 37 s for the 10 MB case above. Positions now
  continue from the previous repair. The result is the same, which is pinned by
  `many_repairs_on_one_line_have_exact_columns`.
- The CLI wrote one unbuffered stderr line per repair, which took 96 s for 84,566 repairs under
  PowerShell's redirection. The report is now written in one call.
- JSON Patch `copy` cloned its source before charging it to the work budget, so the operation
  that broke the budget first allocated its whole copy. Worst case (a 3 KB document doubled by
  40 copies, measured 2026-12-17 as the CLI's peak working set): 5.8 GB and 15.5 s, now 2.9 GB
  and 6.2 s. That is below the 3.0–3.2 GB of a legitimate 64 MiB array of small numbers
  (`validate` / `format`). The unit test for this bound now uses a budget of 10,000 values; at the
  real budget it needed 3.6 GB, and it was killed for running out of memory in a 6 GB Linux
  container.

### CSV import memory, Windows 11 (same machine), Rust 1.99.1, 2026-12-17

Investigation of the 20.2× result above. Peak memory was measured two ways:

- the CLI's **peak working set**, read from the OS (`GetProcessMemoryInfo`) after the process
  exits, so a short peak is never missed. The `Get-Process` sampling above can miss one;
- the **live heap** of the same import in a counting-allocator harness. This counts bytes
  requested, without allocator overhead, which shows where the memory goes.

A process with no input peaks at 5.7 MB. Inputs are 8 MB generated CSV files with CRLF
line endings, plus the 6.0 MB file of the table above; the output is the indented JSON.

| Shape (rows × columns) | Bytes per cell | Output | Peak before | Peak after | × input | × output |
|---|---|---|---|---|---|---|
| benchmark file, 84,566 × 6 (mixed) | 11.8 | 14.2 MB | 121.3 MB | 117.6 MB | 19.6× | 8.3× |
| narrow, 675,926 × 2 | 5.9 | 29.6 MB | 336.6 MB | 331.6 MB | 41.5× | 11.2× |
| medium, 116,875 × 7 | 9.8 | 21.3 MB | 187.3 MB | 174.0 MB | 21.7× | 8.2× |
| wide, 40,923 × 50 (numbers) | 3.9 | 36.5 MB | 399.4 MB | 367.8 MB | 46.0× | 10.1× |
| long column names (32 bytes), 307,693 × 5 | 5.2 | 77.8 MB | 463.5 MB | 406.1 MB | 50.8× | 5.2× |
| long fields (400 bytes), 18,674 × 3 | 142.8 | 9.0 MB | 50.7 MB | 41.8 MB | 5.2× | 4.7× |

`--csv-types` changes the peaks by less than 1.5%. Each run was repeated, and the results agreed
within 0.1%.

Where the memory goes (live heap):

| Holder | Cost | Notes |
|---|---|---|
| CSV text | 1× input | held by the command for the whole operation |
| quote pre-check, CSV reader | a few KB | streaming; no copy of the input, one reused record buffer |
| value tree | **124–309 bytes per cell** | per cell: an object entry (key, value and hash: 64 bytes), its hash-index slot, a copy of the column name, and the cell's own string. Per row: the object and its slot in the array |
| output text | 1× output | was up to 2.6× while the buffer grew by doubling |
| final newline (CLI) | 1× output | after the tree is freed, so not part of the peak |

Two narrow changes were made:

- the serializer measures the text first and allocates it once at the exact size
  (`domain/serialize.rs`). This applies to every command, not only CSV;
- the array of rows is trimmed after reading (`infrastructure/csv_import.rs`).

Together they lower the CSV peaks by 1.5–18% (4–57 MB). The value tree remains.
Its size depends on the number of cells, not on the number of input bytes. With the same data
model, no input-relative bound holds for CSV: a 2-column file of short values needs about 40×.
The column name is copied into every row because JSON objects own their keys.

**The 16× input bound is not met for CSV** (5.2–50.8× on these shapes). It was set for JSON
input, where the value tree is proportional to the input text, and it is unchanged for every
other operation. **Approved criterion (2026-12-17), CSV-to-JSON import only:** peak memory ≤
**16 × the size of the JSON produced**. Measured maximum: 11.2× (narrow file), so the criterion
is met on Windows and would catch a regression of about 40%.

What it is and is not:

- It is a relative regression target, **not an absolute memory guarantee**. The input limit
  (64 MiB) and depth limit are unchanged, and the JSON produced is not limited separately.
- **Remaining risk:** a 64 MiB CSV of short cells can produce about 250–650 MB of JSON (3.7×
  for the narrow shape, 9.7× with long column names) and peak at about 2.8–3.4 GB (41–51× the
  input). These are linear extrapolations from the 8 MB files, not measured at 64 MiB. On a
  machine with little free memory such an import can end in an out-of-memory abort instead of
  an error message.
- A streaming CSV-to-JSON writer would meet the input bound, but it would bypass the value
  model (ADR 0017). It stays a candidate for a later release and is not part of v0.3.0.
- Cross-platform evidence is still missing: these are Windows numbers only (1076 stays
  PARTIAL until macOS and Linux measurements exist).

The JSON Patch limitation is unchanged: its work budget bounds memory to about that of a
maximum-size input (worst case measured 2.9 GB, SPEC.md §4.12).

The serializer now writes every output in two passes (measure, then write), so the engine
benchmark was rerun on the final tree. On 2026-12-17, on the same machine with nothing else
running, every operation was 17–52 MB/s at 10 and 50 MB, above the 10 MB/s threshold. For
example, `format` at 10 MB took 358 ms (28 MB/s) and YAML import at 50 MB 17.3 MB/s. A rerun of
the CLI measurements above on the final build gave the same CSV peaks within 0.1%.

### Virtualised viewer feasibility (Task 1040), Windows 11, 2026-12-16

The GUI loads the whole input or output preview into iced's `text_editor::Content` on the UI
thread. The 2026-12-04 numbers under "Known costs" show the cost: about 1 s per MiB of
formatted JSON. A virtualised viewer would index line starts once (off the UI thread) and give
the widget only the lines in view. Its building blocks, measured with
`cargo run --release --locked -p jsonfmt-gui --example viewer_feasibility` (formatted JSON,
~15-byte lines, best of 3 or 20 runs):

| Step | 1 MiB | 64 MiB |
|---|---|---|
| whole text into the editor (what the app does today) | 979 ms | not attempted (about 1 min if linear) |
| line index, built once | 0.8 ms | 51.5 ms |
| index memory (8 bytes per line) | 558 KiB (71,475 lines) | 33 MiB (4.4 M lines) |
| load a 200-line window into the editor | 2.2 ms | 2.3 ms |

Conclusion: **feasible**. Loading a window costs the same at any document size and is about
400× cheaper than loading 1 MiB today, so scrolling could reload the window every frame. The
index adds about half the input size in memory for short lines, within the existing memory
budget.

Not solved by these numbers, and needed before a production viewer:

- iced 0.14's `text_editor` has no external scroll position, so a viewer needs its own
  scrollbar and must translate wheel and keyboard scrolling.
- Selection and copy across the window edge need custom handling.
- Find would search the full text and move the window.
- Highlighting is per line, so it stays cheap, but the highlighter state must restart at the
  window.

None of this is built in v0.3.0. Limits are unchanged (2 MiB editable input, 1 MiB previews).
Building it is a design change to the editor (design freeze) and is left for a later release.

### macOS / Linux

Not yet measured. Run the commands above on each release-candidate platform and add a section
here (required by [RELEASE_CHECKLIST.md](RELEASE_CHECKLIST.md)).

## Known costs and future work

- Peak memory is about 11–13× the input, because `serde_json::Value` with `preserve_order` and
  `arbitrary_precision` stores every number as a string and every object as an index map. The
  64 MiB input limit therefore caps peak memory at roughly 0.8 GiB.
- Possible later improvements: a streaming path for validate/minify (no tree), and a faster
  global allocator on Windows.
- GUI: the text editor widget is the limiting factor for very large text, hence the 2 MiB
  editable-input threshold and the 1 MiB input and output previews ([GUI.md](GUI.md)).
  Measured 2026-12-04 (Windows 11, release build, `text_editor::Content::with_text`, which runs
  on the UI thread): formatted JSON with ~31-byte lines takes 0.73 s for 512 KiB, 1.30 s for
  1 MiB, 2.97 s for 2 MiB and 4.89 s for 4 MiB; minified (one line) 0.05 s for 64 KiB, 0.26 s for
  1 MiB and 0.49 s for 2 MiB; 2 MiB of very short lines (`  1,`) 3.76 s. A fully editable 2 MiB
  input therefore pauses the window for up to about 3–4 s when it is loaded. Previews larger
  than 1 MiB need a widget that loads only the visible lines (later release).
- Very large documents, 2026-12-04 (Windows 11, release builds, compact generated data):
  `jsonfmt format` of 9.5 MB takes 0.41 s (peak ~153 MB) and of 60 MiB 2.24 s (peak ~0.9 GB,
  92 MB output); 70 MiB is refused at once with exit 5 (64 MiB limit). In the GUI's own code
  path (measured without a window) the 60 MiB file loads into large-file mode in 0.26 s,
  formats on the worker thread in 2.0 s, and its 1 MiB output preview takes 0.93 s to show;
  Save and Copy use the full 92 MB result.
