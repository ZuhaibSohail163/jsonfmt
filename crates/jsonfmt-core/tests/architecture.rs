//! Architecture enforcement (Task 1105; rules in docs/ARCHITECTURE.md §2 and
//! ADR 0003/0004).
//!
//! 1. **Crate rules** are checked against the resolved dependency graph from
//!    `cargo metadata`, not by searching manifests: what matters is what
//!    actually ends up linked into each binary.
//! 2. **Layer rules** inside `jsonfmt-core` are checked by scanning `crate::…`
//!    paths and forbidden I/O APIs in each layer's source files. Rust has no
//!    module-level dependency metadata, so this is the most reliable available
//!    signal; comments are ignored.
//!
//! Both checkers are pure functions. The `*_detects_*` tests feed them known
//! violations, proving the checks can fail.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

const CORE: &str = "jsonfmt-core";
const CLI: &str = "jsonfmt-cli";
const GUI: &str = "jsonfmt-gui";

/// Crates that would mean a GUI/windowing stack is linked.
const GUI_CRATE_PREFIXES: [&str; 6] = ["iced", "winit", "wgpu", "rfd", "softbuffer", "tiny-skia"];
/// HTTP and TLS client crates. No workspace member may depend on one until a
/// network transport for update checks is added (deferred to v0.3.0: Task 1063,
/// decision D18, docs/SPEC.md §10);
/// this keeps "the applications never contact the network" an enforced rule.
const NETWORK_CRATE_PREFIXES: [&str; 8] = [
    "ureq",
    "reqwest",
    "hyper",
    "rustls",
    "native-tls",
    "openssl",
    "curl",
    "isahc",
];
/// JSON/format libraries the front ends must reach only through the core.
const FORMAT_CRATES: [&str; 5] = [
    "serde_json",
    "quick-xml",
    "csv",
    "serde_yaml_ng",
    "serde_yaml",
];

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

// ---------------------------------------------------------------------------
// Crate-level rules
// ---------------------------------------------------------------------------

/// Simplified view of `cargo metadata`: package name → runtime (normal)
/// dependency names, and the workspace members.
#[derive(Debug, Default)]
struct Graph {
    members: BTreeSet<String>,
    normal_deps: BTreeMap<String, BTreeSet<String>>,
}

impl Graph {
    fn from_metadata(meta: &Value) -> Self {
        let names: BTreeMap<&str, &str> = meta["packages"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| (p["id"].as_str().unwrap(), p["name"].as_str().unwrap()))
            .collect();
        let members = meta["workspace_members"]
            .as_array()
            .unwrap()
            .iter()
            .map(|id| names[id.as_str().unwrap()].to_string())
            .collect();
        let mut normal_deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for node in meta["resolve"]["nodes"].as_array().unwrap() {
            let from = names[node["id"].as_str().unwrap()].to_string();
            let entry = normal_deps.entry(from).or_default();
            for dep in node["deps"].as_array().unwrap() {
                let is_normal = dep["dep_kinds"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|k| k["kind"].is_null());
                if is_normal {
                    entry.insert(names[dep["pkg"].as_str().unwrap()].to_string());
                }
            }
        }
        Graph {
            members,
            normal_deps,
        }
    }

    /// Every crate linked into `root` at runtime (transitive normal deps).
    fn closure(&self, root: &str) -> BTreeSet<String> {
        let mut seen = BTreeSet::new();
        let mut stack = vec![root.to_string()];
        while let Some(name) = stack.pop() {
            for dep in self.normal_deps.get(&name).into_iter().flatten() {
                if seen.insert(dep.clone()) {
                    stack.push(dep.clone());
                }
            }
        }
        seen
    }

    fn direct(&self, name: &str) -> BTreeSet<String> {
        self.normal_deps.get(name).cloned().unwrap_or_default()
    }
}

fn starts_with_any(name: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|p| {
        name == *p || name.starts_with(&format!("{p}_")) || name.starts_with(&format!("{p}-"))
    })
}

/// All crate-level rule violations, as readable messages.
fn crate_rule_violations(g: &Graph) -> Vec<String> {
    let mut v = Vec::new();
    let expected: BTreeSet<String> = [CORE, CLI, GUI].iter().map(|s| s.to_string()).collect();
    if g.members != expected {
        v.push(format!(
            "workspace members {:?} differ from {:?}; update CI and this test",
            g.members, expected
        ));
    }

    let core = g.closure(CORE);
    for name in &core {
        if starts_with_any(name, &GUI_CRATE_PREFIXES) || starts_with_any(name, &["clap"]) {
            v.push(format!("{CORE} must not depend on UI/CLI crate `{name}`"));
        }
    }
    for name in g.closure(CLI) {
        if starts_with_any(&name, &GUI_CRATE_PREFIXES) {
            v.push(format!(
                "{CLI} must stay headless but links GUI crate `{name}`"
            ));
        }
    }
    for member in &g.members {
        for name in g.closure(member) {
            if starts_with_any(&name, &NETWORK_CRATE_PREFIXES) {
                v.push(format!(
                    "{member} depends on network crate `{name}`; network access needs an approved transport (docs/SPEC.md §10)"
                ));
            }
        }
    }
    for front in [CLI, GUI] {
        let direct = g.direct(front);
        if !direct.contains(CORE) {
            v.push(format!("{front} must depend on {CORE}"));
        }
        for lib in FORMAT_CRATES {
            if direct.contains(lib) {
                v.push(format!(
                    "{front} depends directly on `{lib}`; JSON/format processing belongs in {CORE}"
                ));
            }
        }
    }
    if g.direct(CLI).contains(GUI) || g.direct(GUI).contains(CLI) {
        v.push(format!("{CLI} and {GUI} must not depend on each other"));
    }
    for member in &g.members {
        if g.closure(member).contains(member) {
            v.push(format!("dependency cycle through `{member}`"));
        }
    }
    if core.contains(CLI) || core.contains(GUI) {
        v.push(format!("{CORE} must not depend on a front end"));
    }
    v
}

fn real_graph() -> Graph {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let out = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(workspace_root())
        .output()
        .expect("run cargo metadata");
    assert!(
        out.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Graph::from_metadata(&serde_json::from_slice(&out.stdout).unwrap())
}

#[test]
fn workspace_satisfies_crate_rules() {
    let g = real_graph();
    let violations = crate_rule_violations(&g);
    assert!(violations.is_empty(), "{violations:#?}");
    // Sanity: the graph really was resolved (the GUI links iced).
    assert!(g.closure(GUI).contains("iced"));
}

/// Builds a small graph for the negative tests.
/// Dependency edges of a synthetic graph: (crate, its runtime deps).
type Edges = Vec<(&'static str, &'static [&'static str])>;

fn graph(edges: &[(&str, &[&str])]) -> Graph {
    let mut g = Graph {
        members: [CORE, CLI, GUI].iter().map(|s| s.to_string()).collect(),
        ..Graph::default()
    };
    for (from, to) in edges {
        g.normal_deps
            .entry(from.to_string())
            .or_default()
            .extend(to.iter().map(|s| s.to_string()));
    }
    g
}

fn healthy() -> Edges {
    vec![
        (CORE, &["serde_json"]),
        (CLI, &[CORE, "clap"]),
        (GUI, &[CORE, "iced"]),
        ("iced", &["winit"]),
    ]
}

#[test]
fn crate_checker_accepts_a_healthy_graph() {
    assert_eq!(
        crate_rule_violations(&graph(&healthy())),
        Vec::<String>::new()
    );
}

#[test]
fn crate_checker_detects_violations() {
    let cases: Vec<(&str, Edges)> = vec![
        (
            "headless",
            vec![(CLI, &[CORE, "clap", "helper"]), ("helper", &["iced_core"])],
        ),
        (
            "must not depend on UI/CLI crate `clap`",
            vec![(CORE, &["clap"])],
        ),
        (
            "must not depend on UI/CLI crate `wgpu`",
            vec![(CORE, &["wgpu"])],
        ),
        (
            "depends directly on `serde_json`",
            vec![(GUI, &[CORE, "iced", "serde_json"])],
        ),
        ("must depend on jsonfmt-core", vec![(CLI, &["clap"])]),
        ("must not depend on each other", vec![(GUI, &[CORE, CLI])]),
        ("cycle", vec![(CORE, &["x"]), ("x", &[CORE])]),
        (
            "depends on network crate `rustls`",
            vec![(GUI, &[CORE, "iced", "ureq"]), ("ureq", &["rustls"])],
        ),
    ];
    for (expected, extra) in cases {
        let mut edges = healthy();
        edges.retain(|(from, _)| !extra.iter().any(|(f, _)| f == from));
        edges.extend(extra);
        let v = crate_rule_violations(&graph(&edges));
        assert!(
            v.iter().any(|m| m.contains(expected)),
            "expected `{expected}` in {v:#?}"
        );
    }
    let mut g = graph(&healthy());
    g.members.insert("jsonfmt-extra".into());
    assert!(crate_rule_violations(&g)[0].contains("workspace members"));
}

// ---------------------------------------------------------------------------
// Layer rules inside jsonfmt-core
// ---------------------------------------------------------------------------

/// Layer of a source file relative to `src/`.
fn layer_of(rel: &Path) -> &'static str {
    match rel.components().next().and_then(|c| c.as_os_str().to_str()) {
        Some("domain") => "domain",
        Some("application") => "application",
        Some("infrastructure") => "infrastructure",
        _ => "root", // lib.rs, composition.rs: may use everything
    }
}

/// (forbidden `crate::` modules, forbidden external paths) per layer.
fn layer_rules(layer: &str) -> (&'static [&'static str], &'static [&'static str]) {
    const NO_IO: &[&str] = &[
        "std::fs",
        "std::net",
        "std::process",
        "std::env",
        "tempfile::",
    ];
    match layer {
        "domain" => (&["application", "infrastructure", "composition"], NO_IO),
        "application" => (&["infrastructure", "composition"], NO_IO),
        "infrastructure" => (&["composition"], &[]),
        _ => (&[], &[]),
    }
}

/// Removes `//` comments (incl. doc comments) so prose cannot trigger a rule.
fn code_only(src: &str) -> String {
    src.lines()
        .map(|l| match l.find("//") {
            Some(i) => &l[..i],
            None => l,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn layer_violations(files: &[(PathBuf, String)]) -> Vec<String> {
    let mut v = Vec::new();
    for (rel, src) in files {
        let layer = layer_of(rel);
        let (modules, apis) = layer_rules(layer);
        let code = code_only(src);
        for m in modules {
            if code.contains(&format!("crate::{m}")) {
                v.push(format!("{} ({layer}) imports crate::{m}", rel.display()));
            }
        }
        for api in apis {
            if code.contains(api) {
                v.push(format!("{} ({layer}) uses I/O API `{api}`", rel.display()));
            }
        }
        // `super::super` could climb out of a layer unnoticed; layers use `crate::`.
        if layer != "root" && code.contains("super::super") {
            v.push(format!(
                "{} uses super::super; use crate:: paths",
                rel.display()
            ));
        }
    }
    v
}

fn core_sources() -> Vec<(PathBuf, String)> {
    fn walk(dir: &Path, base: &Path, out: &mut Vec<(PathBuf, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, base, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let rel = path.strip_prefix(base).unwrap().to_path_buf();
                out.push((rel, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out = Vec::new();
    walk(&src, &src, &mut out);
    out
}

#[test]
fn core_layers_respect_dependency_direction() {
    let files = core_sources();
    let layers: BTreeSet<&str> = files.iter().map(|(p, _)| layer_of(p)).collect();
    assert_eq!(
        layers,
        ["application", "domain", "infrastructure", "root"]
            .into_iter()
            .collect(),
        "every layer directory must exist"
    );
    let v = layer_violations(&files);
    assert!(v.is_empty(), "{v:#?}");
}

#[test]
fn layer_checker_detects_violations() {
    let f = |p: &str, s: &str| (PathBuf::from(p), s.to_string());
    let bad = [
        f("domain/x.rs", "use crate::application::ports::JsonParser;"),
        f("domain/convert/y.rs", "let _ = std::fs::read(\"a\");"),
        f(
            "application/z.rs",
            "use crate::infrastructure::SerdeJsonParser;",
        ),
        f("infrastructure/w.rs", "use crate::composition;"),
        f("domain/s.rs", "use super::super::application;"),
    ];
    let v = layer_violations(&bad);
    assert_eq!(v.len(), bad.len(), "{v:#?}");

    let ok = [
        f(
            "domain/x.rs",
            "use crate::domain::JsonValue; // see crate::application",
        ),
        f(
            "application/z.rs",
            "use crate::domain::Limits;\nuse super::ports::JsonParser;",
        ),
        f(
            "infrastructure/w.rs",
            "use crate::application::ports::JsonParser;\nuse std::fs;",
        ),
        f(
            "composition.rs",
            "use crate::infrastructure::SerdeJsonParser;",
        ),
    ];
    assert_eq!(layer_violations(&ok), Vec::<String>::new());
}

// ---------------------------------------------------------------------------
// CI coverage of the workspace
// ---------------------------------------------------------------------------

#[test]
fn ci_runs_the_quality_gate_on_the_whole_workspace() {
    let ci = std::fs::read_to_string(workspace_root().join(".github/workflows/ci.yml")).unwrap();
    for cmd in [
        "cargo fmt --all -- --check",
        "cargo clippy --workspace --all-targets --locked -- -D warnings",
        "cargo test --workspace --locked",
        "cargo build --workspace --locked",
    ] {
        assert!(ci.contains(cmd), "ci.yml no longer runs `{cmd}`");
    }
    for os in ["ubuntu", "windows-latest", "macos-latest"] {
        assert!(ci.contains(os), "ci.yml test matrix lost {os}");
    }
}
