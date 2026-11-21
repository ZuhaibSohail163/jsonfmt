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
    AppContext, ConvertJson, ConvertOptions, FormatJson, FormatOptions, MinifyJson, OutputFormat,
    ValidateJson,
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
    }
}
