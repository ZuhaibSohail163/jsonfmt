//! Command-line contract (Tasks 1064, 1082). The full reference is docs/CLI.md.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use jsonfmt_core::{
    CsvDelimiter, CsvFormulaPolicy, DiffFormat, IndentStyle, InputFormat, JsonPathQuery,
    OutputFormat,
};

pub const AFTER_HELP: &str = "\
Input is read from FILE, or from standard input when FILE is omitted or \"-\".
Results go to standard output unless -o/--output is given. Diagnostics are
written to standard error only, so stdout is always safe to pipe.

Examples:
  jsonfmt format data.json
  cat data.json | jsonfmt minify > data.min.json
  jsonfmt validate a.json b.json
  jsonfmt convert --to csv users.json -o users.csv
  jsonfmt convert --to typescript sample.json -o types.ts
  jsonfmt convert --from csv --to json --csv-types users.csv
  jsonfmt validate --jsonl events.jsonl
  jsonfmt repair almost.json -o fixed.json
  jsonfmt patch doc.json changes.patch.json
  jsonfmt redact --key password --path '$.users[*].email' dump.json
  jsonfmt query '$.items[*].id' data.json
  jsonfmt diff old.json new.json
  jsonfmt update --check

Exit status:
  0  success
  1  invalid input (syntax error, duplicate key, bad encoding, empty input)
  2  usage error (bad arguments or option values)
  3  I/O error (unreadable input, unwritable output, output exists,
     or an update check that could not reach or read the release list)
  4  conversion error (valid JSON the target format cannot represent)
  5  limit exceeded (input larger than 64 MiB or nested deeper than 100)
  6  documents differ (diff) or repairs are needed (repair --check);
     not an error";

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
    /// Convert JSON to XML, CSV, YAML or JSON Lines, generate types from it (TypeScript, JSON
    /// Schema, C#, Python, Rust), or read JSON Lines, CSV or YAML as JSON
    Convert(ConvertArgs),
    /// Select values with a JSONPath query (RFC 9535); prints a JSON array of matches
    Query(QueryArgs),
    /// Compare two JSON documents structurally (exit status 6 when they differ)
    Diff(DiffArgs),
    /// Fix trailing commas, comments, single quotes and unquoted keys; prints strict JSON
    Repair(RepairArgs),
    /// Apply a JSON Patch (RFC 6902) or, with --merge, a JSON Merge Patch (RFC 7396)
    Patch(PatchArgs),
    /// Replace the values of sensitive keys or JSONPath matches; prints only a count to stderr
    Redact(RedactArgs),
    /// Check GitHub for a newer release and show how to update (never installs anything)
    Update(UpdateArgs),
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
    /// The input is JSON Lines: minify each line (record) on its own
    #[arg(long)]
    pub jsonl: bool,
}

#[derive(Debug, Args)]
pub struct ValidateArgs {
    /// Files to validate. Omit or use "-" to read standard input
    #[arg(value_name = "FILE")]
    pub inputs: Vec<PathBuf>,
    /// Print nothing on success; only errors are reported
    #[arg(short, long)]
    pub quiet: bool,
    /// The inputs are JSON Lines: every line must be a JSON value
    #[arg(long)]
    pub jsonl: bool,
}

#[derive(Debug, Args)]
pub struct ConvertArgs {
    /// Target format: json, xml, csv, yaml, jsonl, typescript (ts), json-schema (schema),
    /// csharp (cs), python (py) or rust (rs)
    #[arg(short, long, value_name = "FORMAT", value_parser = parse_target)]
    pub to: ConvertTarget,
    /// Input format: json (default), jsonl, csv or yaml. Input that is not JSON can only be
    /// converted --to json
    #[arg(long, value_name = "FORMAT", value_parser = parse_source)]
    pub from: Option<InputFormat>,
    #[command(flatten)]
    pub input: InputArg,
    #[command(flatten)]
    pub output: OutputArgs,
    /// Indentation for XML, YAML, TypeScript and JSON Schema: spaces (1-16) or "tab" [default: 2]
    #[arg(short, long, value_name = "N|tab", value_parser = parse_indent)]
    pub indent: Option<IndentStyle>,
    /// Sort object keys recursively (also orders CSV columns)
    #[arg(short, long)]
    pub sort_keys: bool,
    /// CSV only: how to treat cells starting with = + - @ tab or CR.
    /// "escape" prefixes them with ' (default), "reject" fails, "off" leaves them as-is
    #[arg(long, value_name = "POLICY", value_parser = parse_csv_formula)]
    pub csv_formula: Option<CsvFormulaPolicy>,
    /// --from csv only: whether the first row names the columns [default: true]. With
    /// --csv-header false, columns are named column1, column2, ...
    #[arg(long, value_name = "true|false", num_args = 0..=1, default_missing_value = "true")]
    pub csv_header: Option<bool>,
    /// --from csv only: turn cells that are exactly a JSON number, true, false or empty into
    /// numbers, booleans and null (default: every cell is a string)
    #[arg(long)]
    pub csv_types: bool,
    /// --from csv only: field delimiter: comma (default), semicolon or tab
    #[arg(long, value_name = "DELIMITER", value_parser = parse_csv_delimiter)]
    pub csv_delimiter: Option<CsvDelimiter>,
}

/// The `--to` value: JSON itself or one of the core's output formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvertTarget {
    /// Pretty-printed JSON (the result of reading --from FORMAT).
    Json,
    /// A conversion or generation target.
    Format(OutputFormat),
}

#[derive(Debug, Args)]
pub struct QueryArgs {
    // Help text as an attribute: in a doc comment rustdoc would read the
    // brackets of the example as an intra-doc link.
    #[arg(
        value_name = "QUERY",
        help = "JSONPath query (RFC 9535), e.g. '$.store.book[?@.price < 10].title'. \
                Quote it in single quotes so the shell leaves $ and brackets alone"
    )]
    pub query: String,
    #[command(flatten)]
    pub input: InputArg,
    #[command(flatten)]
    pub output: OutputArgs,
    /// Indentation of the result: number of spaces (1-16) or "tab"
    #[arg(short, long, value_name = "N|tab", default_value = "2", value_parser = parse_indent)]
    pub indent: IndentStyle,
    /// Sort object keys inside matched values
    #[arg(short, long)]
    pub sort_keys: bool,
    /// Print {"path": …, "value": …} objects; paths are RFC 9535 normalized paths
    #[arg(short, long)]
    pub paths: bool,
}

#[derive(Debug, Args)]
pub struct DiffArgs {
    /// The original document ("-" reads standard input)
    #[arg(value_name = "LEFT")]
    pub left: PathBuf,
    /// The document to compare it with ("-" reads standard input)
    #[arg(value_name = "RIGHT")]
    pub right: PathBuf,
    #[command(flatten)]
    pub output: OutputArgs,
    /// Output: "text" (one line per difference) or "json-patch" (RFC 6902)
    #[arg(long, value_name = "FORMAT", default_value = "text", value_parser = parse_diff_format)]
    pub format: DiffFormat,
    /// Indentation of json-patch output: spaces (1-16) or "tab" [default: 2]
    #[arg(short, long, value_name = "N|tab", value_parser = parse_indent)]
    pub indent: Option<IndentStyle>,
}

/// `jsonfmt repair` (Task 1129).
#[derive(Debug, Args)]
pub struct RepairArgs {
    #[command(flatten)]
    pub input: InputArg,
    #[command(flatten)]
    pub output: OutputArgs,
    /// Only report what would be repaired: no output, exit status 0 when the
    /// input is already valid JSON and 6 when it needs repairs
    #[arg(long, conflicts_with_all = ["output", "force"])]
    pub check: bool,
}

/// `jsonfmt patch` (Task 1130).
#[derive(Debug, Args)]
pub struct PatchArgs {
    /// The document to patch ("-" reads standard input)
    #[arg(value_name = "DOC")]
    pub document: PathBuf,
    /// The patch ("-" reads standard input): a JSON Patch array of operations,
    /// or a JSON Merge Patch with --merge
    #[arg(value_name = "PATCH")]
    pub patch: PathBuf,
    #[command(flatten)]
    pub output: OutputArgs,
    /// PATCH is a JSON Merge Patch (RFC 7396): a partial document where null removes a member
    #[arg(short, long)]
    pub merge: bool,
    /// Indentation of the result: number of spaces (1-16) or "tab"
    #[arg(short, long, value_name = "N|tab", default_value = "2", value_parser = parse_indent)]
    pub indent: IndentStyle,
    /// Sort object keys recursively in the result
    #[arg(short, long)]
    pub sort_keys: bool,
}

/// `jsonfmt redact` (Task 1131).
#[derive(Debug, Args)]
pub struct RedactArgs {
    #[command(flatten)]
    pub input: InputArg,
    #[command(flatten)]
    pub output: OutputArgs,
    /// Redact the value of every member with this name, at any depth (repeatable)
    #[arg(short, long = "key", value_name = "NAME")]
    pub keys: Vec<String>,
    /// Redact every value this JSONPath query (RFC 9535) selects (repeatable)
    #[arg(short, long = "path", value_name = "QUERY", value_parser = parse_query)]
    pub paths: Vec<JsonPathQuery>,
    /// The string that replaces each redacted value
    #[arg(short, long, value_name = "TEXT", default_value = jsonfmt_core::DEFAULT_REPLACEMENT)]
    pub replacement: String,
    /// Match --key names exactly (default: ignore letter case)
    #[arg(short, long)]
    pub case_sensitive: bool,
    /// Indentation of the result: number of spaces (1-16) or "tab"
    #[arg(short, long, value_name = "N|tab", default_value = "2", value_parser = parse_indent)]
    pub indent: IndentStyle,
    /// Sort object keys recursively in the result
    #[arg(short, long)]
    pub sort_keys: bool,
    /// Do not print the number of redacted values to standard error
    #[arg(short, long)]
    pub quiet: bool,
}

/// `jsonfmt update`: the only command that uses the network (docs/CLI.md).
#[derive(Debug, Args)]
pub struct UpdateArgs {
    /// Only report whether a newer version exists (no release notes or steps)
    #[arg(long)]
    pub check: bool,
    /// Also offer pre-releases (release candidates)
    #[arg(long)]
    pub pre: bool,
    /// Print the result as JSON for scripts
    #[arg(long)]
    pub json: bool,
}

fn parse_diff_format(s: &str) -> Result<DiffFormat, String> {
    match s.trim().to_ascii_lowercase().as_str() {
        "text" => Ok(DiffFormat::Text),
        "json-patch" | "json" | "patch" => Ok(DiffFormat::JsonPatch),
        _ => Err(format!(
            "unknown diff format \"{s}\" (expected text or json-patch)"
        )),
    }
}

fn parse_indent(s: &str) -> Result<IndentStyle, String> {
    s.parse()
        .map_err(|e: jsonfmt_core::DomainError| e.to_string())
}

fn parse_target(s: &str) -> Result<ConvertTarget, String> {
    if s.trim().eq_ignore_ascii_case("json") {
        return Ok(ConvertTarget::Json);
    }
    s.parse()
        .map(ConvertTarget::Format)
        .map_err(|e: jsonfmt_core::DomainError| e.to_string())
}

fn parse_source(s: &str) -> Result<InputFormat, String> {
    s.parse()
        .map_err(|e: jsonfmt_core::DomainError| e.to_string())
}

fn parse_csv_delimiter(s: &str) -> Result<CsvDelimiter, String> {
    s.parse()
        .map_err(|e: jsonfmt_core::DomainError| e.to_string())
}

fn parse_query(s: &str) -> Result<JsonPathQuery, String> {
    JsonPathQuery::parse(s).map_err(|e| e.to_string())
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
        for source in jsonfmt_core::AppContext::new().supported_sources() {
            assert!(help.contains(source.as_str()), "help is missing {source}");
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
