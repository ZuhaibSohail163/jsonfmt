//! Documentation consistency (Task 1110): every relative link in the
//! repository's Markdown files must point to an existing file, and every
//! `#anchor` must match a heading in the target (GitHub slug rules).
//! External links (http/https/mailto) are not checked, to keep tests offline.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn markdown_files(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if !matches!(name.as_str(), "target" | ".git" | ".idea" | "node_modules") {
                    walk(&path, out);
                }
            } else if name.ends_with(".md") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    walk(root, &mut out);
    out.sort();
    out
}

/// Lines outside fenced code blocks.
fn prose_lines(text: &str) -> Vec<(usize, &str)> {
    let mut in_fence = false;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if !in_fence {
            out.push((i + 1, line));
        }
    }
    out
}

/// Inline link targets `[text](target)` on a line, ignoring inline code spans.
fn link_targets(line: &str) -> Vec<String> {
    let mut cleaned = String::new();
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
            in_code = !in_code;
        } else if !in_code {
            cleaned.push(c);
        }
    }
    let mut targets = Vec::new();
    let mut rest = cleaned.as_str();
    while let Some(i) = rest.find("](") {
        let after = &rest[i + 2..];
        if let Some(end) = after.find(')') {
            targets.push(after[..end].trim().to_string());
            rest = &after[end..];
        } else {
            break;
        }
    }
    targets
}

/// GitHub-style heading anchor.
fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

fn anchors(text: &str) -> BTreeSet<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (_, line) in prose_lines(text) {
        let trimmed = line.trim_start();
        if trimmed.starts_with('#') {
            let heading = trimmed.trim_start_matches('#').replace('`', "");
            let base = slug(&heading);
            let mut candidate = base.clone();
            let mut n = 1;
            while seen.contains(&candidate) {
                candidate = format!("{base}-{n}");
                n += 1;
            }
            seen.insert(candidate);
        }
    }
    seen
}

#[test]
fn slugs_follow_github_rules() {
    assert_eq!(slug("1. Toolchain setup"), "1-toolchain-setup");
    assert_eq!(slug("9. Line endings (Git)"), "9-line-endings-git");
    assert_eq!(slug("Manual GUI smoke test"), "manual-gui-smoke-test");
    assert_eq!(
        slug("2. Layer boundaries and dependency direction"),
        "2-layer-boundaries-and-dependency-direction"
    );
    let a = anchors("# A\n## B\n```\n# not a heading\n```\n## B\n");
    assert_eq!(a, ["a", "b", "b-1"].into_iter().map(String::from).collect());
    assert_eq!(
        link_targets("see [x](a.md#b), `[y](ignored.md)` and [z](https://e.org)"),
        ["a.md#b", "https://e.org"]
    );
}

#[test]
fn relative_markdown_links_resolve() {
    let root = repo_root();
    let files = markdown_files(&root);
    assert!(
        files.len() >= 20,
        "found only {} Markdown files",
        files.len()
    );
    let mut broken = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).unwrap();
        for (line_no, line) in prose_lines(&text) {
            for target in link_targets(line) {
                if target.starts_with("http://")
                    || target.starts_with("https://")
                    || target.starts_with("mailto:")
                    || target.is_empty()
                {
                    continue;
                }
                let (path_part, anchor) = match target.split_once('#') {
                    Some((p, a)) => (p, Some(a)),
                    None => (target.as_str(), None),
                };
                let resolved = if path_part.is_empty() {
                    file.clone()
                } else {
                    file.parent().unwrap().join(path_part)
                };
                let where_ = format!(
                    "{}:{line_no} -> {target}",
                    file.strip_prefix(&root).unwrap().display()
                );
                if !resolved.exists() {
                    broken.push(format!("{where_} (missing file)"));
                    continue;
                }
                if let Some(anchor) = anchor
                    && resolved.extension().is_some_and(|e| e == "md")
                {
                    let target_text = std::fs::read_to_string(&resolved).unwrap();
                    if !anchors(&target_text).contains(anchor) {
                        broken.push(format!("{where_} (missing anchor)"));
                    }
                }
            }
        }
    }
    assert!(
        broken.is_empty(),
        "broken documentation links:\n{}",
        broken.join("\n")
    );
}
