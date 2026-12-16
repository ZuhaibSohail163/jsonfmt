//! Task 1040: measurements behind the virtualised-viewer feasibility report in
//! docs/BENCHMARKS.md. No window is opened and nothing is written to disk.
//!
//! A virtualised viewer would keep the full text in memory, index its line
//! starts once, and give the editor widget only the lines in view. This
//! example times those building blocks against what the app does today
//! (`text_editor::Content::with_text` on the whole text, on the UI thread):
//!
//! ```text
//! cargo run --release --locked -p jsonfmt-gui --example viewer_feasibility
//! ```

#![allow(clippy::print_stdout)]

use std::time::{Duration, Instant};

type Content = iced::widget::text_editor::Content<iced::Renderer>;

/// Formatted JSON with short lines, like the output of `format` on an API export.
fn sample(bytes: usize) -> String {
    let mut out = String::with_capacity(bytes + 256);
    out.push_str("[\n");
    let mut i = 0u64;
    while out.len() < bytes {
        out.push_str(&format!(
            "  {{\n    \"id\": {i},\n    \"name\": \"user {i}\",\n    \"active\": true,\n    \"score\": {}.5\n  }},\n",
            i % 97
        ));
        i += 1;
    }
    out.push_str("  {}\n]");
    out
}

fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    starts.extend(after_newlines(text.as_bytes()));
    starts
}

fn after_newlines(bytes: &[u8]) -> impl Iterator<Item = usize> + '_ {
    bytes
        .iter()
        .enumerate()
        .filter(|&(_, &b)| b == b'\n')
        .map(|(i, _)| i + 1)
}

fn best_of<T>(runs: usize, mut f: impl FnMut() -> T) -> (Duration, T) {
    let mut best = Duration::MAX;
    let mut last = None;
    for _ in 0..runs {
        let start = Instant::now();
        let value = f();
        best = best.min(start.elapsed());
        last = Some(value);
    }
    (best, last.expect("at least one run"))
}

fn ms(d: Duration) -> String {
    format!("{:.1} ms", d.as_secs_f64() * 1000.0)
}

fn main() {
    const WINDOW: usize = 200; // lines in view, with margin
    println!("{:<34} {:>12} {:>12}", "", "1 MiB", "64 MiB");
    let small = sample(1 << 20);
    let large = sample(64 << 20);

    let (t_small, _) = best_of(3, || Content::with_text(&small));
    println!(
        "{:<34} {:>12} {:>12}",
        "whole text into the editor (today)",
        ms(t_small),
        "not done"
    );

    let (i_small, starts_small) = best_of(3, || line_starts(&small));
    let (i_large, starts_large) = best_of(3, || line_starts(&large));
    println!(
        "{:<34} {:>12} {:>12}",
        "line index, built once",
        ms(i_small),
        ms(i_large)
    );
    println!(
        "{:<34} {:>12} {:>12}",
        "  lines / index memory",
        format!(
            "{} / {} KiB",
            starts_small.len(),
            starts_small.len() * 8 / 1024
        ),
        format!(
            "{} / {} MiB",
            starts_large.len(),
            (starts_large.len() * 8) >> 20
        )
    );

    for (label, text, starts) in [
        ("1 MiB", &small, &starts_small),
        ("64 MiB", &large, &starts_large),
    ] {
        // A window in the middle of the document: slice by the index and load only that.
        let first = starts.len() / 2;
        let (t, content) = best_of(20, || {
            let end = starts.get(first + WINDOW).map_or(text.len(), |&e| e);
            Content::with_text(&text[starts[first]..end])
        });
        assert_eq!(content.line_count(), WINDOW + 1);
        println!(
            "{:<34} {:>12}",
            format!("{WINDOW}-line window ({label})"),
            ms(t)
        );
    }
}
