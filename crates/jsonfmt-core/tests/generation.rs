//! TypeScript and JSON Schema generation (Task 1058), checked with
//! independent tools:
//!
//! * every generated schema is valid against the draft 2020-12 meta-schema
//!   and accepts the sample it was generated from (`jsonschema` crate);
//! * generated TypeScript type-checks with a real TypeScript compiler
//!   (`deno check`);
//! * generated C# builds with `dotnet build` and the samples deserialize
//!   into it with System.Text.Json; generated Python runs on Python 3.11+
//!   (and passes mypy when it is installed); generated Rust passes
//!   `cargo check` and the samples deserialize into it with serde_json
//!   (Tasks 1134–1136).
//!
//! The compiler tests need the tools and are ignored by default; run them
//! with `cargo test -p jsonfmt-core --test generation -- --ignored`.
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

mod common;

use common::*;
use jsonfmt_core::{AppContext, ConvertJson, ConvertOptions, IndentStyle, JsonValue, OutputFormat};

fn generate(input: &str, target: OutputFormat, options: ConvertOptions) -> String {
    AppContext::new()
        .convert(&ConvertJson {
            input: input.into(),
            target,
            options,
        })
        .unwrap()
}

/// Samples that exercise the inference rules beyond the fixtures.
const SAMPLES: &[&str] = &[
    "0",
    "-1.5e3",
    "\"text\"",
    "true",
    "null",
    "[]",
    "{}",
    "[[]]",
    "[{}]",
    r#"[1, "a", null, true, {"k": 1}, [2]]"#,
    r#"[{"a": 1}, {"b": "x"}, {"a": null, "b": "y", "c": []}]"#,
    r#"{"nested": {"deeper": {"deepest": [{"x": 1}, {"x": 2.5, "y": null}]}}}"#,
    r##"{"odd keys": 1, "": 2, "2nd": 3, "é": 4, "a\"b": 5, "$ref": "#/x"}"##,
    r#"{"root": {"a": 1}, "Root": {"b": 2}, "string": {"c": 3}, "array": [{"d": 4}]}"#,
];

fn all_inputs() -> Vec<(String, String)> {
    let mut inputs: Vec<(String, String)> = valid_fixture_names()
        .into_iter()
        .map(|name| {
            let text = read_fixture(&format!("valid/{name}"));
            (name, text)
        })
        .collect();
    for (i, s) in SAMPLES.iter().enumerate() {
        inputs.push((format!("sample {i}"), (*s).to_string()));
    }
    inputs
}

#[test]
fn schemas_are_valid_draft_2020_12_and_accept_their_sample() {
    for (name, input) in all_inputs() {
        for sort_keys in [false, true] {
            let options = ConvertOptions {
                sort_keys,
                ..ConvertOptions::default()
            };
            let text = generate(&input, OutputFormat::JsonSchema, options);
            let schema: serde_json::Value = serde_json::from_str(&text).unwrap();
            assert_eq!(
                schema["$schema"], "https://json-schema.org/draft/2020-12/schema",
                "{name}"
            );
            jsonschema::meta::validate(&schema)
                .unwrap_or_else(|e| panic!("{name}: invalid schema: {e}\n{text}"));
            let validator = jsonschema::validator_for(&schema).unwrap();
            let sample: serde_json::Value =
                serde_json::from_str(input.strip_prefix('\u{FEFF}').unwrap_or(&input)).unwrap();
            if let Err(e) = validator.validate(&sample) {
                panic!("{name}: sample rejected by its own schema: {e}\n{text}");
            }
        }
    }
}

#[test]
fn schemas_reject_documents_of_another_shape() {
    let text = generate(
        r#"{"id": 1, "tags": ["a"]}"#,
        OutputFormat::JsonSchema,
        ConvertOptions::default(),
    );
    let schema: serde_json::Value = serde_json::from_str(&text).unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for (doc, ok) in [
        (r#"{"id": 2, "tags": []}"#, true),
        (r#"{"id": 2, "tags": [], "extra": 1}"#, true), // objects stay open
        (r#"{"id": 2}"#, false),                        // missing required member
        (r#"{"id": 2.5, "tags": []}"#, false),          // integer expected
        (r#"{"id": 1, "tags": [1]}"#, false),           // string items expected
        ("[]", false),
    ] {
        let v: serde_json::Value = serde_json::from_str(doc).unwrap();
        assert_eq!(validator.is_valid(&v), ok, "{doc}");
    }
}

#[test]
fn generation_is_deterministic_and_follows_indent() {
    for (name, input) in all_inputs() {
        for target in [OutputFormat::TypeScript, OutputFormat::JsonSchema] {
            let first = generate(&input, target, ConvertOptions::default());
            assert_eq!(
                generate(&input, target, ConvertOptions::default()),
                first,
                "{name} {target}"
            );
            let tabs = generate(
                &input,
                target,
                ConvertOptions {
                    indent: IndentStyle::Tab,
                    ..ConvertOptions::default()
                },
            );
            assert!(!tabs.contains("\n  "), "{name} {target}: {tabs}");
        }
    }
}

#[test]
fn typescript_declares_one_root_and_exported_names_only() {
    for (name, input) in all_inputs() {
        let ts = generate(&input, OutputFormat::TypeScript, ConvertOptions::default());
        assert!(ts.starts_with("// Generated by jsonfmt"), "{name}");
        let roots = ts
            .lines()
            .filter(|l| {
                l.starts_with("export interface Root {") || l.starts_with("export type Root =")
            })
            .count();
        assert_eq!(roots, 1, "{name}\n{ts}");
        for line in ts.lines().filter(|l| l.starts_with("export ")) {
            assert!(
                line.starts_with("export interface ") || line.starts_with("export type "),
                "{name}: {line}"
            );
        }
        // Balanced braces: every interface is closed.
        assert_eq!(ts.matches('{').count(), ts.matches('}').count(), "{name}");
    }
}

/// Type-checks every generated declaration file with a real TypeScript
/// compiler, plus a usage file that assigns each sample to its root type.
#[test]
#[ignore = "needs Deno on PATH (deno check); run with --ignored"]
fn typescript_compiles_with_deno_check() {
    let dir = tempfile::tempdir().unwrap();
    let mut files = Vec::new();
    for (i, (name, input)) in all_inputs().into_iter().enumerate() {
        let ts = generate(&input, OutputFormat::TypeScript, ConvertOptions::default());
        let types = dir.path().join(format!("types{i}.ts"));
        std::fs::write(&types, &ts).unwrap();
        // The sample itself must be assignable to the generated root type.
        let value: JsonValue =
            serde_json::from_str(input.strip_prefix('\u{FEFF}').unwrap_or(&input)).unwrap();
        let usage = dir.path().join(format!("use{i}.ts"));
        std::fs::write(
            &usage,
            format!(
                "// {name}\nimport type {{ Root }} from \"./types{i}.ts\";\nexport const sample: Root = {};\n",
                serde_json::to_string(&value).unwrap()
            ),
        )
        .unwrap();
        files.push(types);
        files.push(usage);
    }
    let out = std::process::Command::new("deno")
        .arg("check")
        .args(&files)
        .current_dir(dir.path())
        .output()
        .expect("deno must be installed for this test");
    assert!(
        out.status.success(),
        "deno check failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Samples whose numbers fit the generated `long`/`i64` and `double`/`f64`
/// types (numbers.json deliberately holds integers beyond 64 bits and
/// `1e400`; docs/SPEC.md §4.10 states that limit).
fn deserializable(name: &str) -> bool {
    name != "numbers.json"
}

fn run(command: &mut std::process::Command, what: &str) {
    let out = command
        .output()
        .unwrap_or_else(|e| panic!("{what} must be installed for this test: {e}"));
    assert!(
        out.status.success(),
        "{what} failed:\n{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Builds every generated C# file with the .NET SDK and deserializes each
/// sample into its root type with System.Text.Json (which also enforces
/// `required`). Targets the newest installed SDK; the code uses C# 11
/// features only, as .NET 8 requires. No packages are needed (offline).
#[test]
#[ignore = "needs the .NET SDK on PATH (dotnet build); run with --ignored"]
fn csharp_builds_and_samples_deserialize() {
    let dir = tempfile::tempdir().unwrap();
    let mut checks = String::new();
    for (i, (name, input)) in all_inputs().into_iter().enumerate() {
        let code = generate(&input, OutputFormat::CSharp, ConvertOptions::default());
        // Each file gets its own namespace so the type names do not collide.
        let body = code.replacen(
            "using System.Text.Json.Serialization;\n",
            &format!("using System.Text.Json.Serialization;\n\nnamespace Sample{i};\n"),
            1,
        );
        std::fs::write(dir.path().join(format!("Sample{i}.cs")), body).unwrap();
        let json = input.strip_prefix('\u{FEFF}').unwrap_or(&input);
        std::fs::write(dir.path().join(format!("sample{i}.json")), json).unwrap();
        if deserializable(&name) && code.contains("public sealed record Root\n") {
            checks.push_str(&format!(
                "        Check<Sample{i}.Root>(\"sample{i}.json\");\n"
            ));
        }
    }
    std::fs::write(
        dir.path().join("Program.cs"),
        format!(
            "using System.Text.Json;\n\npublic static class Program\n{{\n    static void Check<T>(string file)\n    {{\n        var text = System.IO.File.ReadAllText(System.IO.Path.Combine(System.AppContext.BaseDirectory, file));\n        if (JsonSerializer.Deserialize<T>(text) is null) throw new System.Exception(file);\n    }}\n\n    public static void Main()\n    {{\n{checks}    }}\n}}\n"
        ),
    )
    .unwrap();
    let sdk = String::from_utf8(
        std::process::Command::new("dotnet")
            .args(["--version"])
            .output()
            .expect("dotnet must be installed for this test")
            .stdout,
    )
    .unwrap();
    let major = sdk.trim().split('.').next().unwrap().to_string();
    std::fs::write(
        dir.path().join("Check.csproj"),
        format!(
            "<Project Sdk=\"Microsoft.NET.Sdk\">\n  <PropertyGroup>\n    <OutputType>Exe</OutputType>\n    <TargetFramework>net{major}.0</TargetFramework>\n    <LangVersion>11</LangVersion>\n    <Nullable>enable</Nullable>\n    <TreatWarningsAsErrors>true</TreatWarningsAsErrors>\n  </PropertyGroup>\n  <ItemGroup>\n    <None Include=\"*.json\" CopyToOutputDirectory=\"PreserveNewest\" />\n  </ItemGroup>\n</Project>\n"
        ),
    )
    .unwrap();
    let dotnet = |args: &[&str]| {
        let mut c = std::process::Command::new("dotnet");
        c.args(args)
            .current_dir(dir.path())
            .env("DOTNET_CLI_TELEMETRY_OPTOUT", "1")
            .env("DOTNET_NOLOGO", "1")
            .env("DOTNET_SKIP_FIRST_TIME_EXPERIENCE", "1");
        c
    };
    run(
        &mut dotnet(&["build", "-nologo", "-v", "q"]),
        "dotnet build",
    );
    run(&mut dotnet(&["run", "--no-build"]), "dotnet run");
}

/// The first Python 3.11+ interpreter on PATH (`python3`, `python`, or the
/// Windows launcher `py -3`).
fn python() -> Option<Vec<String>> {
    for candidate in [vec!["python3"], vec!["python"], vec!["py", "-3"]] {
        let Ok(out) = std::process::Command::new(candidate[0])
            .args(&candidate[1..])
            .args(["-c", "import sys; print(sys.version_info[:2] >= (3, 11))"])
            .output()
        else {
            continue;
        };
        if out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "True" {
            return Some(candidate.iter().map(|s| s.to_string()).collect());
        }
    }
    None
}

/// Compiles (`py_compile`) and executes every generated Python module, so
/// annotations and functional TypedDict definitions are evaluated; runs mypy
/// as well when it is installed.
#[test]
#[ignore = "needs Python 3.11+ on PATH; run with --ignored"]
fn python_compiles_and_runs() {
    let python = python().expect("Python 3.11 or later must be installed for this test");
    let dir = tempfile::tempdir().unwrap();
    let mut files = Vec::new();
    for (i, (_, input)) in all_inputs().into_iter().enumerate() {
        let code = generate(&input, OutputFormat::Python, ConvertOptions::default());
        let path = dir.path().join(format!("sample{i}.py"));
        std::fs::write(&path, code).unwrap();
        files.push(path);
    }
    for file in &files {
        let mut compile = std::process::Command::new(&python[0]);
        compile
            .args(&python[1..])
            .args(["-I", "-m", "py_compile"])
            .arg(file);
        run(&mut compile, "py_compile");
        let mut execute = std::process::Command::new(&python[0]);
        execute.args(&python[1..]).arg("-I").arg(file);
        run(&mut execute, "python");
    }
    if std::process::Command::new("mypy")
        .arg("--version")
        .output()
        .is_ok()
    {
        let mut mypy = std::process::Command::new("mypy");
        mypy.arg("--strict").args(&files);
        run(&mut mypy, "mypy");
    } else {
        eprintln!("mypy is not installed; skipped the mypy check");
    }
}

/// Builds a temporary crate (no version control, offline) holding every
/// generated Rust file and a program that deserializes each sample into its
/// root type with serde_json.
#[test]
#[ignore = "needs cargo with serde/serde_json in the local registry cache; run with --ignored"]
fn rust_compiles_and_samples_deserialize() {
    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("src");
    std::fs::create_dir(&src).unwrap();
    let mut main = String::from("#![allow(dead_code)]\n");
    let mut checks = String::new();
    for (i, (name, input)) in all_inputs().into_iter().enumerate() {
        let code = generate(&input, OutputFormat::Rust, ConvertOptions::default());
        std::fs::write(src.join(format!("sample{i}.rs")), code).unwrap();
        let json = input.strip_prefix('\u{FEFF}').unwrap_or(&input);
        std::fs::write(src.join(format!("sample{i}.json")), json).unwrap();
        main.push_str(&format!("mod sample{i};\n"));
        if deserializable(&name) {
            checks.push_str(&format!(
                "    let _: sample{i}::Root = serde_json::from_str(include_str!(\"sample{i}.json\")).expect(\"sample{i}\");\n"
            ));
        }
    }
    main.push_str(&format!("\nfn main() {{\n{checks}}}\n"));
    std::fs::write(src.join("main.rs"), main).unwrap();
    std::fs::write(
        dir.path().join("Cargo.toml"),
        "[package]\nname = \"generated-check\"\nversion = \"0.0.0\"\nedition = \"2024\"\npublish = false\n\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }\nserde_json = \"1\"\n\n[workspace]\n",
    )
    .unwrap();
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut command = std::process::Command::new(cargo);
    command
        .args(["run", "--offline", "--quiet"])
        .current_dir(dir.path())
        .env("RUSTFLAGS", "-D warnings")
        .env("CARGO_TARGET_DIR", dir.path().join("target"));
    run(&mut command, "cargo run");
}
