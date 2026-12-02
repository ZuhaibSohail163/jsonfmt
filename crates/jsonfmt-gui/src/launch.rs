//! Command-line arguments of the desktop app (Task 1041): `jsonfmt-gui [FILE]`,
//! `--help`, `--version`. The GUI never runs headless operations; CLI
//! subcommands are refused with a pointer to the `jsonfmt` CLI.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::shortcuts;

const CLI_SUBCOMMANDS: [&str; 4] = ["format", "minify", "validate", "convert"];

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
        "JSON Formatter {} (desktop)\n\nUsage: jsonfmt-gui [FILE]\n\n\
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
            Launch::PrintAndExit {
                text: format!(
                    "jsonfmt-gui is the desktop app and does not run '{}'. Use the headless CLI instead:\n  jsonfmt {} ...",
                    first.to_string_lossy(),
                    first.to_string_lossy()
                ),
                code: 2,
            }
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
        assert!(matches!(
            args(&["--version"]),
            Launch::PrintAndExit { code: 0, .. }
        ));
        assert!(matches!(
            args(&["--help"]),
            Launch::PrintAndExit { code: 0, .. }
        ));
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
}
