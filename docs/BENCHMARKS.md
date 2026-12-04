# Benchmarks (Task 1076)

## How to run

```bash
# Engine: generated 10 MB and 50 MB documents through AppContext (the path GUI and CLI share)
cargo run --release --locked -p jsonfmt-core --example bench
# Also write the generated inputs to disk, e.g. for timing the CLI end to end:
cargo run --release --locked -p jsonfmt-core --example bench -- --write-fixtures /tmp/jf-bench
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
