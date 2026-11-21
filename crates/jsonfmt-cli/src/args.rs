//! Command-line contract (Tasks 1064, 1082). The full reference is docs/CLI.md.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use jsonfmt_core::{CsvFormulaPolicy, IndentStyle, OutputFormat};

pub const AFTER_HELP: &str = "\
Input is read from FILE, or from standard input when FILE is omitted or \"-\".
Results go to standard output unless -o/--output is given. Diagnostics are
written to standard error only, so stdout is always safe to pipe.

Examples:
  jsonfmt format data.json
  cat data.json | jsonfmt minify > data.min.json
  jsonfmt validate a.json b.json
  jsonfmt convert --to csv users.json -o users.csv

Exit status:
  0  success
  1  invalid input (syntax error, duplicate key, bad encoding, empty input)
  2  usage error (bad arguments or option values)
  3  I/O error (unreadable input, unwritable output, output exists)
  4  conversion error (valid JSON the target format cannot represent)
  5  limit exceeded (input larger than 64 MiB or nested deeper than 100)";

#[derive(Debug, Parser)]
#[command(
    name = "jsonfmt",
    version,
    about = "Format, minify, validate and convert JSON. Headless; never opens a window.",
    after_help = AFTER_HELP,
    propagate_version = true,
    arg_required_else_help = true,
    max_term_width = 100
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: CommandArgs,
}

#[derive(Debug, Subcommand)]
pub enum CommandArgs {
    /// Pretty-print JSON
    Format(FormatArgs),
    /// Remove all insignificant whitespace from JSON
    Minify(MinifyArgs),
    /// Check that each input is valid JSON (exit status 0 when all are valid)
    Validate(ValidateArgs),
    /// Convert JSON to XML, CSV or YAML
    Convert(ConvertArgs),
}

#[derive(Debug, Args)]
pub struct InputArg {
    /// Input file. Omit or use "-" to read standard input
    #[arg(value_name = "FILE")]
    pub input: Option<PathBuf>,
}

#[derive(Debug, Args)]
pub struct OutputArgs {
    /// Write the result to FILE instead of standard output ("-" means stdout)
    #[arg(short, long, value_name = "FILE")]
    pub output: Option<PathBuf>,
    /// Allow replacing an existing output file (the replacement is atomic)
    #[arg(short, long)]
    pub force: bool,
}

#[derive(Debug, Args)]
pub struct FormatArgs {
    #[command(flatten)]
    pub input: InputArg,
    #[command(flatten)]
    pub output: OutputArgs,
    /// Indentation: number of spaces (1-16) or "tab"
    #[arg(short, long, value_name = "N|tab", default_value = "2", value_parser = parse_indent)]
    pub indent: IndentStyle,
    /// Sort object keys recursively (default: keep input order)
    #[arg(short, long)]
    pub sort_keys: bool,
}

#[derive(Debug, Args)]
pub struct MinifyArgs {
    #[command(flatten)]
    pub input: InputArg,
    #[command(flatten)]
    pub output: OutputArgs,
    /// Sort object keys recursively (default: keep input order)
    #[arg(short, long)]
    pub sort_keys: bool,
}

#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// Files to validate. Omit or use "-" to read standard input
    #[arg(value_name = "FILE")]
    pub inputs: Vec<PathBuf>,
    /// Print nothing on success; only errors are reported
    #[arg(short, long)]
    pub quiet: bool,
}

#[derive(Debug, Args)]
pub struct ConvertArgs {
    /// Target format: xml, csv or yaml
    #[arg(short, long, value_name = "FORMAT", value_parser = parse_format)]
    pub to: OutputFormat,
    #[command(flatten)]
    pub input: InputArg,
    #[command(flatten)]
    pub output: OutputArgs,
    /// Indentation for XML/YAML: spaces (1-16) or "tab" [default: 2]
    #[arg(short, long, value_name = "N|tab", value_parser = parse_indent)]
    pub indent: Option<IndentStyle>,
    /// Sort object keys recursively (also orders CSV columns)
    #[arg(short, long)]
    pub sort_keys: bool,
    /// CSV only: how to treat cells starting with = + - @ tab or CR.
    /// "escape" prefixes them with ' (default), "reject" fails, "off" leaves them as-is
    #[arg(long, value_name = "POLICY", value_parser = parse_csv_formula)]
    pub csv_formula: Option<CsvFormulaPolicy>,
}

fn parse_indent(s: &str) -> Result<IndentStyle, String> {
    s.parse()
        .map_err(|e: jsonfmt_core::DomainError| e.to_string())
}

fn parse_format(s: &str) -> Result<OutputFormat, String> {
    s.parse()
        .map_err(|e: jsonfmt_core::DomainError| e.to_string())
}

fn parse_csv_formula(s: &str) -> Result<CsvFormulaPolicy, String> {
    s.parse()
        .map_err(|e: jsonfmt_core::DomainError| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn clap_definition_is_consistent() {
        Cli::command().debug_assert();
    }

    #[test]
    fn help_lists_every_core_format() {
        let mut cmd = Cli::command();
        let help = cmd
            .find_subcommand_mut("convert")
            .expect("convert subcommand")
            .render_help()
            .to_string();
        for target in jsonfmt_core::AppContext::new().supported_targets() {
            assert!(help.contains(target.as_str()), "help is missing {target}");
        }
    }

    #[test]
    fn exit_code_table_matches_core() {
        use jsonfmt_core::ErrorCategory::*;
        for (cat, line) in [
            (InvalidInput, "  1  invalid input"),
            (Usage, "  2  usage error"),
            (Io, "  3  I/O error"),
            (Conversion, "  4  conversion error"),
            (Limit, "  5  limit exceeded"),
        ] {
            assert!(AFTER_HELP.contains(line), "{line}");
            assert_eq!(
                line.trim_start().chars().next(),
                char::from_digit(cat.exit_code().into(), 10)
            );
        }
    }
}
