//! The tool registry: every tool the sidebar offers, in display order (SyntaxDesk shell,
//! ADR 0015). Each tool has its own workspace (toolbar, options, result panel) over the one
//! shared input and output: choosing a tool never changes the input, the output or a running
//! operation. Only tools the engine implements are listed; there are no placeholders for
//! future tools.

use jsonfmt_core::OutputFormat;

use crate::ui::icons::Icon;
use crate::worker::Operation;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Json,
    Converters,
    Generators,
}

impl Category {
    pub const ALL: [Category; 3] = [Self::Json, Self::Converters, Self::Generators];

    pub fn label(self) -> &'static str {
        match self {
            Self::Json => "JSON",
            Self::Converters => "Converters",
            Self::Generators => "Generators",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ToolId {
    #[default]
    Formatter,
    Minify,
    Validator,
    TreeViewer,
    JsonPath,
    Diff,
    ToXml,
    ToCsv,
    ToYaml,
    ToTypeScript,
    ToJsonSchema,
}

/// The action a tool is about; the toolbar emphasizes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Run(Operation),
    /// A conversion (the Convert menu) to this format.
    Convert(OutputFormat),
    /// A generator (the Generate menu) for this format.
    Generate(OutputFormat),
    Query,
    Compare,
    Tree,
}

impl Focus {
    /// The conversion target the tool stands for, if any.
    pub fn target(self) -> Option<OutputFormat> {
        match self {
            Self::Convert(f) | Self::Generate(f) => Some(f),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub struct Tool {
    pub id: ToolId,
    pub category: Category,
    pub name: &'static str,
    pub description: &'static str,
    pub icon: Icon,
    pub focus: Focus,
    /// Extra search words (lower case).
    pub keywords: &'static [&'static str],
}

pub const TOOLS: [Tool; 11] = [
    Tool {
        id: ToolId::Formatter,
        category: Category::Json,
        name: "JSON Formatter",
        description: "Format, indent and organize JSON data.",
        icon: Icon::Braces,
        focus: Focus::Run(Operation::Format),
        keywords: &["pretty", "beautify", "indent", "sort"],
    },
    Tool {
        id: ToolId::Minify,
        category: Category::Json,
        name: "JSON Minify",
        description: "Remove whitespace to make JSON compact.",
        icon: Icon::Minify,
        focus: Focus::Run(Operation::Minify),
        keywords: &["compact", "compress", "whitespace"],
    },
    Tool {
        id: ToolId::Validator,
        category: Category::Json,
        name: "JSON Validator",
        description: "Check JSON syntax and find the first error.",
        icon: Icon::ShieldCheck,
        focus: Focus::Run(Operation::Validate),
        keywords: &["check", "lint", "syntax", "error"],
    },
    Tool {
        id: ToolId::TreeViewer,
        category: Category::Json,
        name: "JSON Tree Viewer",
        description: "Explore JSON as an expandable, read-only tree.",
        icon: Icon::ListTree,
        focus: Focus::Tree,
        keywords: &["outline", "explore", "browse", "nodes"],
    },
    Tool {
        id: ToolId::JsonPath,
        category: Category::Json,
        name: "JSONPath Query",
        description: "Select values with RFC 9535 JSONPath queries.",
        icon: Icon::SearchCode,
        focus: Focus::Query,
        keywords: &["query", "select", "filter", "path", "rfc 9535"],
    },
    Tool {
        id: ToolId::Diff,
        category: Category::Json,
        name: "JSON Diff",
        description: "Compare two JSON documents structurally.",
        icon: Icon::GitCompare,
        focus: Focus::Compare,
        keywords: &["compare", "difference", "changes"],
    },
    Tool {
        id: ToolId::ToXml,
        category: Category::Converters,
        name: "JSON to XML",
        description: "Convert JSON to XML.",
        icon: Icon::CodeXml,
        focus: Focus::Convert(OutputFormat::Xml),
        keywords: &["convert", "xml"],
    },
    Tool {
        id: ToolId::ToCsv,
        category: Category::Converters,
        name: "JSON to CSV",
        description: "Convert JSON to CSV, with spreadsheet formula protection.",
        icon: Icon::Sheet,
        focus: Focus::Convert(OutputFormat::Csv),
        keywords: &["convert", "csv", "spreadsheet", "excel", "table"],
    },
    Tool {
        id: ToolId::ToYaml,
        category: Category::Converters,
        name: "JSON to YAML",
        description: "Convert JSON to YAML.",
        icon: Icon::FileText,
        focus: Focus::Convert(OutputFormat::Yaml),
        keywords: &["convert", "yaml", "yml"],
    },
    Tool {
        id: ToolId::ToTypeScript,
        category: Category::Generators,
        name: "JSON to TypeScript",
        description: "Generate TypeScript declarations from a JSON sample.",
        icon: Icon::FileCode,
        focus: Focus::Generate(OutputFormat::TypeScript),
        keywords: &["generate", "typescript", "ts", "types", "interface"],
    },
    Tool {
        id: ToolId::ToJsonSchema,
        category: Category::Generators,
        name: "JSON Schema",
        description: "Generate a JSON Schema (draft 2020-12) from a JSON sample.",
        icon: Icon::Layers,
        focus: Focus::Generate(OutputFormat::JsonSchema),
        keywords: &["generate", "schema", "draft 2020-12"],
    },
];

/// The settings a tool's workspace shows because they change its result (the same rules as the
/// CLI's option checks, Task 1082). Settings a tool does not show keep their values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    pub indent: bool,
    pub sort_keys: bool,
    /// Spreadsheet formula safety: JSON to CSV only.
    pub csv_formula: bool,
    /// Normalized paths with query results.
    pub show_paths: bool,
}

impl Tool {
    pub fn options(&self) -> Options {
        let none = Options::default();
        match self.focus {
            Focus::Run(Operation::Format) => Options {
                indent: true,
                sort_keys: true,
                ..none
            },
            Focus::Run(Operation::Minify) => Options {
                sort_keys: true,
                ..none
            },
            Focus::Run(_) | Focus::Tree => none,
            Focus::Query => Options {
                show_paths: true,
                ..none
            },
            // The JSON Patch rendering is indented.
            Focus::Compare => Options {
                indent: true,
                ..none
            },
            // CSV has no indentation; only CSV has formula cells.
            Focus::Convert(OutputFormat::Csv) => Options {
                sort_keys: true,
                csv_formula: true,
                ..none
            },
            Focus::Convert(_) | Focus::Generate(_) => Options {
                indent: true,
                sort_keys: true,
                ..none
            },
        }
    }
}

pub fn tool(id: ToolId) -> &'static Tool {
    TOOLS
        .iter()
        .find(|t| t.id == id)
        .expect("every ToolId is in TOOLS")
}

impl Tool {
    /// Whether the search text selects this tool: every word of the query must appear in the
    /// name, the category or a keyword (case-insensitive). An empty query matches everything.
    pub fn matches(&self, query: &str) -> bool {
        let name = self.name.to_lowercase();
        let category = self.category.label().to_lowercase();
        query.split_whitespace().all(|word| {
            let word = word.to_lowercase();
            name.contains(&word)
                || category.contains(&word)
                || self.keywords.iter().any(|k| k.contains(&word))
        })
    }
}

/// The tools matching `query`, in registry order.
pub fn search(query: &str) -> impl Iterator<Item = &'static Tool> {
    TOOLS.iter().filter(move |t| t.matches(query))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_tool_is_listed_once_with_a_name_icon_and_description() {
        let ids: HashSet<_> = TOOLS.iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), TOOLS.len());
        let names: HashSet<_> = TOOLS.iter().map(|t| t.name).collect();
        assert_eq!(names.len(), TOOLS.len());
        for t in &TOOLS {
            assert_eq!(tool(t.id).name, t.name);
            assert!(!t.description.is_empty() && t.description.ends_with('.'));
            assert!(t.keywords.iter().all(|k| *k == k.to_lowercase()));
        }
        assert_eq!(tool(ToolId::default()).name, "JSON Formatter");
    }

    #[test]
    fn categories_keep_the_approved_order_and_tools_are_grouped() {
        let order: Vec<Category> = TOOLS.iter().map(|t| t.category).collect();
        let mut sorted = order.clone();
        sorted.sort_by_key(|c| Category::ALL.iter().position(|x| x == c));
        assert_eq!(
            order, sorted,
            "tools of a category are adjacent, categories in order"
        );
        let labels: Vec<_> = Category::ALL.iter().map(|c| c.label()).collect();
        assert_eq!(labels, ["JSON", "Converters", "Generators"]);
    }

    /// Only implemented tools are offered: every conversion target the registry uses is one
    /// the engine supports, and every supported target has a tool.
    #[test]
    fn the_registry_matches_the_engine() {
        let supported = jsonfmt_core::AppContext::new().supported_targets();
        let targets: Vec<OutputFormat> = TOOLS.iter().filter_map(|t| t.focus.target()).collect();
        assert_eq!(targets.len(), supported.len());
        for t in &targets {
            assert!(supported.contains(t), "{t:?}");
        }
        for t in TOOLS.iter().filter(|t| t.category != Category::Json) {
            assert!(t.focus.target().is_some(), "{}", t.name);
        }
    }

    #[test]
    fn search_matches_names_categories_and_keywords() {
        let names = |q: &str| search(q).map(|t| t.name).collect::<Vec<_>>();
        assert_eq!(names("").len(), TOOLS.len());
        assert_eq!(names("   ").len(), TOOLS.len());
        assert_eq!(names("yaml"), ["JSON to YAML"]);
        assert_eq!(names("YAML"), ["JSON to YAML"], "case-insensitive");
        assert_eq!(names("pretty"), ["JSON Formatter"], "keyword");
        assert_eq!(names("compare"), ["JSON Diff"]);
        assert_eq!(names("generators"), ["JSON to TypeScript", "JSON Schema"]);
        assert_eq!(
            names("json schema"),
            ["JSON Schema"],
            "all words must match"
        );
        assert!(names("encoder").is_empty(), "no unsupported tools");
    }

    #[test]
    fn workspaces_show_only_options_that_change_the_result() {
        let o = |id| tool(id).options();
        // Spreadsheet formula safety belongs to JSON to CSV alone.
        for t in &TOOLS {
            assert_eq!(t.options().csv_formula, t.id == ToolId::ToCsv, "{}", t.name);
        }
        // CSV has no indentation (the CLI rejects --indent with --to csv).
        assert!(!o(ToolId::ToCsv).indent);
        assert!(o(ToolId::ToCsv).sort_keys);
        for id in [
            ToolId::Formatter,
            ToolId::ToXml,
            ToolId::ToYaml,
            ToolId::ToTypeScript,
            ToolId::ToJsonSchema,
        ] {
            assert!(o(id).indent && o(id).sort_keys, "{id:?}");
        }
        assert_eq!(
            o(ToolId::Minify),
            Options {
                sort_keys: true,
                ..Options::default()
            }
        );
        assert_eq!(o(ToolId::Validator), Options::default());
        assert_eq!(o(ToolId::TreeViewer), Options::default());
        assert!(o(ToolId::JsonPath).show_paths);
        assert!(o(ToolId::Diff).indent, "the JSON Patch is indented");
        assert!(
            TOOLS
                .iter()
                .all(|t| t.options().show_paths == (t.id == ToolId::JsonPath))
        );
    }
}
