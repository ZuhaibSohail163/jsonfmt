//! Cross-interface parity, CLI side (Task 1089): for every fixture and option
//! set, the `jsonfmt` binary's stdout must equal the shared core's output plus
//! the documented trailing newline, and failures must map to the core's error
//! category. The GUI side runs the same matrix against the GUI worker
//! (crates/jsonfmt-gui/src/worker.rs tests).
#![allow(clippy::unwrap_used, clippy::expect_used)] // test code

use std::path::PathBuf;
use std::process::Command;

use jsonfmt_core::{
    AppContext, Command as CoreCommand, ConvertJson, ConvertOptions, CsvFormulaPolicy, FormatJson,
    FormatOptions, ImportJson, ImportOptions, IndentStyle, InputFormat, JsonPathQuery, LinesAction,
    LinesJson, MinifyJson, OutputFormat, QueryJson, QueryOptions, RedactJson, RedactOptions,
    RepairJson, with_trailing_newline,
};

fn fixtures() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

type Builder = Box<dyn Fn(String) -> CoreCommand>;

fn cases() -> Vec<(Vec<String>, Builder)> {
    let mut v: Vec<(Vec<String>, Builder)> = Vec::new();
    for (flag, indent) in [
        ("2", IndentStyle::Spaces(2)),
        ("4", IndentStyle::Spaces(4)),
        ("tab", IndentStyle::Tab),
    ] {
        for sort in [false, true] {
            let mut args = vec!["format".to_string(), "--indent".into(), flag.into()];
            if sort {
                args.push("--sort-keys".into());
            }
            v.push((
                args,
                Box::new(move |input| {
                    CoreCommand::Format(FormatJson {
                        input,
                        options: FormatOptions {
                            indent,
                            sort_keys: sort,
                        },
                    })
                }),
            ));
        }
    }
    for sort in [false, true] {
        let mut args = vec!["minify".to_string()];
        if sort {
            args.push("--sort-keys".into());
        }
        v.push((
            args,
            Box::new(move |input| {
                CoreCommand::Minify(MinifyJson {
                    input,
                    sort_keys: sort,
                })
            }),
        ));
    }
    for target in AppContext::new().supported_targets() {
        for sort in [false, true] {
            let mut args = vec!["convert".to_string(), "--to".into(), target.as_str().into()];
            if sort {
                args.push("--sort-keys".into());
            }
            v.push((
                args,
                Box::new(move |input| {
                    CoreCommand::Convert(ConvertJson {
                        input,
                        target,
                        options: ConvertOptions {
                            sort_keys: sort,
                            ..Default::default()
                        },
                    })
                }),
            ));
        }
    }
    v.push((
        vec![
            "convert".into(),
            "--to".into(),
            "csv".into(),
            "--csv-formula".into(),
            "off".into(),
        ],
        Box::new(|input| {
            CoreCommand::Convert(ConvertJson {
                input,
                target: OutputFormat::Csv,
                options: ConvertOptions {
                    csv_formula_policy: CsvFormulaPolicy::Off,
                    ..Default::default()
                },
            })
        }),
    ));
    // JSONPath queries (Task 1059): values and normalized paths.
    for (query, paths) in [("$..*", false), ("$..[0]", true), ("$[*]", true)] {
        let mut args = vec!["query".to_string()];
        if paths {
            args.push("--paths".into());
        }
        args.push(query.into());
        v.push((
            args,
            Box::new(move |input| {
                CoreCommand::Query(QueryJson {
                    input,
                    query: JsonPathQuery::parse(query).unwrap(),
                    options: QueryOptions {
                        with_paths: paths,
                        ..Default::default()
                    },
                })
            }),
        ));
    }
    // v0.3.0 (Tasks 1128–1133): JSON Lines minify, JSON to JSON, repair, redact.
    v.push((
        vec!["minify".into(), "--jsonl".into()],
        Box::new(|input| {
            CoreCommand::Lines(LinesJson {
                input,
                action: LinesAction::Minify { sort_keys: false },
            })
        }),
    ));
    v.push((
        vec![
            "convert".into(),
            "--to".into(),
            "json".into(),
            "--sort-keys".into(),
        ],
        Box::new(|input| {
            CoreCommand::Import(ImportJson {
                input,
                from: InputFormat::Json,
                options: ImportOptions::default(),
                format: FormatOptions {
                    sort_keys: true,
                    ..Default::default()
                },
            })
        }),
    ));
    v.push((
        vec!["repair".into()],
        Box::new(|input| CoreCommand::Repair(RepairJson { input })),
    ));
    v.push((
        vec!["redact".into(), "--key".into(), "name".into()],
        Box::new(|input| {
            CoreCommand::Redact(RedactJson {
                input,
                options: RedactOptions {
                    keys: vec!["name".into()],
                    ..Default::default()
                },
            })
        }),
    ));
    v
}

#[test]
fn cli_output_equals_core_output_for_all_fixtures() {
    let ctx = AppContext::new();
    let mut checked = 0;
    for dir in ["valid", "invalid"] {
        for entry in std::fs::read_dir(fixtures().join(dir)).unwrap() {
            let path = entry.unwrap().path();
            let bytes = std::fs::read(&path).unwrap();
            for (args, build) in cases() {
                let core = jsonfmt_core::infrastructure::fs::decode_input(bytes.clone())
                    .and_then(|text| ctx.dispatch(build(text)));
                let out = Command::new(env!("CARGO_BIN_EXE_jsonfmt"))
                    .args(&args)
                    .arg(&path)
                    .env_remove("DISPLAY")
                    .output()
                    .unwrap();
                let code = out.status.code().unwrap();
                match core {
                    Ok(result) => {
                        let text = result.into_text().unwrap();
                        assert_eq!(code, 0, "{args:?} {}", path.display());
                        assert_eq!(
                            String::from_utf8(out.stdout).unwrap(),
                            with_trailing_newline(&text),
                            "{args:?} {}",
                            path.display()
                        );
                    }
                    Err(e) => {
                        assert_eq!(
                            code,
                            i32::from(e.category().exit_code()),
                            "{args:?} {}",
                            path.display()
                        );
                        assert!(out.stdout.is_empty());
                        let stderr = String::from_utf8(out.stderr).unwrap();
                        assert!(stderr.contains(&e.to_string()), "{stderr} vs {e}");
                    }
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 200, "{checked}");
}
