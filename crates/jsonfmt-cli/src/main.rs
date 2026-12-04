//! `jsonfmt`: the headless command-line interface.
//!
//! This binary never creates a window and links no GUI toolkit, so it runs in
//! CI containers, SSH sessions and other hosts without a display server. All
//! JSON work is delegated to `jsonfmt-core`, the same engine the desktop app uses.

mod args;
mod failure;
mod io;
mod run;
mod update;

use std::io::{BufWriter, IsTerminal, Write};
use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let cli = match args::Cli::try_parse() {
        Ok(cli) => cli,
        Err(e) => {
            // clap prints --help/--version to stdout (exit 0) and usage
            // errors to stderr (exit 2).
            let _ = e.print();
            return ExitCode::from(u8::try_from(e.exit_code()).unwrap_or(2));
        }
    };

    let ctx = jsonfmt_core::AppContext::new();
    let stdin = std::io::stdin();
    let stdin_is_terminal = stdin.is_terminal();
    let mut stdin = stdin.lock();
    let mut stdout = BufWriter::new(std::io::stdout().lock());
    let mut stderr = std::io::stderr().lock();
    let code = {
        let mut streams = io::Streams {
            stdin: &mut stdin,
            stdin_is_terminal,
            stdout: &mut stdout,
            stderr: &mut stderr,
        };
        run::run(cli, &ctx, &mut streams)
    };
    let _ = stdout.flush();
    ExitCode::from(code)
}
