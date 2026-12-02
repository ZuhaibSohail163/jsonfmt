//! Widgets only: no JSON logic and no state changes (Tasks 1032-1034, 1038;
//! 1059-1062 query bar, compare, tree view, syntax highlighting).

use iced::widget::text_editor::{Binding, KeyPress};
use iced::widget::{
    button, center, checkbox, column, container, opaque, pick_list, responsive, row, rule,
    scrollable, space, stack, text, text_editor, text_input, tooltip,
};
use iced::{Alignment, Element, Font, Length, Size};
use jsonfmt_core::domain::TokenKind;
use jsonfmt_core::{CsvFormulaPolicy, IndentStyle, OutputFormat, ValueKind, human_bytes};

use crate::app::{App, Message, RightPane, StatusLevel, ThemeChoice};
use crate::highlight::{self, Highlight, Highlighter, Language};
use crate::tree::{self, ROW_HEIGHT, Row, RowKind, TreeView};
use crate::worker::Operation;

/// Below this width the panes stack vertically instead of side by side.
const NARROW_WIDTH: f32 = 760.0;

const INDENTS: [IndentStyle; 4] = [
    IndentStyle::Spaces(2),
    IndentStyle::Spaces(4),
    IndentStyle::Spaces(8),
    IndentStyle::Tab,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct IndentLabel(IndentStyle);

impl std::fmt::Display for IndentLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0 {
            IndentStyle::Spaces(n) => write!(f, "Indent: {n} spaces"),
            IndentStyle::Tab => f.write_str("Indent: tab"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FormulaLabel(CsvFormulaPolicy);

impl std::fmt::Display for FormulaLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self.0 {
            CsvFormulaPolicy::Escape => "CSV formulas: escape",
            CsvFormulaPolicy::Reject => "CSV formulas: reject",
            CsvFormulaPolicy::Off => "CSV formulas: off (unsafe)",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TargetLabel(OutputFormat);

impl std::fmt::Display for TargetLabel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "to {}", self.0.display_name())
    }
}

fn with_tip<'a>(content: impl Into<Element<'a, Message>>, tip: &'a str) -> Element<'a, Message> {
    tooltip(
        content,
        container(text(tip).size(13))
            .padding(6)
            .style(container::rounded_box),
        tooltip::Position::Bottom,
    )
    .into()
}

/// An action button that is disabled (and says why in its tooltip) when the
/// action is unavailable.
fn action<'a>(
    label: &'a str,
    message: Message,
    enabled: bool,
    tip: &'a str,
    style: fn(&iced::Theme, button::Status) -> button::Style,
) -> Element<'a, Message> {
    let b = button(text(label))
        .style(style)
        .on_press_maybe(enabled.then_some(message));
    with_tip(b, tip)
}

/// Tools row: JSONPath query (Task 1059; Enter in the box runs it), compare
/// (Task 1060) and tree view (Task 1061).
fn query_bar(app: &App) -> Element<'_, Message> {
    let can_run = app.running.is_none() && !app.loading_file && !app.input_is_empty();
    let enable_tip = |tip: &'static str| {
        if app.input_is_empty() {
            "Type, paste or open JSON to enable"
        } else {
            tip
        }
    };
    row![
        text("JSONPath").size(14),
        text_input("$.items[*].name   (RFC 9535; Enter runs)", &app.query_text)
            .on_input(Message::QueryChanged)
            .on_submit(Message::RunQuery)
            .font(Font::MONOSPACE)
            .width(Length::Fill),
        checkbox(app.query_paths)
            .label("Show paths")
            .on_toggle(Message::QueryPathsToggled),
        action(
            "Run query",
            Message::RunQuery,
            can_run,
            enable_tip("Select values with the JSONPath query; results replace the output"),
            button::primary
        ),
        rule::vertical(1),
        action(
            "Compare with file…",
            Message::CompareFileRequested,
            can_run,
            enable_tip("Structural diff of the input against another JSON file"),
            button::secondary
        ),
        action(
            "Compare with clipboard",
            Message::CompareClipboardRequested,
            can_run,
            enable_tip("Structural diff of the input against JSON on the clipboard"),
            button::secondary
        ),
        action(
            "Tree view",
            Message::ShowTree,
            can_run,
            enable_tip("Show the input as an expandable tree (read-only)"),
            button::secondary
        ),
    ]
    .spacing(8)
    .height(Length::Shrink)
    .align_y(Alignment::Center)
    .into()
}

pub fn view(app: &App) -> Element<'_, Message> {
    let main = column![toolbar(app), query_bar(app), status_bar(app), panes(app)]
        .spacing(8)
        .padding(10);
    match &app.confirm {
        None => main.into(),
        Some(confirm) => {
            let (prompt, accept) = confirm.prompt();
            let dialog = container(
                column![
                    text(prompt).size(16),
                    row![
                        button(text(accept))
                            .style(button::danger)
                            .on_press(Message::ConfirmAccepted),
                        button(text("Cancel"))
                            .style(button::secondary)
                            .on_press(Message::ConfirmDismissed),
                    ]
                    .spacing(10),
                    text("Enter confirms, Esc cancels.")
                        .size(12)
                        .style(text::secondary),
                ]
                .spacing(14),
            )
            .padding(20)
            .max_width(480)
            .style(container::bordered_box);
            stack![
                main,
                opaque(center(dialog).style(|_theme| {
                    container::Style {
                        background: Some(
                            iced::Color {
                                a: 0.45,
                                ..iced::Color::BLACK
                            }
                            .into(),
                        ),
                        ..container::Style::default()
                    }
                }))
            ]
            .into()
        }
    }
}

fn toolbar(app: &App) -> Element<'_, Message> {
    let idle = app.running.is_none() && !app.loading_file;
    let has_input = !app.input_is_empty();
    let can_run = idle && has_input;
    let has_output = app.output.is_some();

    let run_tip = if has_input {
        ""
    } else {
        "Type, paste or open JSON to enable"
    };
    let tip = |base: &'static str| if run_tip.is_empty() { base } else { run_tip };

    let ops = row![
        action(
            "Format",
            Message::Run(Operation::Format),
            can_run,
            tip("Pretty-print (Cmd/Ctrl+Shift+F)"),
            button::primary
        ),
        action(
            "Minify",
            Message::Run(Operation::Minify),
            can_run,
            tip("Remove whitespace (Cmd/Ctrl+Shift+M)"),
            button::primary
        ),
        action(
            "Validate",
            Message::Run(Operation::Validate),
            can_run,
            tip("Check syntax (Cmd/Ctrl+Shift+L)"),
            button::primary
        ),
        action(
            "Convert",
            Message::Run(Operation::Convert),
            can_run,
            tip("Convert to the selected format (Cmd/Ctrl+Shift+E)"),
            button::primary
        ),
        pick_list(
            app.targets
                .iter()
                .copied()
                .map(TargetLabel)
                .collect::<Vec<_>>(),
            Some(TargetLabel(app.settings.target)),
            |t| Message::TargetSelected(t.0),
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut options = row![
        pick_list(
            INDENTS.map(IndentLabel),
            Some(IndentLabel(app.settings.indent)),
            |i| Message::IndentSelected(i.0)
        ),
        checkbox(app.settings.sort_keys)
            .label("Sort keys")
            .on_toggle(Message::SortKeysToggled),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    if app.settings.target == OutputFormat::Csv {
        options = options.push(pick_list(
            CsvFormulaPolicy::ALL.map(FormulaLabel),
            Some(FormulaLabel(app.settings.csv_formula)),
            |p| Message::CsvFormulaSelected(p.0),
        ));
    }

    let files = row![
        action(
            "Open…",
            Message::OpenRequested,
            idle,
            "Open a JSON file (Cmd/Ctrl+O)",
            button::secondary
        ),
        action(
            "Paste (replace)",
            Message::PasteRequested,
            idle,
            "Replace the whole input with the clipboard text. Cmd/Ctrl+V in the editor inserts at the cursor instead.",
            button::secondary
        ),
        action(
            "New",
            Message::NewRequested,
            idle,
            "Clear input and output (Cmd/Ctrl+N)",
            button::secondary
        ),
        action(
            "Save output…",
            Message::SaveRequested,
            idle && has_output,
            if has_output {
                "Save the output to a file (Cmd/Ctrl+S)"
            } else {
                "Run an operation to produce output first"
            },
            button::secondary
        ),
        action(
            "Copy output",
            Message::CopyOutput,
            has_output,
            if has_output {
                "Copy the full output (Cmd/Ctrl+Shift+C)"
            } else {
                "No output to copy yet"
            },
            button::secondary
        ),
        space::horizontal(),
        pick_list(ThemeChoice::ALL, Some(app.theme), Message::ThemeSelected),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    column![
        row![ops, space::horizontal(), options]
            .spacing(10)
            .align_y(Alignment::Center),
        files
    ]
    .spacing(8)
    .into()
}

fn status_bar(app: &App) -> Element<'_, Message> {
    let mut bar = row![].spacing(10).align_y(Alignment::Center);
    if let Some(job) = &app.running {
        bar = bar.push(text(format!("{} in progress…", job.op.label())).style(text::primary));
        bar = bar.push(
            button(text("Cancel (Esc)"))
                .style(button::secondary)
                .on_press(Message::Cancel),
        );
    } else if let Some(status) = &app.status {
        // Text color comes from the container style so contrast holds in
        // light and dark themes (Task 1075).
        let prefix = match status.level {
            StatusLevel::Info => "",
            StatusLevel::Success => "✓ ",
            StatusLevel::Error => "Error: ",
        };
        bar = bar.push(text(format!("{prefix}{}", status.text)).width(Length::Fill));
        bar = bar.push(
            button(text("Dismiss"))
                .style(button::secondary)
                .on_press(Message::DismissStatus),
        );
    } else {
        bar = bar.push(
            text("Ready. Shortcuts: Cmd/Ctrl+Shift+F format · M minify · L validate · E convert")
                .style(text::secondary),
        );
    }
    let style = match app.status.as_ref().map(|s| s.level) {
        Some(StatusLevel::Error) if app.running.is_none() => container::danger,
        Some(StatusLevel::Success) if app.running.is_none() => container::success,
        _ => container::rounded_box,
    };
    container(bar)
        .padding([6, 10])
        .width(Length::Fill)
        .style(style)
        .into()
}

/// Key bindings for the editors: app shortcuts win, everything else keeps
/// the editor's default behavior.
fn editor_binding(dialog_open: bool) -> impl Fn(KeyPress) -> Option<Binding<Message>> {
    move |press: KeyPress| {
        if dialog_open {
            return match crate::shortcuts::map(&press.key, press.modifiers) {
                Some(m @ (Message::Enter | Message::Escape)) => Some(Binding::Custom(m)),
                _ => None,
            };
        }
        match crate::shortcuts::map(&press.key, press.modifiers) {
            Some(Message::Enter) | None => Binding::from_key_press(press),
            Some(Message::Escape) => Some(Binding::Sequence(vec![
                Binding::Unfocus,
                Binding::Custom(Message::Escape),
            ])),
            Some(m) => Some(Binding::Custom(m)),
        }
    }
}

fn panes(app: &App) -> Element<'_, Message> {
    responsive(move |size: Size| {
        let (i, o) = (input_pane(app), output_pane(app));
        if size.width < NARROW_WIDTH {
            column![
                i.height(Length::FillPortion(1)),
                rule::horizontal(1),
                o.height(Length::FillPortion(1))
            ]
            .spacing(8)
            .into()
        } else {
            row![
                i.width(Length::FillPortion(1)),
                rule::vertical(1),
                o.width(Length::FillPortion(1))
            ]
            .spacing(8)
            .into()
        }
    })
    .into()
}

fn input_pane(app: &App) -> iced::widget::Column<'_, Message> {
    let dialog_open = app.confirm.is_some();

    let input_title = match (&app.input_path, &app.large_input) {
        (Some(p), _) => p
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        (None, _) => "Untitled".to_string(),
    };
    let dirty = if app.input_dirty {
        " (unsaved edits)"
    } else {
        ""
    };
    let mut input_col = column![text(format!("Input · {input_title}{dirty}")).size(14)].spacing(6);
    if let Some(large) = &app.large_input {
        input_col = input_col.push(
            text(format!(
                "Large file ({}): showing a read-only preview. Operations use the whole file. Use New to start over.",
                human_bytes(large.text.len() as u64)
            ))
            .size(13)
            .style(text::warning),
        );
    }
    input_col = input_col.push(
        text_editor(&app.input)
            .placeholder("Paste or type JSON here, or open a file…")
            .on_action(Message::InputAction)
            .key_binding(editor_binding(dialog_open))
            .font(Font::MONOSPACE)
            .height(Length::Fill)
            .highlight_with::<Highlighter>(Language::Json, highlight::format),
    );
    input_col
}

/// "Text | Tree" switch for the right pane.
fn pane_switch(app: &App) -> Element<'_, Message> {
    let tab = |label: &'static str, pane: RightPane| {
        let selected = app.right_pane == pane;
        button(text(label).size(13))
            .padding([2, 10])
            .style(if selected {
                button::primary
            } else {
                button::secondary
            })
            .on_press_maybe((!selected).then_some(Message::ShowPane(pane)))
    };
    row![tab("Text", RightPane::Output), tab("Tree", RightPane::Tree)]
        .spacing(2)
        .into()
}

fn output_pane(app: &App) -> iced::widget::Column<'_, Message> {
    if app.right_pane == RightPane::Tree
        && let Some(tree) = &app.tree
    {
        return tree_pane(app, tree);
    }
    let dialog_open = app.confirm.is_some();
    let output_title = match &app.output {
        None => "Output".to_string(),
        Some(o) => {
            let stale = if app.output_is_stale() {
                " · out of date (input changed)"
            } else {
                ""
            };
            format!(
                "Output · {} · {}{stale}",
                o.label,
                human_bytes(o.full.len() as u64)
            )
        }
    };
    let header = row![
        text(output_title).size(14).width(Length::Fill),
        pane_switch(app)
    ]
    .align_y(Alignment::Center);
    let mut output_col = column![header].spacing(6);
    if app.output.as_ref().is_some_and(|o| o.truncated) {
        output_col = output_col.push(
            text("Preview only. Save or Copy uses the full output.")
                .size(13)
                .style(text::warning),
        );
    }
    let language = app.output.as_ref().map_or(Language::Plain, |o| o.language);
    output_col = output_col.push(
        text_editor(&app.output_view)
            .placeholder("Results appear here.")
            .on_action(Message::OutputAction)
            .key_binding(editor_binding(dialog_open))
            .font(Font::MONOSPACE)
            .height(Length::Fill)
            .highlight_with::<Highlighter>(language, highlight::format),
    );

    output_col
}

/// The read-only tree of the input (Task 1061). Only rows inside the
/// viewport are built; spacers stand in for the rest, so a tree with
/// hundreds of thousands of visible rows still renders a few dozen widgets.
fn tree_pane<'a>(app: &'a App, tree: &'a TreeView) -> iced::widget::Column<'a, Message> {
    let stale = if app.tree_is_stale() {
        " · out of date (input changed; press Tree view to refresh)"
    } else {
        ""
    };
    let header = row![
        text(format!("Tree · {} rows{stale}", tree.rows().len()))
            .size(14)
            .width(Length::Fill),
        button(text("Collapse all").size(13))
            .padding([2, 10])
            .style(button::secondary)
            .on_press(Message::TreeCollapseAll),
        pane_switch(app),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let rows = tree.rows();
    let range = tree.visible_range();
    let above = range.start as f32 * ROW_HEIGHT;
    let below = (rows.len() - range.end) as f32 * ROW_HEIGHT;
    let mut body = column![space().height(above)].width(Length::Fill);
    for row in &rows[range] {
        body = body.push(tree_row(row));
    }
    body = body.push(space().height(below));
    let list = scrollable(body)
        .on_scroll(|v| Message::TreeScrolled {
            offset: v.absolute_offset().y,
            height: v.bounds().height,
        })
        .height(Length::Fill)
        .width(Length::Fill);
    column![
        header,
        container(list).style(container::bordered_box).padding(4)
    ]
    .spacing(6)
}

/// Colored text for a token class, readable in light and dark themes.
fn colored<'a>(content: String, class: TokenKind) -> iced::widget::Text<'a> {
    text(content)
        .font(Font::MONOSPACE)
        .size(14)
        .style(move |theme: &iced::Theme| text::Style {
            color: Some(highlight::color(
                Highlight::Token(class),
                theme.extended_palette().is_dark,
            )),
        })
}

fn tree_row(row: &Row) -> Element<'_, Message> {
    let indent = space().width(row.depth as f32 * 18.0);
    let content: Element<'_, Message> = match &row.row {
        RowKind::More { remaining } => button(
            text(format!(
                "Show {} more ({remaining} not shown)",
                remaining.min(&tree::CHUNK)
            ))
            .size(13),
        )
        .padding([0, 4])
        .style(button::text)
        .on_press(Message::TreeShowMore(row.id.clone()))
        .into(),
        RowKind::Node {
            expandable,
            expanded,
        } => {
            let toggle: Element<'_, Message> = if *expandable {
                button(text(if *expanded { "▾" } else { "▸" }).font(Font::MONOSPACE))
                    .padding([0, 4])
                    .style(button::text)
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
                text(": ").font(Font::MONOSPACE).size(14),
                colored(row.preview.clone(), value_class),
                text(format!("  {}", row.kind))
                    .size(12)
                    .style(text::secondary),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Loaded, Message, RightPane, TaskError};
    use jsonfmt_core::AppContext;
    use std::sync::Arc;

    /// Builds every top-level section for `app` (the `responsive` closure in
    /// `panes` runs only at layout time, so the panes are built directly).
    fn render_all(app: &App) {
        drop(view(app));
        drop(toolbar(app));
        drop(query_bar(app));
        drop(status_bar(app));
        drop(input_pane(app));
        drop(output_pane(app));
    }

    /// Runs `op` the way `effects::run_effect` does: with the input carried by
    /// the `Process` effect (the full text, even in large-file mode).
    fn run_op(app: &mut App, op: Operation) {
        match app.update(Message::Run(op)) {
            crate::app::Effect::Process {
                id,
                op,
                settings,
                input,
            } => {
                let result = crate::worker::run(&app.ctx, op, settings, input).map(Arc::new);
                app.update(Message::JobFinished {
                    id,
                    result: result.map_err(TaskError::from),
                });
            }
            other => panic!("expected Process, got {other:?}"),
        }
    }

    /// Smoke test: building the widget tree never panics in any UI state.
    /// Rendering itself needs a window and is covered by the manual GUI
    /// smoke test (docs/TESTING.md).
    #[test]
    fn view_builds_in_every_ui_state() {
        let mut app = App::new(AppContext::new());
        render_all(&app); // empty

        app.update(Message::Pasted(Some("[{\"a\":\"=1\"}]".into())));
        render_all(&app); // input, unsaved

        app.update(Message::Run(Operation::Format));
        render_all(&app); // running
        app.update(Message::Cancel);
        run_op(&mut app, Operation::Format);
        render_all(&app); // success + output

        app.update(Message::TargetSelected(OutputFormat::Csv));
        app.update(Message::CsvFormulaSelected(CsvFormulaPolicy::Reject));
        render_all(&app); // CSV formula picker visible
        run_op(&mut app, Operation::Convert);
        render_all(&app); // error status

        app.update(Message::NewRequested);
        render_all(&app); // confirmation dialog
        app.update(Message::ConfirmAccepted);

        let big = format!("[{}1]", "1,".repeat(crate::app::EDITOR_MAX_BYTES / 2 + 10));
        app.update(Message::FileLoaded(Ok(Loaded {
            path: "big.json".into(),
            text: Arc::new(big),
        })));
        render_all(&app); // large-input preview
        run_op(&mut app, Operation::Minify);
        assert!(app.output.as_ref().unwrap().truncated);
        render_all(&app); // truncated output
        app.update(Message::Escape);
        app.update(Message::ThemeSelected(crate::app::ThemeChoice::Dark));
        render_all(&app);
    }

    fn ctrl_v(text: Option<&str>) -> KeyPress {
        use iced::keyboard::{Key, Modifiers, key};
        KeyPress {
            key: Key::Character("v".into()),
            modified_key: Key::Character("v".into()),
            physical_key: key::Physical::Code(key::Code::KeyV),
            modifiers: Modifiers::COMMAND,
            text: text.map(Into::into),
            status: text_editor::Status::Focused { is_hovered: false },
        }
    }

    /// Cmd/Ctrl+V in the editor must map to exactly one editor paste, never to
    /// a paste plus an app message (which could insert the text twice).
    #[test]
    fn ctrl_v_in_editor_is_a_single_paste() {
        let binding = editor_binding(false);
        // Some platforms deliver a control character as text for Ctrl+V.
        for text in [None, Some("{16}")] {
            assert_eq!(binding(ctrl_v(text)), Some(Binding::Paste));
        }
        // While a dialog is open the editor ignores it entirely.
        assert_eq!(editor_binding(true)(ctrl_v(None)), None);
    }

    /// Smoke test for the v0.2.0 states: query results, comparison output,
    /// tree view (in both themes), and the pane switch.
    #[test]
    fn view_builds_query_comparison_and_tree_states() {
        let mut app = App::new(AppContext::new());
        let doc = format!(
            "{{\"items\":[{}],\"meta\":{{\"n\":null}}}}",
            (0..3000)
                .map(|i| format!("{{\"id\":{i}}}"))
                .collect::<Vec<_>>()
                .join(",")
        );
        app.update(Message::Pasted(Some(doc)));

        app.update(Message::QueryChanged("$.items[0]".into()));
        if let crate::app::Effect::Query {
            id,
            query,
            options,
            input,
        } = app.update(Message::RunQuery)
        {
            let result = crate::worker::run_query(&app.ctx, query, options, input).map(Arc::new);
            app.update(Message::JobFinished {
                id,
                result: result.map_err(TaskError::from),
            });
        }
        render_all(&app); // JSON-highlighted query result

        if let crate::app::Effect::Compare {
            id,
            left,
            right,
            right_name,
        } = app.update(Message::CompareClipboard(Some("{\"items\":[]}".into())))
        {
            let result = crate::worker::compare(&app.ctx, &left, &right, &right_name).map(Arc::new);
            app.update(Message::CompareFinished { id, result });
        }
        render_all(&app); // diff-highlighted comparison

        if let crate::app::Effect::BuildTree { id, input } = app.update(Message::ShowTree) {
            let result = crate::worker::parse(&app.ctx, &input).map(Arc::new);
            app.update(Message::TreeBuilt {
                id,
                result: result.map_err(TaskError::from),
            });
        }
        assert_eq!(app.right_pane, RightPane::Tree);
        app.update(Message::TreeToggle(vec![0]));
        let tree = app.tree.as_ref().unwrap();
        assert!(tree.rows().len() > tree::CHUNK, "items expanded");
        assert!(
            tree.visible_range().len() < 100,
            "only the viewport is built: {}",
            tree.visible_range().len()
        );
        render_all(&app);
        drop(tree_pane(&app, tree));
        app.update(Message::ThemeSelected(crate::app::ThemeChoice::Dark));
        render_all(&app);
        app.update(Message::TreeScrolled {
            offset: 400.0 * ROW_HEIGHT,
            height: 600.0,
        });
        render_all(&app);
        app.update(Message::ShowPane(RightPane::Output));
        render_all(&app);
    }

    #[test]
    fn labels() {
        assert_eq!(
            IndentLabel(IndentStyle::Spaces(4)).to_string(),
            "Indent: 4 spaces"
        );
        assert_eq!(IndentLabel(IndentStyle::Tab).to_string(), "Indent: tab");
        assert_eq!(TargetLabel(OutputFormat::Yaml).to_string(), "to YAML");
        assert!(
            FormulaLabel(CsvFormulaPolicy::Off)
                .to_string()
                .contains("unsafe")
        );
    }
}
