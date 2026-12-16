//! The workspace of the selected tool: header, the tool's own toolbar, the resizable input and
//! result panels and, for the JSON Formatter, the JSONPath bar (UI2, docs/GUI.md "Layout").
//!
//! Every tool works on the one shared input and output (ADR 0015): a workspace only decides
//! which actions and options are shown and how the right-hand panel presents the result.

use iced::widget::{
    Row, Space, button, checkbox, column, container, pane_grid, pick_list, row, rule, scrollable,
    space, text, text_editor, text_input,
};
use iced::{Alignment, Element, Length};
use jsonfmt_core::domain::TokenKind;
use jsonfmt_core::{
    CsvDelimiter, CsvFormulaPolicy, IndentStyle, InputFormat, OutputFormat, PatchKind, ValueKind,
    human_bytes,
};

use super::chrome::with_menu;
use super::{EDITOR_WRAPPING, MOD, editor_binding, tip};
use crate::app::{
    Activity, App, DiffView, Find, INDENTS, MenuId, Message, Panel, RightPane, ToolbarFit,
    ValidationOutcome,
};
use crate::highlight::{self, Highlight, Highlighter, Language};
use crate::theme::{fonts, metrics, styles};
use crate::tools::{Focus, Tool, ToolId};
use crate::tree::{self, ROW_HEIGHT, Row as TreeRow, RowKind, TreeView};
use crate::ui::icons::{Icon, glyph, icon_button};
use crate::worker::Operation;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndentLabel(pub IndentStyle);

impl std::fmt::Display for IndentLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            IndentStyle::Spaces(1) => f.write_str("1 space"),
            IndentStyle::Spaces(n) => write!(f, "{n} spaces"),
            IndentStyle::Tab => f.write_str("Tab"),
        }
    }
}

/// An entry of the indentation picker: a preset, or "Custom…" which reveals the 1–16 picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndentChoice {
    Preset(IndentStyle),
    Custom,
}

impl IndentChoice {
    pub const ALL: [Self; 5] = [
        Self::Preset(INDENTS[0]),
        Self::Preset(INDENTS[1]),
        Self::Preset(INDENTS[2]),
        Self::Preset(INDENTS[3]),
        Self::Custom,
    ];
}

impl std::fmt::Display for IndentChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Preset(i) => IndentLabel(*i).fmt(f),
            Self::Custom => f.write_str("Custom…"),
        }
    }
}

/// A width in the custom picker, shown as "N spaces".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpacesLabel(pub u8);

impl std::fmt::Display for SpacesLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        IndentLabel(IndentStyle::Spaces(self.0)).fmt(f)
    }
}

/// Every space width the core accepts (`1..=IndentStyle::MAX_SPACES`).
pub fn custom_widths() -> Vec<SpacesLabel> {
    (1..=IndentStyle::MAX_SPACES).map(SpacesLabel).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FormulaLabel(pub CsvFormulaPolicy);

impl std::fmt::Display for FormulaLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            CsvFormulaPolicy::Escape => "CSV formulas: escape",
            CsvFormulaPolicy::Reject => "CSV formulas: reject",
            CsvFormulaPolicy::Off => "CSV formulas: off (unsafe)",
        })
    }
}

const NEEDS_INPUT: &str = "Type, paste or open JSON to enable";

pub fn workspace(app: &App) -> Element<'_, Message> {
    let compact = app.shell.compact();
    let (gap, pad) = if compact {
        (metrics::SPACE_S, metrics::SPACE_S)
    } else {
        (metrics::SPACE_M, metrics::SPACE_L)
    };
    let mut body = column![header(app), toolbar(app), panels(app)].spacing(gap);
    // UI2 keeps the JSONPath bar under the Formatter's panels. The JSONPath tool has the same
    // controls as its toolbar; no other tool runs queries.
    if app.shell.tool == ToolId::Formatter {
        body = body.push(
            container(query_controls(app))
                .padding([8, 12])
                .style(styles::panel),
        );
    }
    body = body.push(super::status::status_bar(app));
    container(body)
        .padding(pad)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

pub fn header(app: &App) -> Element<'_, Message> {
    let tool = app.tool();
    if app.shell.compact() {
        return row![
            container(glyph(tool.icon, metrics::ICON))
                .center_x(28)
                .center_y(28)
                .style(styles::header_icon),
            text(tool.name).size(16).font(fonts::UI_SEMIBOLD),
            text(tool.description)
                .size(metrics::TEXT_SMALL)
                .style(styles::text_muted),
        ]
        .spacing(metrics::SPACE_S)
        .align_y(Alignment::Center)
        .into();
    }
    row![
        container(glyph(tool.icon, metrics::ICON_LARGE))
            .center_x(44)
            .center_y(44)
            .style(styles::header_icon),
        column![
            text(tool.name)
                .size(metrics::TEXT_TITLE)
                .font(fonts::UI_SEMIBOLD),
            text(tool.description)
                .size(metrics::TEXT_BODY)
                .style(styles::text_muted),
        ]
        .spacing(2),
    ]
    .spacing(metrics::SPACE_M)
    .align_y(Alignment::Center)
    .into()
}

type ButtonStyle = fn(&iced::Theme, button::Status) -> button::Style;

fn emphasis(on: bool) -> ButtonStyle {
    if on {
        styles::button_primary
    } else {
        styles::button_secondary
    }
}

/// A toolbar button: optional icon, label, optional drop-down chevron.
fn tool_button<'a>(
    icon: Option<Icon>,
    label: impl iced::widget::text::IntoFragment<'a>,
    chevron: bool,
    style: ButtonStyle,
    message: Option<Message>,
) -> button::Button<'a, Message> {
    let mut content = row![].spacing(6).align_y(Alignment::Center);
    if let Some(icon) = icon {
        content = content.push(glyph(icon, metrics::ICON));
    }
    content = content.push(text(label).size(metrics::TEXT_BODY));
    if chevron {
        content = content.push(glyph(Icon::ChevronDown, metrics::ICON));
    }
    button(container(content).center_y(Length::Fill))
        .height(metrics::CONTROL_HEIGHT)
        .padding([0, 12])
        .style(style)
        .on_press_maybe(message)
}

/// Idle and there is input to work on.
fn can_run(app: &App) -> bool {
    app.running.is_none() && !app.loading_file && !app.input_is_empty()
}

/// A tooltip that says why a disabled action is disabled.
fn hint(app: &App, what: impl Into<String>) -> String {
    if can_run(app) {
        what.into()
    } else {
        NEEDS_INPUT.to_string()
    }
}

fn op_button<'a>(
    app: &'a App,
    icon: Icon,
    operation: Operation,
    keys: &str,
    what: &str,
    primary: bool,
) -> Element<'a, Message> {
    tip(
        tool_button(
            Some(icon),
            operation.label(),
            false,
            emphasis(primary),
            can_run(app).then_some(Message::Run(operation)),
        ),
        hint(app, format!("{what} ({MOD}+Shift+{keys})")),
    )
}

fn menu_button<'a>(app: &'a App, id: MenuId, what: &str) -> Element<'a, Message> {
    let control = tool_button(
        (id == MenuId::More).then_some(Icon::More),
        id.label(),
        true,
        styles::button_secondary,
        can_run(app).then_some(Message::ToggleMenu(id)),
    );
    tip(with_menu(app, id, control.into()), hint(app, what))
}

fn separator<'a>() -> Element<'a, Message> {
    container(rule::vertical(1).style(styles::separator))
        .height(24)
        .into()
}

/// The indentation control shared by the toolbars and Settings: the presets and "Custom…" and,
/// while Custom is chosen, a second picker with every width from 1 to 16 spaces.
pub fn indent_control(app: &App) -> Element<'_, Message> {
    let choice = if app.custom_indent {
        IndentChoice::Custom
    } else {
        IndentChoice::Preset(app.settings.indent)
    };
    let presets = pick_list(IndentChoice::ALL, Some(choice), |c| match c {
        IndentChoice::Preset(i) => Message::IndentSelected(i),
        IndentChoice::Custom => Message::CustomIndentChosen,
    })
    .text_size(metrics::TEXT_BODY)
    .padding([6, 10])
    .style(styles::drop_down)
    .menu_style(styles::drop_down_menu);
    if !app.custom_indent {
        return presets.into();
    }
    let width = match app.settings.indent {
        IndentStyle::Spaces(n) => Some(SpacesLabel(n)),
        IndentStyle::Tab => None,
    };
    let custom = pick_list(custom_widths(), width, |w| {
        Message::CustomIndentSelected(w.0)
    })
    .placeholder("Spaces")
    .text_size(metrics::TEXT_BODY)
    .padding([6, 10])
    .style(styles::drop_down)
    .menu_style(styles::drop_down_menu);
    row![presets, tip(custom, "Spaces per level (1–16)".to_string())]
        .spacing(metrics::SPACE_XS)
        .align_y(Alignment::Center)
        .into()
}

/// The indentation control, with a visible label when there is room. `note` explains a
/// format-specific rule in the tooltip.
fn indent_picker<'a>(app: &'a App, label: Option<&'a str>, note: &str) -> Element<'a, Message> {
    let picker = indent_control(app);
    let control: Element<'a, Message> = match label {
        Some(label) => row![
            text(label)
                .size(metrics::TEXT_BODY)
                .style(styles::text_muted),
            picker
        ]
        .spacing(metrics::SPACE_S)
        .align_y(Alignment::Center)
        .into(),
        None => picker,
    };
    tip(control, format!("Indentation{note}"))
}

fn sort_keys(app: &App) -> Element<'_, Message> {
    checkbox(app.settings.sort_keys)
        .label("Sort keys")
        .text_size(metrics::TEXT_BODY)
        .style(styles::check_box)
        .on_toggle(Message::SortKeysToggled)
        .into()
}

fn csv_formula(app: &App) -> Element<'_, Message> {
    tip(
        pick_list(
            CsvFormulaPolicy::ALL.map(FormulaLabel),
            Some(FormulaLabel(app.settings.csv_formula)),
            |p| Message::CsvFormulaSelected(p.0),
        )
        .text_size(metrics::TEXT_BODY)
        .padding([6, 10])
        .style(styles::drop_down)
        .menu_style(styles::drop_down_menu),
        "Cells starting with = + - @ can run as formulas in spreadsheets: escape them (default), \
         reject the input, or leave them unchanged"
            .to_string(),
    )
}

/// The selected tool's actions and options. Each workspace has one primary action and shows
/// only the options that change its result (the same rules the CLI enforces, Task 1082).
pub fn toolbar(app: &App) -> Element<'_, Message> {
    let tool = app.tool();
    let controls: Vec<Element<'_, Message>> = match tool.id {
        ToolId::Formatter => formatter_toolbar(app),
        ToolId::Minify => vec![
            op_button(
                app,
                Icon::Minify,
                Operation::Minify,
                "M",
                "Remove all insignificant whitespace",
                true,
            ),
            separator(),
            sort_keys(app),
        ],
        ToolId::Validator => vec![op_button(
            app,
            Icon::ShieldCheck,
            Operation::Validate,
            "L",
            "Check the syntax of the input",
            true,
        )],
        ToolId::TreeViewer => tree_toolbar(app),
        ToolId::JsonPath => return query_controls(app),
        ToolId::Diff => diff_toolbar(app),
        ToolId::JsonLines => lines_toolbar(app),
        ToolId::Repair => repair_toolbar(app),
        ToolId::Patch => patch_toolbar(app),
        ToolId::Redact => redact_toolbar(app),
        ToolId::FromCsv | ToolId::FromYaml => import_toolbar(app, tool),
        ToolId::ToXml
        | ToolId::ToCsv
        | ToolId::ToYaml
        | ToolId::ToJsonLines
        | ToolId::ToTypeScript
        | ToolId::ToJsonSchema
        | ToolId::ToCSharp
        | ToolId::ToPython
        | ToolId::ToRust => target_toolbar(app, tool),
    };
    Row::with_children(controls)
        .spacing(metrics::SPACE_S)
        .align_y(Alignment::Center)
        .wrap()
        .vertical_spacing(metrics::SPACE_S)
        .into()
}

/// UI2: Format, Minify, Validate, Convert, Generate, Compare, Indentation, Sort keys. What does
/// not fit moves into "More" instead of wrapping onto a second row.
fn formatter_toolbar(app: &App) -> Vec<Element<'_, Message>> {
    let fit = app.shell.toolbar_fit();
    let mut v = vec![op_button(
        app,
        Icon::Format,
        Operation::Format,
        "F",
        "Pretty-print with the selected indentation",
        true,
    )];
    if fit != ToolbarFit::Minimal {
        v.push(op_button(
            app,
            Icon::Minify,
            Operation::Minify,
            "M",
            "Remove all insignificant whitespace",
            false,
        ));
        v.push(op_button(
            app,
            Icon::ShieldCheck,
            Operation::Validate,
            "L",
            "Check the syntax",
            false,
        ));
    }
    if fit == ToolbarFit::Full {
        v.push(menu_button(
            app,
            MenuId::Convert,
            "Convert to XML, CSV, YAML or JSON Lines",
        ));
        v.push(menu_button(
            app,
            MenuId::Generate,
            "Generate TypeScript, C#, Python or Rust types, or a JSON Schema",
        ));
        v.push(menu_button(
            app,
            MenuId::Compare,
            "Structural diff of the input against another document",
        ));
    } else {
        v.push(menu_button(
            app,
            MenuId::More,
            "More actions: conversions, generators and comparison",
        ));
    }
    v.push(separator());
    v.push(indent_picker(
        app,
        (fit == ToolbarFit::Full).then_some("Indentation:"),
        "",
    ));
    v.push(sort_keys(app));
    v
}

fn tree_toolbar(app: &App) -> Vec<Element<'_, Message>> {
    let (label, what) = match &app.tree {
        None => ("Build tree", "Show the input as a tree"),
        Some(_) if app.tree_is_stale() => (
            "Refresh tree",
            "The input changed: build the tree again from the current input",
        ),
        Some(_) => ("Refresh tree", "Build the tree again from the input"),
    };
    vec![
        tip(
            tool_button(
                Some(Icon::ListTree),
                label,
                false,
                styles::button_primary,
                can_run(app).then_some(Message::ShowTree),
            ),
            hint(app, what),
        ),
        tip(
            tool_button(
                Some(Icon::CollapseAll),
                "Collapse all",
                false,
                styles::button_secondary,
                app.tree.is_some().then_some(Message::TreeCollapseAll),
            ),
            if app.tree.is_some() {
                "Collapse every object and array".to_string()
            } else {
                "Build the tree first".to_string()
            },
        ),
    ]
}

fn diff_toolbar(app: &App) -> Vec<Element<'_, Message>> {
    vec![
        tip(
            tool_button(
                Some(Icon::FolderOpen),
                "Compare with file…",
                false,
                styles::button_primary,
                can_run(app).then_some(Message::CompareFileRequested),
            ),
            hint(app, "Compare the input (left) with a JSON file (right)"),
        ),
        tip(
            tool_button(
                Some(Icon::ClipboardPaste),
                "Compare with clipboard",
                false,
                styles::button_secondary,
                can_run(app).then_some(Message::CompareClipboardRequested),
            ),
            hint(
                app,
                "Compare the input (left) with the clipboard text (right)",
            ),
        ),
        separator(),
        indent_picker(
            app,
            Some("Patch indentation:"),
            " of the JSON Patch; applies to the next comparison",
        ),
    ]
}

/// A toolbar button without a keyboard shortcut; disabled while it cannot run.
fn action_button<'a>(
    app: &'a App,
    icon: Icon,
    label: &'a str,
    primary: bool,
    message: Message,
    what: &str,
) -> Element<'a, Message> {
    tip(
        tool_button(
            Some(icon),
            label,
            false,
            emphasis(primary),
            can_run(app).then_some(message),
        ),
        hint(app, what),
    )
}

/// JSON Lines (Task 1128): validate, minify each record, or read the records as one array.
fn lines_toolbar(app: &App) -> Vec<Element<'_, Message>> {
    vec![
        action_button(
            app,
            Icon::ShieldCheck,
            "Validate",
            true,
            Message::Run(Operation::ValidateLines),
            "Check that every line is a JSON value; errors give the line",
        ),
        action_button(
            app,
            Icon::Minify,
            "Minify",
            false,
            Message::Run(Operation::MinifyLines),
            "Write every record on one compact line",
        ),
        action_button(
            app,
            Icon::Braces,
            "To JSON array",
            false,
            Message::Run(Operation::Import(InputFormat::JsonLines)),
            "Read the records as one JSON array",
        ),
        separator(),
        indent_picker(app, Some("Indentation:"), " of the JSON array"),
        sort_keys(app),
    ]
}

/// JSON Repair (Task 1129): the repaired JSON goes to the output; only a deliberate action
/// replaces the input.
fn repair_toolbar(app: &App) -> Vec<Element<'_, Message>> {
    let ready = app.repaired_output().is_some() && app.running.is_none() && !app.loading_file;
    vec![
        action_button(
            app,
            Icon::Format,
            "Repair",
            true,
            Message::Run(Operation::Repair),
            "Fix trailing commas, comments, single quotes and unquoted keys; \
             the input stays unchanged",
        ),
        tip(
            tool_button(
                Some(Icon::FileJson),
                "Use as input",
                false,
                styles::button_secondary,
                ready.then_some(Message::UseOutputAsInput),
            ),
            if ready {
                "Replace the input with the repaired JSON".to_string()
            } else {
                "Repair the current input first".to_string()
            },
        ),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PatchLabel(pub PatchKind);

impl std::fmt::Display for PatchLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            PatchKind::Json => "JSON Patch (RFC 6902)",
            PatchKind::Merge => "Merge Patch (RFC 7396)",
        })
    }
}

/// JSON Patch (Task 1130): the patch is the second document, read like JSON Diff's.
fn patch_toolbar(app: &App) -> Vec<Element<'_, Message>> {
    vec![
        action_button(
            app,
            Icon::FolderOpen,
            "Apply patch file…",
            true,
            Message::PatchFileRequested,
            "Apply a patch file to the input; the result replaces the output",
        ),
        action_button(
            app,
            Icon::ClipboardPaste,
            "Apply from clipboard",
            false,
            Message::CompareClipboardRequested,
            "Apply the patch in the clipboard to the input",
        ),
        tip(
            pick_list(
                [PatchKind::Json, PatchKind::Merge].map(PatchLabel),
                Some(PatchLabel(app.settings.patch)),
                |p| Message::PatchKindSelected(p.0),
            )
            .text_size(metrics::TEXT_BODY)
            .padding([6, 10])
            .style(styles::drop_down)
            .menu_style(styles::drop_down_menu),
            "JSON Patch: an array of operations. Merge Patch: a partial document where null \
             removes a member"
                .to_string(),
        ),
        separator(),
        indent_picker(app, Some("Indentation:"), " of the result"),
        sort_keys(app),
    ]
}

/// A labelled text box of a tool's toolbar.
fn field<'a>(
    label: &'a str,
    placeholder: &'a str,
    value: &'a str,
    width: f32,
    on_input: fn(String) -> Message,
) -> Element<'a, Message> {
    row![
        text(label)
            .size(metrics::TEXT_BODY)
            .style(styles::text_muted),
        text_input(placeholder, value)
            .on_input(on_input)
            .on_submit(Message::RunRedact)
            .font(fonts::MONO)
            .size(metrics::TEXT_BODY)
            .padding([6, 10])
            .style(styles::text_field)
            .width(Length::Fixed(width)),
    ]
    .spacing(metrics::SPACE_S)
    .align_y(Alignment::Center)
    .into()
}

/// JSON Redact (Task 1131). The boxes are never saved.
fn redact_toolbar(app: &App) -> Vec<Element<'_, Message>> {
    vec![
        action_button(
            app,
            Icon::CircleX,
            "Redact",
            true,
            Message::RunRedact,
            "Replace the selected values; the output shows the redacted JSON",
        ),
        field(
            "Keys:",
            "password, token",
            &app.redact.keys,
            180.0,
            Message::RedactKeysChanged,
        ),
        field(
            "JSONPath:",
            "$.users[*].email",
            &app.redact.path,
            180.0,
            Message::RedactPathChanged,
        ),
        field(
            "Replace with:",
            "[REDACTED]",
            &app.redact.replacement,
            120.0,
            Message::RedactReplacementChanged,
        ),
        tip(
            checkbox(app.redact.case_sensitive)
                .label("Match case")
                .text_size(metrics::TEXT_BODY)
                .style(styles::check_box)
                .on_toggle(Message::RedactCaseToggled),
            "Keys match regardless of letter case unless this is on".to_string(),
        ),
        separator(),
        indent_picker(app, Some("Indentation:"), " of the result"),
        sort_keys(app),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DelimiterLabel(pub CsvDelimiter);

impl std::fmt::Display for DelimiterLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            CsvDelimiter::Comma => "Comma ,",
            CsvDelimiter::Semicolon => "Semicolon ;",
            CsvDelimiter::Tab => "Tab",
        })
    }
}

/// CSV to JSON and YAML to JSON (Tasks 1132, 1133).
fn import_toolbar<'a>(app: &'a App, tool: &'static Tool) -> Vec<Element<'a, Message>> {
    let Some(source) = tool.focus.source() else {
        return Vec::new();
    };
    let mut v = vec![tip(
        tool_button(
            Some(tool.icon),
            "Convert to JSON",
            false,
            styles::button_primary,
            can_run(app).then_some(Message::Run(Operation::Import(source))),
        ),
        hint(app, tool.description),
    )];
    if source == InputFormat::Csv {
        let csv = app.settings.csv;
        v.push(separator());
        v.push(tip(
            pick_list(
                CsvDelimiter::ALL.map(DelimiterLabel),
                Some(DelimiterLabel(csv.delimiter)),
                |d| Message::CsvDelimiterSelected(d.0),
            )
            .text_size(metrics::TEXT_BODY)
            .padding([6, 10])
            .style(styles::drop_down)
            .menu_style(styles::drop_down_menu),
            "Field delimiter".to_string(),
        ));
        v.push(tip(
            checkbox(!csv.no_header)
                .label("Header row")
                .text_size(metrics::TEXT_BODY)
                .style(styles::check_box)
                .on_toggle(Message::CsvHeaderToggled),
            "The first row names the columns; otherwise they are column1, column2, …".to_string(),
        ));
        v.push(tip(
            checkbox(csv.infer_types)
                .label("Detect types")
                .text_size(metrics::TEXT_BODY)
                .style(styles::check_box)
                .on_toggle(Message::CsvTypesToggled),
            "Turn numbers, true, false and empty cells into JSON numbers, booleans and null; \
             otherwise every cell is a string"
                .to_string(),
        ));
    }
    v.push(separator());
    v.push(indent_picker(app, Some("Indentation:"), ""));
    v.push(sort_keys(app));
    v
}

/// The main action of a converter or generator names what it produces.
pub fn target_action(tool: &Tool) -> Option<(OutputFormat, String)> {
    match tool.focus {
        Focus::Convert(f) => Some((f, format!("Convert to {}", f.display_name()))),
        Focus::Generate(f) => Some((f, format!("Generate {}", f.display_name()))),
        _ => None,
    }
}

fn target_toolbar<'a>(app: &'a App, tool: &'static Tool) -> Vec<Element<'a, Message>> {
    let Some((format, label)) = target_action(tool) else {
        return Vec::new();
    };
    let available = app.targets.contains(&format);
    let mut v = vec![tip(
        tool_button(
            Some(tool.icon),
            label,
            false,
            styles::button_primary,
            (available && can_run(app)).then_some(Message::ConvertTo(format)),
        ),
        hint(app, format!("{} ({MOD}+Shift+E)", tool.description)),
    )];
    v.push(separator());
    let options = tool.options();
    if options.indent {
        let note = if format == OutputFormat::Yaml {
            "; YAML cannot use tabs, so Tab uses 2 spaces"
        } else {
            ""
        };
        v.push(indent_picker(app, Some("Indentation:"), note));
    }
    if options.sort_keys {
        v.push(sort_keys(app));
    }
    if options.csv_formula {
        v.push(csv_formula(app));
    }
    v
}

pub fn panels(app: &App) -> Element<'_, Message> {
    pane_grid(app.shell.panes(), move |_, panel, _| {
        pane_grid::Content::new(match panel {
            Panel::Input => input_panel(app),
            Panel::Output => result_panel(app),
        })
    })
    .spacing(metrics::SPACE_M)
    .on_resize(10, |e| Message::PaneResized(e.split, e.ratio))
    .style(styles::split)
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// The right-hand (or lower) panel of the selected tool.
pub fn result_panel(app: &App) -> Element<'_, Message> {
    match app.shell.tool {
        ToolId::Formatter => output_panel(app, Tabs::TextTree),
        ToolId::Diff => output_panel(app, Tabs::Comparison),
        ToolId::Validator => validation_panel(app),
        ToolId::TreeViewer => tree_panel(app),
        _ => output_panel(app, Tabs::None),
    }
}

fn panel_title<'a>(icon: Icon, title: &'a str, detail: String) -> iced::widget::Row<'a, Message> {
    row![
        glyph(icon, metrics::ICON),
        text(title)
            .size(metrics::TEXT_BODY)
            .font(fonts::UI_SEMIBOLD),
        // One line, cut off at the panel's actions rather than running under them.
        container(
            text(detail)
                .size(metrics::TEXT_SMALL)
                .style(styles::text_muted)
                .wrapping(text::Wrapping::None),
        )
        .width(Length::Fill)
        .clip(true),
    ]
    .spacing(metrics::SPACE_S)
    .align_y(Alignment::Center)
}

fn panel_frame<'a>(
    header: impl Into<Element<'a, Message>>,
    body: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    container(
        column![
            container(header)
                .padding([2, 8])
                .height(40)
                .center_y(40)
                .style(styles::panel_header),
            rule::horizontal(1).style(styles::separator),
            body.into(),
        ]
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(styles::panel)
    .clip(true)
    .into()
}

fn banner<'a>(message: String) -> Element<'a, Message> {
    container(
        row![
            glyph(Icon::TriangleAlert, metrics::ICON).style(styles::icon_warning),
            text(message)
                .size(metrics::TEXT_SMALL)
                .style(styles::text_warning),
        ]
        .spacing(metrics::SPACE_S)
        .align_y(Alignment::Center),
    )
    .padding([6, 12])
    .into()
}

pub fn input_panel(app: &App) -> Element<'_, Message> {
    let idle = app.running.is_none() && !app.loading_file;
    let name = app
        .input_path
        .as_deref()
        .and_then(std::path::Path::file_name)
        .map_or_else(
            || "Untitled".to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
    let detail = if app.input_dirty {
        format!("{name} • unsaved")
    } else {
        name
    };
    let header = row![
        panel_title(Icon::FileJson, "Input", detail).width(Length::Fill),
        icon_button(
            Icon::FolderOpen,
            "Open a JSON file (Cmd/Ctrl+O)",
            idle.then_some(Message::OpenRequested)
        ),
        icon_button(
            Icon::ClipboardPaste,
            "Paste: replace the whole input with the clipboard text (Cmd/Ctrl+V in the editor inserts at the cursor)",
            idle.then_some(Message::PasteRequested)
        ),
        icon_button(
            Icon::FilePlus,
            "New: clear the input and output (Cmd/Ctrl+N)",
            idle.then_some(Message::NewRequested)
        ),
    ]
    .spacing(2)
    .align_y(Alignment::Center);

    let mut body = column![].height(Length::Fill);
    if let Some(find) = &app.find {
        body = body.push(find_bar(app, find));
    }
    if let Some(large) = &app.large_input {
        body = body.push(banner(format!(
            "Large file ({}): showing the first {} as a read-only preview. Operations use the whole file. Use New to start over.",
            human_bytes(large.text.len() as u64),
            human_bytes(crate::app::INPUT_PREVIEW_BYTES as u64)
        )));
    }
    body = body.push(
        text_editor(&app.input)
            .placeholder("Paste or type JSON here, or open a file…")
            .on_action(Message::InputAction)
            .key_binding(editor_binding(app.confirm.is_some()))
            .font(fonts::MONO)
            .size(metrics::TEXT_EDITOR)
            .padding(metrics::SPACE_M)
            .wrapping(EDITOR_WRAPPING)
            .height(Length::Fill)
            .style(styles::editor)
            .highlight_with::<Highlighter>(input_highlight(app), highlight::format),
    );
    panel_frame(header, body)
}

/// What the output holds: producing operation, kind, size, and whether it is out of date or
/// from another tool than the selected one.
pub fn output_detail(app: &App) -> String {
    let Some(o) = &app.output else {
        return String::new();
    };
    let mut s = format!(
        "{} · {} · {}",
        o.producer.label(),
        o.label,
        human_bytes(o.full.len() as u64)
    );
    if app.output_from_other_tool() {
        s = format!("Previous operation: {s}");
    }
    if app.output_is_stale() {
        s.push_str(" · out of date (input changed)");
    }
    s
}

/// The switch shown above the output text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tabs {
    None,
    /// "Text | Tree" (JSON Formatter, UI2).
    TextTree,
    /// "Differences | JSON Patch" (JSON Diff).
    Comparison,
}

fn tab<'a>(
    icon: Icon,
    label: &'a str,
    selected: bool,
    message: Option<Message>,
) -> Element<'a, Message> {
    button(
        row![
            glyph(icon, metrics::ICON),
            text(label).size(metrics::TEXT_BODY)
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding([4, 12])
    .style(styles::tab(selected))
    .on_press_maybe(message)
    .into()
}

fn tabs(app: &App, kind: Tabs) -> Option<Element<'_, Message>> {
    let row = match kind {
        Tabs::None => return None,
        // Always pressable: choosing the shown view again changes nothing, and a disabled
        // look would read as "unavailable".
        Tabs::TextTree => row![
            tab(
                Icon::TextView,
                "Text",
                app.right_pane == RightPane::Output,
                Some(Message::ShowPane(RightPane::Output))
            ),
            tab(
                Icon::ListTree,
                "Tree",
                app.right_pane == RightPane::Tree,
                Some(Message::ShowPane(RightPane::Tree))
            ),
        ],
        // Only a comparison has two renderings; before one exists the switch is disabled.
        Tabs::Comparison => {
            let available = app.comparison.is_some()
                && app
                    .output
                    .as_ref()
                    .is_some_and(|o| o.producer == Activity::Compare);
            let pick = |view: DiffView| available.then_some(Message::DiffViewSelected(view));
            row![
                tab(
                    Icon::FileDiff,
                    "Differences",
                    app.diff_view == DiffView::Differences,
                    pick(DiffView::Differences)
                ),
                tab(
                    Icon::FileJson,
                    "JSON Patch",
                    app.diff_view == DiffView::Patch,
                    pick(DiffView::Patch)
                ),
            ]
        }
    };
    Some(row.spacing(4).into())
}

/// What the empty output editor says, per tool.
fn placeholder(app: &App) -> String {
    let tool = app.tool();
    match tool.id {
        ToolId::Formatter => "Formatted JSON appears here.".into(),
        ToolId::Minify => "Minified JSON appears here.".into(),
        ToolId::JsonPath => "Matches appear here as a JSON array.".into(),
        ToolId::Diff => {
            "Compare the input with a file or the clipboard to see the differences.".into()
        }
        _ => match target_action(tool) {
            Some((format, _)) => format!("The {} appears here.", format.display_name()),
            None => "Results appear here.".into(),
        },
    }
}

pub fn output_panel(app: &App, kind: Tabs) -> Element<'_, Message> {
    let idle = app.running.is_none() && !app.loading_file;
    let has_output = app.output.is_some();
    let showing_tree =
        kind == Tabs::TextTree && app.right_pane == RightPane::Tree && app.tree.is_some();
    let mut actions = row![].spacing(2).align_y(Alignment::Center);
    if showing_tree {
        actions = actions.push(icon_button(
            Icon::CollapseAll,
            "Collapse all",
            Some(Message::TreeCollapseAll),
        ));
    }
    actions = actions
        .push(icon_button(
            Icon::Copy,
            if has_output {
                "Copy the full output (Cmd/Ctrl+Shift+C)"
            } else {
                "No output to copy yet"
            },
            has_output.then_some(Message::CopyOutput),
        ))
        .push(icon_button(
            Icon::Save,
            if has_output {
                "Save the output to a file (Cmd/Ctrl+S)"
            } else {
                "Run an operation to produce output first"
            },
            (idle && has_output).then_some(Message::SaveRequested),
        ));
    let detail = if showing_tree {
        tree_detail(app)
    } else {
        output_detail(app)
    };
    let title = if app.shell.tool == ToolId::JsonPath {
        "Results"
    } else {
        "Output"
    };
    let header = row![
        panel_title(Icon::FileCode, title, detail).width(Length::Fill),
        actions
    ]
    .spacing(metrics::SPACE_S)
    .align_y(Alignment::Center);

    let mut body = column![].height(Length::Fill);
    if let Some(tabs) = tabs(app, kind) {
        body = body
            .push(container(tabs).padding([4, 8]))
            .push(rule::horizontal(1).style(styles::separator));
    }
    if let (true, Some(tree)) = (showing_tree, &app.tree) {
        body = body.push(tree_list(tree));
        return panel_frame(header, body);
    }
    if app.output.as_ref().is_some_and(|o| o.truncated) {
        body = body.push(banner(
            "Preview only. Save or Copy uses the full output.".to_string(),
        ));
    }
    let language = app.output.as_ref().map_or(Language::Plain, |o| o.language);
    body = body.push(
        text_editor(&app.output_view)
            .placeholder(placeholder(app))
            .on_action(Message::OutputAction)
            .key_binding(editor_binding(app.confirm.is_some()))
            .font(fonts::MONO)
            .size(metrics::TEXT_EDITOR)
            .padding(metrics::SPACE_M)
            .wrapping(EDITOR_WRAPPING)
            .height(Length::Fill)
            .style(styles::editor)
            .highlight_with::<Highlighter>(highlight::Settings::from(language), highlight::format),
    );
    panel_frame(header, body)
}

/// A centered message in an otherwise empty panel.
fn notice<'a>(
    icon: Icon,
    icon_style: fn(&iced::Theme) -> iced::widget::text::Style,
    title: String,
    title_style: fn(&iced::Theme) -> iced::widget::text::Style,
    lines: Vec<String>,
) -> Element<'a, Message> {
    let mut body = column![
        glyph(icon, 32.0).style(icon_style),
        text(title)
            .size(metrics::TEXT_TITLE)
            .font(fonts::UI_SEMIBOLD)
            .style(title_style),
    ]
    .spacing(metrics::SPACE_S)
    .align_x(Alignment::Center)
    .max_width(520);
    for line in lines {
        body = body.push(
            text(line)
                .size(metrics::TEXT_BODY)
                .style(styles::text_muted)
                .align_x(Alignment::Center)
                .wrapping(EDITOR_WRAPPING),
        );
    }
    container(body)
        .padding(metrics::SPACE_L)
        .center(Length::Fill)
        .into()
}

fn plain_text(theme: &iced::Theme) -> iced::widget::text::Style {
    iced::widget::text::Style {
        color: Some(crate::theme::tokens(theme).text),
    }
}

/// The JSON Validator's result: never "valid" before a validation of the current request has
/// finished, and an older result is marked as such.
pub fn validation_panel(app: &App) -> Element<'_, Message> {
    let validating = app
        .running
        .as_ref()
        .is_some_and(|j| j.op == Activity::Transform(Operation::Validate));
    let stale = app
        .validation
        .as_ref()
        .is_some_and(|v| v.revision != app.input_revision);
    let detail = if stale && !validating {
        "out of date (input changed)".to_string()
    } else {
        String::new()
    };
    let header = panel_title(Icon::ShieldCheck, "Validation", detail).width(Length::Fill);
    let body = if validating {
        notice(
            Icon::Loader,
            styles::text_muted,
            "Validating…".into(),
            plain_text,
            vec!["Press Esc to cancel.".into()],
        )
    } else {
        match &app.validation {
            None if app.input_is_empty() => notice(
                Icon::ShieldCheck,
                styles::text_muted,
                "Nothing to validate yet".into(),
                plain_text,
                vec!["Type, paste or open JSON, then press Validate.".into()],
            ),
            None => notice(
                Icon::ShieldCheck,
                styles::text_muted,
                "Ready to validate".into(),
                plain_text,
                vec![format!(
                    "Press Validate ({MOD}+Shift+L) to check the syntax of the input."
                )],
            ),
            Some(v) => {
                let again = "This result is for an earlier version of the input. Validate \
                             again to check the current text."
                    .to_string();
                match &v.outcome {
                    ValidationOutcome::Valid { kind } => {
                        let mut lines = vec![format!("Top-level {kind}. No syntax errors found.")];
                        if stale {
                            lines.push(again);
                        }
                        notice(
                            Icon::CircleCheck,
                            styles::icon_success,
                            "Valid JSON".into(),
                            styles::text_success,
                            lines,
                        )
                    }
                    ValidationOutcome::Invalid { message, location } => {
                        let mut lines = Vec::new();
                        if let Some((line, column)) = location {
                            lines.push(format!("Line {line}, column {column}"));
                        }
                        lines.push(message.clone());
                        if stale {
                            lines.push(again);
                        }
                        notice(
                            Icon::CircleX,
                            styles::icon_error,
                            "Invalid JSON".into(),
                            styles::text_error,
                            lines,
                        )
                    }
                }
            }
        }
    };
    panel_frame(header, body)
}

/// The JSON Tree Viewer's panel: the tree of the input, built only when asked (Build tree).
pub fn tree_panel(app: &App) -> Element<'_, Message> {
    let header = row![
        panel_title(Icon::ListTree, "Tree", tree_detail(app)).width(Length::Fill),
        icon_button(
            Icon::CollapseAll,
            "Collapse all",
            app.tree.is_some().then_some(Message::TreeCollapseAll),
        ),
    ]
    .spacing(metrics::SPACE_S)
    .align_y(Alignment::Center);
    let building = app.running.as_ref().is_some_and(|j| j.op == Activity::Tree);
    let body = match &app.tree {
        Some(tree) => tree_list(tree),
        None if building => notice(
            Icon::Loader,
            styles::text_muted,
            "Building the tree…".into(),
            plain_text,
            vec!["Press Esc to cancel.".into()],
        ),
        None => notice(
            Icon::ListTree,
            styles::text_muted,
            "No tree yet".into(),
            plain_text,
            vec![if app.input_is_empty() {
                "Type, paste or open JSON, then press Build tree.".into()
            } else {
                "Press Build tree to inspect the input. Objects and arrays expand on click; \
                 large ones load in chunks."
                    .into()
            }],
        ),
    };
    panel_frame(header, body)
}

fn tree_detail(app: &App) -> String {
    let Some(tree) = &app.tree else {
        return String::new();
    };
    let stale = if app.tree_is_stale() {
        " · out of date (input changed; choose Tree again to refresh)"
    } else {
        ""
    };
    format!("Tree of the input · {} rows{stale}", tree.rows().len())
}

/// The read-only tree of the input (Task 1061). Only rows inside the viewport are built;
/// spacers stand in for the rest, so a tree with hundreds of thousands of visible rows still
/// renders a few dozen widgets.
pub fn tree_list(tree: &TreeView) -> Element<'_, Message> {
    let rows = tree.rows();
    let range = tree.visible_range();
    let above = range.start as f32 * ROW_HEIGHT;
    let below = (rows.len() - range.end) as f32 * ROW_HEIGHT;
    let mut body = column![space().height(above)].width(Length::Fill);
    for row in &rows[range] {
        body = body.push(tree_row(row));
    }
    body = body.push(space().height(below));
    container(
        scrollable(body)
            .on_scroll(|v| Message::TreeScrolled {
                offset: v.absolute_offset().y,
                height: v.bounds().height,
            })
            .height(Length::Fill)
            .width(Length::Fill)
            .style(styles::scroll_area),
    )
    .padding([4, 8])
    .into()
}

/// Colored text for a token class, readable in both themes.
fn colored<'a>(content: String, class: TokenKind) -> iced::widget::Text<'a> {
    text(content)
        .font(fonts::MONO)
        .size(metrics::TEXT_EDITOR)
        .style(move |theme: &iced::Theme| text::Style {
            color: Some(highlight::color(
                Highlight::Token(class),
                theme.extended_palette().is_dark,
            )),
        })
}

fn tree_row(row: &TreeRow) -> Element<'_, Message> {
    let indent = space().width(row.depth as f32 * 18.0);
    let content: Element<'_, Message> = match &row.row {
        RowKind::More { remaining } => button(
            text(format!(
                "Show {} more ({remaining} not shown)",
                remaining.min(&tree::CHUNK)
            ))
            .size(metrics::TEXT_SMALL),
        )
        .padding([0, 4])
        .style(styles::tab(true))
        .on_press(Message::TreeShowMore(row.id.clone()))
        .into(),
        RowKind::Node {
            expandable,
            expanded,
        } => {
            let toggle: Element<'_, Message> = if *expandable {
                button(glyph(
                    if *expanded {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    metrics::ICON,
                ))
                .padding([0, 3])
                .style(styles::button_ghost)
                .on_press(Message::TreeToggle(row.id.clone()))
                .into()
            } else {
                space().width(22).into()
            };
            let value_class = match row.kind {
                ValueKind::String => TokenKind::String,
                ValueKind::Number => TokenKind::Number,
                ValueKind::Boolean => TokenKind::Boolean,
                ValueKind::Null => TokenKind::Null,
                ValueKind::Object | ValueKind::Array => TokenKind::Punctuation,
            };
            row![
                toggle,
                colored(row.label.clone(), TokenKind::Key),
                text(": ").font(fonts::MONO).size(metrics::TEXT_EDITOR),
                colored(row.preview.clone(), value_class),
                text(format!("  {}", row.kind))
                    .size(metrics::TEXT_SMALL)
                    .style(styles::text_muted),
            ]
            .align_y(Alignment::Center)
            .into()
        }
    };
    container(row![indent, content].align_y(Alignment::Center))
        .height(ROW_HEIGHT)
        .align_y(Alignment::Center)
        .into()
}

/// The JSONPath controls (Task 1059; Enter in the box runs the query): the JSONPath tool's
/// toolbar, and the bar under the JSON Formatter's panels (UI2).
pub fn query_controls(app: &App) -> Element<'_, Message> {
    let can_run = can_run(app);
    let run = tool_button(
        Some(Icon::Run),
        "Run Query",
        false,
        styles::button_primary,
        can_run.then_some(Message::RunQuery),
    );
    let label: Element<'_, Message> = if app.shell.stacked() {
        glyph(Icon::Search, metrics::ICON).into()
    } else {
        row![
            glyph(Icon::Search, metrics::ICON),
            text("JSONPath")
                .size(metrics::TEXT_BODY)
                .font(fonts::UI_SEMIBOLD),
        ]
        .spacing(metrics::SPACE_S)
        .align_y(Alignment::Center)
        .into()
    };
    row![
        label,
        text_input("$.items[*].name   (RFC 9535; Enter runs)", &app.query_text)
            .on_input(Message::QueryChanged)
            .on_submit(Message::RunQuery)
            .font(fonts::MONO)
            .size(metrics::TEXT_BODY)
            .padding([6, 10])
            .style(styles::text_field)
            .width(Length::Fill),
        tip(
            run,
            if can_run {
                "Select values with the JSONPath query; results replace the output".into()
            } else {
                NEEDS_INPUT.to_string()
            }
        ),
        checkbox(app.query_paths)
            .label("Show paths")
            .text_size(metrics::TEXT_BODY)
            .style(styles::check_box)
            .on_toggle(Message::QueryPathsToggled),
        Space::new().width(2),
    ]
    .spacing(metrics::SPACE_M)
    .align_y(Alignment::Center)
    .into()
}

/// The input editor's highlighting: JSON, plus the Find matches while the Find bar is open.
fn input_highlight(app: &App) -> highlight::Settings {
    highlight::Settings {
        language: Language::Json,
        find: app
            .find
            .as_ref()
            .filter(|f| !f.query.is_empty())
            .map(|f| highlight::FindMarks {
                query: f.query.clone(),
                case_sensitive: f.case_sensitive,
                current: f
                    .current
                    .and_then(|i| f.matches.get(i))
                    .map(|m| (m.line, m.start)),
            }),
    }
}

/// Find and Replace above the input editor (Task 1137): built from the toolbar's existing
/// controls (text fields, icon buttons, check box), shown only while open.
fn find_bar<'a>(app: &'a App, find: &'a Find) -> Element<'a, Message> {
    let idle = app.running.is_none() && !app.loading_file;
    let has_matches = !find.matches.is_empty();
    let field = |placeholder: &'a str, value: &'a str| {
        text_input(placeholder, value)
            .font(fonts::MONO)
            .size(metrics::TEXT_BODY)
            .padding([6, 10])
            .style(styles::text_field)
            .width(Length::Fill)
    };
    let find_row = row![
        field("Find", &find.query)
            .id(crate::app::FIND_INPUT)
            .on_input(Message::FindQueryChanged)
            .on_submit(Message::FindSubmitted),
        text(find.summary())
            .size(metrics::TEXT_SMALL)
            .style(styles::text_muted),
        icon_button(
            Icon::ChevronUp,
            "Previous match (Shift+Enter)",
            has_matches.then_some(Message::FindPrevious)
        ),
        icon_button(
            Icon::ChevronDown,
            "Next match (Enter)",
            has_matches.then_some(Message::FindNext)
        ),
        checkbox(find.case_sensitive)
            .label("Match case")
            .text_size(metrics::TEXT_BODY)
            .style(styles::check_box)
            .on_toggle(Message::FindCaseToggled),
        icon_button(Icon::Close, "Close (Esc)", Some(Message::FindClose)),
    ]
    .spacing(metrics::SPACE_S)
    .align_y(Alignment::Center);
    let mut bar = column![find_row].spacing(metrics::SPACE_S);
    if find.replace {
        let can_replace = idle && has_matches;
        bar = bar.push(
            row![
                field("Replace with", &find.replacement)
                    .on_input(Message::FindReplacementChanged)
                    .on_submit(Message::ReplaceCurrent),
                tip(
                    tool_button(
                        None,
                        "Replace",
                        false,
                        styles::button_secondary,
                        can_replace.then_some(Message::ReplaceCurrent),
                    ),
                    "Replace the selected match and select the next one".to_string(),
                ),
                tip(
                    tool_button(
                        None,
                        "Replace all",
                        false,
                        styles::button_secondary,
                        can_replace.then_some(Message::ReplaceAllRequested),
                    ),
                    "Replace every match (asks first; cannot be undone)".to_string(),
                ),
            ]
            .spacing(metrics::SPACE_S)
            .align_y(Alignment::Center),
        );
    }
    container(bar)
        .padding([6, metrics::SPACE_M as u16])
        .width(Length::Fill)
        .into()
}
