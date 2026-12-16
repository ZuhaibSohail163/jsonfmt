//! Engine benchmark (Task 1076). Generates 10 MB and 50 MB documents and
//! times every operation through `AppContext`, the path both GUI and CLI use.
//!
//!     cargo run --release -p jsonfmt-core --example bench
//!
//! Optional: `--write-fixtures DIR` writes the generated inputs so the CLI can
//! be timed end to end (see docs/BENCHMARKS.md). Results are machine-specific;
//! record them per OS in docs/BENCHMARKS.md.
#![allow(clippy::print_stdout, clippy::unwrap_used)]

use std::time::Instant;

use jsonfmt_core::{
    AppContext, ConvertJson, ConvertOptions, FormatJson, FormatOptions, ImportJson, ImportOptions,
    InputFormat, LinesAction, LinesJson, MinifyJson, OutputFormat, PatchKind, RedactJson,
    RedactOptions, RepairJson, ValidateJson,
};

fn generate(target_bytes: usize) -> String {
    let mut s = String::with_capacity(target_bytes + 256);
    s.push('[');
    let mut i = 0u64;
    while s.len() < target_bytes {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&format!(
            "{{\"id\":{i},\"name\":\"user {i}\",\"email\":\"user{i}@example.com\",\
             \"active\":{},\"score\":{}.25,\"note\":\"caf\\u00e9 \\\"quoted\\\"\"}}",
            i.is_multiple_of(2),
            i % 1000
        ));
        i += 1;
    }
    s.push(']');
    s
}

fn time<T>(label: &str, size: usize, f: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let out = f();
    let secs = start.elapsed().as_secs_f64();
    println!(
        "{label:<22} {:>8.1} ms  {:>7.1} MB/s",
        secs * 1000.0,
        size as f64 / 1_048_576.0 / secs
    );
    out
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let write_dir = args
        .iter()
        .position(|a| a == "--write-fixtures")
        .map(|i| std::path::PathBuf::from(&args[i + 1]));
    let ctx = AppContext::new();
    for mb in [10usize, 50] {
        let input = generate(mb * 1024 * 1024);
        let size = input.len();
        println!("\n== {mb} MB document ({size} bytes)");
        if let Some(dir) = &write_dir {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join(format!("bench-{mb}mb.json")), &input).unwrap();
        }
        time("validate", size, || {
            ctx.validate(&ValidateJson {
                input: input.clone(),
            })
            .unwrap()
        });
        let pretty = time("format (2 spaces)", size, || {
            ctx.format(&FormatJson {
                input: input.clone(),
                options: FormatOptions::default(),
            })
            .unwrap()
        });
        time("format --sort-keys", size, || {
            let options = FormatOptions {
                sort_keys: true,
                ..Default::default()
            };
            ctx.format(&FormatJson {
                input: input.clone(),
                options,
            })
            .unwrap()
        });
        drop(pretty);
        time("minify", size, || {
            ctx.minify(&MinifyJson {
                input: input.clone(),
                sort_keys: false,
            })
            .unwrap()
        });
        for target in OutputFormat::ALL {
            time(&format!("convert {}", target.as_str()), size, || {
                ctx.convert(&ConvertJson {
                    input: input.clone(),
                    target,
                    options: ConvertOptions::default(),
                })
                .unwrap()
            });
        }
        v030(&ctx, &input, mb);
    }
}

/// v0.3.0 operations (Tasks 1128–1133) on the same document, or on the same records in the
/// input format (JSON Lines, CSV, YAML) converted from it.
fn v030(ctx: &AppContext, input: &str, mb: usize) {
    let convert = |target| {
        ctx.convert(&ConvertJson {
            input: input.to_string(),
            target,
            options: ConvertOptions::default(),
        })
        .unwrap()
    };
    let lines = convert(OutputFormat::JsonLines);
    let size = lines.len();
    println!("-- JSON Lines, {mb} MB of records ({size} bytes)");
    time("jsonl validate", size, || {
        ctx.lines(&LinesJson {
            input: lines.clone(),
            action: LinesAction::Validate,
        })
        .unwrap()
    });
    time("jsonl minify", size, || {
        ctx.lines(&LinesJson {
            input: lines.clone(),
            action: LinesAction::Minify { sort_keys: false },
        })
        .unwrap()
    });
    let import = |text: &str, from| {
        ctx.import(&ImportJson {
            input: text.to_string(),
            from,
            options: ImportOptions::default(),
            format: FormatOptions::default(),
        })
        .unwrap()
    };
    time("jsonl to json", size, || {
        import(&lines, InputFormat::JsonLines)
    });
    drop(lines);
    let size = input.len();
    println!("-- repair, patch, redact ({size} bytes)");
    time("repair (valid input)", size, || {
        ctx.repair(&RepairJson {
            input: input.to_string(),
        })
        .unwrap()
    });
    // Every object gets a trailing comma: the scanner rewrites the whole document.
    let lenient = input.replace("}", ",}");
    time("repair (all objects)", lenient.len(), || {
        ctx.repair(&RepairJson {
            input: lenient.clone(),
        })
        .unwrap()
    });
    drop(lenient);
    time("redact (key)", size, || {
        ctx.redact(&RedactJson {
            input: input.to_string(),
            options: RedactOptions {
                keys: vec!["email".into()],
                ..RedactOptions::default()
            },
        })
        .unwrap()
    });
    let doc = ctx.parse(input).unwrap();
    let ops = ctx
        .parse(r#"[{"op":"replace","path":"/0/name","value":"x"},{"op":"remove","path":"/1"},{"op":"add","path":"/-","value":{}}]"#)
        .unwrap();
    time("patch (3 ops)", size, || {
        ctx.patch(&doc, &ops, PatchKind::Json, &FormatOptions::default())
            .unwrap()
    });
    drop(doc);
    let csv = convert(OutputFormat::Csv);
    let size = csv.len();
    time("csv to json", size, || import(&csv, InputFormat::Csv));
    drop(csv);
    let yaml = convert(OutputFormat::Yaml);
    let size = yaml.len();
    time("yaml to json", size, || import(&yaml, InputFormat::Yaml));
}
