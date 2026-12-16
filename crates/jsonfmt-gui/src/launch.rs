//! Command-line arguments of the desktop app (Task 1041): `jsonfmt-gui [FILE]`,
//! `--help`, `--version`. The GUI never runs headless operations; CLI
//! subcommands are refused with a pointer to the `jsonfmt` CLI.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::shortcuts;

/// Every `jsonfmt` subcommand. The GUI refuses them all with the same
/// message instead of treating the name as a file to open (unless a file of
/// that name really exists). Kept in sync with the CLI by a test.
const CLI_SUBCOMMANDS: [&str; 10] = [
    "format", "minify", "validate", "convert", "query", "diff", "repair", "patch", "redact",
    "update",
];

/// What `main` should do with the process arguments.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Launch {
    /// Open the window, optionally with a file.
    Window { file: Option<PathBuf> },
    /// Print `text` (stdout when `code == 0`, stderr otherwise) and exit.
    PrintAndExit { text: String, code: i32 },
}

pub(crate) fn parse_args(args: impl IntoIterator<Item = OsString>) -> Launch {
    let args: Vec<OsString> = args.into_iter().collect();
    let shortcuts: String = shortcuts::TABLE
        .iter()
        .map(|(keys, action)| format!("\n  {keys:<18} {action}"))
        .collect();
    let usage = format!(
        "SyntaxDesk {} (desktop app)\n\nUsage: jsonfmt-gui [FILE]\n\n\
         Opens the desktop window, optionally with FILE loaded.\n\
         For scripting and pipelines use the headless `jsonfmt` command (see `jsonfmt --help`).\n\n\
         Keyboard shortcuts:{shortcuts}",
        env!("CARGO_PKG_VERSION")
    );
    match args.as_slice() {
        [] => Launch::Window { file: None },
        [flag] if flag == "--help" || flag == "-h" => Launch::PrintAndExit {
            text: usage,
            code: 0,
        },
        [flag] if flag == "--version" || flag == "-V" => Launch::PrintAndExit {
            text: format!("jsonfmt-gui {}", env!("CARGO_PKG_VERSION")),
            code: 0,
        },
        [first, ..]
            if CLI_SUBCOMMANDS.iter().any(|c| first == *c) && !PathBuf::from(first).exists() =>
        {
            let name = first.to_string_lossy();
            let mut text = format!(
                "jsonfmt-gui is the desktop app and does not run '{name}'. Use the headless CLI instead:\n  jsonfmt {name} ..."
            );
            if name == "update" {
                text.push_str("\nIn the desktop app, use Help → Check for updates…");
            }
            Launch::PrintAndExit { text, code: 2 }
        }
        [file] if !file.to_string_lossy().starts_with('-') || PathBuf::from(file).exists() => {
            Launch::Window {
                file: Some(PathBuf::from(file)),
            }
        }
        _ => Launch::PrintAndExit {
            text: format!("error: unexpected arguments\n\n{usage}"),
            code: 2,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Launch {
        parse_args(list.iter().map(OsString::from))
    }

    #[test]
    fn gui_arguments() {
        assert_eq!(args(&[]), Launch::Window { file: None });
        assert_eq!(
            args(&["data.json"]),
            Launch::Window {
                file: Some("data.json".into())
            }
        );
        // `--version` keeps the program name: install scripts and release checks compare it.
        assert_eq!(
            args(&["--version"]),
            Launch::PrintAndExit {
                text: format!("jsonfmt-gui {}", env!("CARGO_PKG_VERSION")),
                code: 0
            }
        );
        match args(&["--help"]) {
            Launch::PrintAndExit { code: 0, text } => assert!(
                text.starts_with(&format!(
                    "SyntaxDesk {} (desktop app)",
                    env!("CARGO_PKG_VERSION")
                )),
                "{text}"
            ),
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            args(&["a.json", "b.json"]),
            Launch::PrintAndExit { code: 2, .. }
        ));
        assert!(matches!(
            args(&["--bogus"]),
            Launch::PrintAndExit { code: 2, .. }
        ));
    }

    #[test]
    fn gui_never_silently_runs_cli_commands() {
        match args(&["format", "x.json"]) {
            Launch::PrintAndExit { code: 2, text } => assert!(text.contains("jsonfmt format")),
            other => panic!("{other:?}"),
        }
    }

    /// Regression: `query`, `diff` (v0.2.0) were missing from the list, so
    /// `jsonfmt-gui diff` opened a window trying to load a file named "diff",
    /// and `jsonfmt-gui query $ x.json` got only a generic usage error.
    #[test]
    fn every_cli_subcommand_is_refused_the_same_way() {
        for cmd in CLI_SUBCOMMANDS {
            for extra in [&[][..], &["x.json"][..], &["$.a", "x.json"][..]] {
                let mut list = vec![cmd];
                list.extend_from_slice(extra);
                match args(&list) {
                    Launch::PrintAndExit { code: 2, text } => {
                        assert!(
                            text.starts_with(&format!(
                                "jsonfmt-gui is the desktop app and does not run '{cmd}'"
                            )),
                            "{list:?}: {text}"
                        );
                        assert!(text.contains(&format!("jsonfmt {cmd} ...")));
                    }
                    other => panic!("{list:?} gave {other:?}"),
                }
            }
        }
        match args(&["update"]) {
            Launch::PrintAndExit { text, .. } => assert!(text.contains("Help → Check for updates")),
            other => panic!("{other:?}"),
        }
        // Ordinary file names, even ones that start like a command, still open.
        for file in ["diff.json", "query-results.json", "formats/a.json"] {
            assert_eq!(
                args(&[file]),
                Launch::Window {
                    file: Some(file.into())
                }
            );
        }
    }

    /// The list must match the CLI's subcommands exactly.
    #[test]
    fn subcommand_list_matches_the_cli() {
        let cli = include_str!("../../jsonfmt-cli/src/args.rs");
        let body = cli
            .split("pub enum CommandArgs {")
            .nth(1)
            .and_then(|rest| rest.split("\n}").next())
            .expect("CommandArgs enum in jsonfmt-cli/src/args.rs");
        let mut from_cli: Vec<String> = body
            .lines()
            .map(str::trim)
            .filter(|l| l.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
            .filter_map(|l| l.split('(').next())
            .map(str::to_ascii_lowercase)
            .collect();
        from_cli.sort();
        let mut ours: Vec<String> = CLI_SUBCOMMANDS.iter().map(|s| s.to_string()).collect();
        ours.sort();
        assert_eq!(ours, from_cli);
    }
}
