//! View tests: building the widget tree never panics in any UI state, and the values the
//! view shows (menus, status facts, output labels) are correct. Rendering itself needs a
//! window and is covered by the screenshots and the manual GUI smoke test (docs/TESTING.md).

use super::*;
use crate::app::{
    App, Effect, Loaded, MenuId, Message, RightPane, ShellDialog, TaskError, ThemeChoice,
};
use crate::tools::ToolId;
use crate::tree::{self, ROW_HEIGHT};
use crate::worker::Operation;
use chrome::{Item, items};
use iced::widget::text_editor;
use jsonfmt_core::{AppContext, CsvFormulaPolicy, IndentStyle, OutputFormat};
use std::sync::Arc;
use workspace::{FormulaLabel, IndentChoice, IndentLabel, custom_widths};

const ALL_MENUS: [MenuId; 9] = [
    MenuId::File,
    MenuId::Edit,
    MenuId::View,
    MenuId::Tools,
    MenuId::Help,
    MenuId::Convert,
    MenuId::Generate,
    MenuId::Compare,
    MenuId::More,
];

/// Builds every section for `app` in every tool's workspace, including each menu's panel.
fn render_all(app: &mut App) {
    let tool = app.shell.tool;
    for t in crate::tools::TOOLS.iter() {
        app.shell.tool = t.id;
        drop(view(app));
        drop(workspace::toolbar(app));
        drop(workspace::result_panel(app));
    }
    app.shell.tool = tool;
    drop(view(app));
    drop(chrome::menu_bar(app));
    drop(chrome::sidebar(app));
    drop(workspace::header(app));
    drop(workspace::toolbar(app));
    drop(workspace::panels(app));
    drop(workspace::input_panel(app));
    for tabs in [
        workspace::Tabs::None,
        workspace::Tabs::TextTree,
        workspace::Tabs::Comparison,
    ] {
        drop(workspace::output_panel(app, tabs));
    }
    drop(workspace::validation_panel(app));
    drop(workspace::tree_panel(app));
    drop(workspace::query_controls(app));
    drop(status::status_bar(app));
    let before = app.shell.open_menu;
    for menu in ALL_MENUS {
        app.shell.open_menu = Some(menu);
        drop(view(app));
    }
    app.shell.open_menu = before;
}

/// Runs `op` the way `effects::run_effect` does: with the input carried by the `Process`
/// effect (the full text, even in large-file mode).
fn run_op(app: &mut App, op: Operation) {
    match app.update(Message::Run(op)) {
        Effect::Process {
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

fn entries(app: &App, menu: MenuId) -> Vec<chrome::Entry> {
    items(app, menu)
        .into_iter()
        .filter_map(|i| match i {
            Item::Entry(e) => Some(e),
            Item::Separator => None,
        })
        .collect()
}

fn enabled(app: &App, menu: MenuId, label: &str) -> bool {
    entries(app, menu)
        .into_iter()
        .find(|e| e.label == label)
        .unwrap_or_else(|| panic!("{label} in {menu:?}"))
        .message
        .is_some()
}

/// Regression: compact JSON (one long line without spaces) was cut off at the right edge of
/// the input and output panes, because word wrapping cannot break it and the editor has no
/// horizontal scrollbar.
#[test]
fn editors_wrap_long_lines_without_spaces() {
    assert_eq!(EDITOR_WRAPPING, text::Wrapping::WordOrGlyph);
    let compact = format!("[{}1]", "{\"key\":\"value\",\"n\":12345},".repeat(2_000));
    assert!(!compact.contains(' ') && !compact.contains('\n'));
    let mut app = App::new(AppContext::new());
    app.update(Message::Pasted(Some(compact)));
    run_op(&mut app, Operation::Minify);
    render_all(&mut app); // both panes hold one ~55 KB line
}

/// Smoke test: building the widget tree never panics in any UI state.
#[test]
fn view_builds_in_every_ui_state() {
    let mut app = App::new(AppContext::new());
    render_all(&mut app); // empty

    app.update(Message::Pasted(Some("[{\"a\":\"=1\"}]".into())));
    render_all(&mut app); // input, unsaved

    app.update(Message::Run(Operation::Format));
    render_all(&mut app); // running
    app.update(Message::Cancel);
    run_op(&mut app, Operation::Format);
    render_all(&mut app); // success + output

    app.update(Message::TargetSelected(OutputFormat::Csv));
    app.update(Message::CsvFormulaSelected(CsvFormulaPolicy::Reject));
    render_all(&mut app); // CSV formula picker visible
    run_op(&mut app, Operation::Convert);
    render_all(&mut app); // error status

    app.update(Message::NewRequested);
    render_all(&mut app); // confirmation dialog
    app.update(Message::ConfirmAccepted);

    let big = format!("[{}1]", "1,".repeat(crate::app::EDITOR_MAX_BYTES / 2 + 10));
    app.update(Message::FileLoaded(Ok(Loaded {
        path: "big.json".into(),
        text: Arc::new(big),
    })));
    render_all(&mut app); // large-input preview
    run_op(&mut app, Operation::Minify);
    assert!(app.output.as_ref().unwrap().truncated);
    render_all(&mut app); // truncated output
    app.update(Message::Escape);
    app.update(Message::ThemeSelected(ThemeChoice::Dark));
    render_all(&mut app);
}

/// The shell in each layout: collapsed sidebar, narrow and short windows, search without
/// results, every tool, both shell dialogs, both themes.
#[test]
fn view_builds_every_shell_state() {
    let mut app = App::new(AppContext::new());
    app.update(Message::Pasted(Some("{\"a\":[1,2,3]}".into())));
    for tool in crate::tools::TOOLS.iter().map(|t| t.id) {
        app.update(Message::SelectTool(tool));
        render_all(&mut app);
    }
    app.update(Message::ToggleSidebar);
    assert!(!app.shell.sidebar_open());
    render_all(&mut app); // icon rail
    app.update(Message::ToggleSidebar);
    for size in [
        iced::Size::new(640.0, 420.0),
        iced::Size::new(800.0, 560.0),
        iced::Size::new(1920.0, 1080.0),
    ] {
        app.update(Message::WindowResized(size));
        render_all(&mut app);
        app.update(Message::ToggleSidebar);
        render_all(&mut app);
        app.update(Message::ToggleSidebar);
    }
    app.update(Message::SearchChanged("no such tool".into()));
    render_all(&mut app);
    app.update(Message::SearchChanged("yaml".into()));
    render_all(&mut app);
    app.update(Message::ToggleCategory(crate::tools::Category::Json));
    render_all(&mut app);
    for dialog in [ShellDialog::Settings, ShellDialog::Shortcuts] {
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            app.update(Message::ThemeSelected(theme));
            app.update(Message::ShowDialog(dialog));
            render_all(&mut app);
            app.update(Message::CloseDialog);
        }
    }
    app.update(Message::SelectTool(ToolId::Formatter));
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

/// Cmd/Ctrl+V in the editor must map to exactly one editor paste, never to a paste plus an
/// app message (which could insert the text twice).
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

/// Smoke test for the update dialog's states.
#[test]
fn view_builds_every_update_dialog_state() {
    use crate::app::{HelpItem, UpdateFailure};
    use jsonfmt_core::domain::update::{
        InstallMethod, Installation, RELEASE_DOWNLOAD_PREFIX, RELEASE_PAGE_PREFIX, Release,
        ReleaseAsset, ReleaseChannel, UpdateCheckError, UpdateReport,
    };
    let report = |method: InstallMethod, newer: bool| {
        let tag = if newer {
            "9.0.0"
        } else {
            env!("CARGO_PKG_VERSION")
        };
        let mut r = Release::new(
            tag.parse().unwrap(),
            format!("{RELEASE_PAGE_PREFIX}tag/v{tag}"),
            false,
        );
        r.notes = "Notes".into();
        let name = format!("jsonfmt-{tag}-win-x64-setup.exe");
        r.assets = vec![ReleaseAsset {
            url: format!("{RELEASE_DOWNLOAD_PREFIX}v{tag}/{name}"),
            name,
            size: 10,
            sha256: None,
        }];
        Arc::new(UpdateReport::build(
            env!("CARGO_PKG_VERSION").parse().unwrap(),
            ReleaseChannel::Stable,
            &[r],
            Installation {
                method,
                exe: "C:\\x\\jsonfmt-gui.exe".into(),
            },
            jsonfmt_core::domain::update::Platform::from_consts("windows", "x86_64"),
        ))
    };
    let mut app = App::new(AppContext::new());
    app.update(Message::HelpSelected(HelpItem::About));
    render_all(&mut app); // not checked
    app.update(Message::UpdateCheckRequested);
    render_all(&mut app); // checking
    let id = app.update_dialog.as_ref().unwrap().check_id;
    app.update(Message::UpdateChecked {
        id,
        result: Err(UpdateFailure::Check(UpdateCheckError::Timeout)),
    });
    render_all(&mut app); // failed
    for (method, newer) in [
        (InstallMethod::WindowsInstaller, true),
        (InstallMethod::WinGet, true),
        (InstallMethod::Development, true),
        (InstallMethod::WindowsInstaller, false),
    ] {
        app.update(Message::UpdateCheckRequested);
        let id = app.update_dialog.as_ref().unwrap().check_id;
        app.update(Message::UpdateChecked {
            id,
            result: Ok(report(method, newer)),
        });
        render_all(&mut app); // available (asset / package manager / page) or up to date
    }
    app.update(Message::UpdateCopy("x".into()));
    render_all(&mut app); // notice
}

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
    if let Effect::Query {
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
    render_all(&mut app); // JSON-highlighted query result

    if let Effect::Compare {
        id,
        left,
        right,
        right_name,
        indent,
    } = app.update(Message::CompareClipboard(Some("{\"items\":[]}".into())))
    {
        let result =
            crate::worker::compare(&app.ctx, &left, &right, &right_name, indent).map(Arc::new);
        app.update(Message::CompareFinished { id, result });
    }
    render_all(&mut app); // diff-highlighted comparison

    if let Effect::BuildTree { id, input } = app.update(Message::ShowTree) {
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
    drop(workspace::tree_list(tree));
    render_all(&mut app);
    app.update(Message::ThemeSelected(ThemeChoice::Dark));
    render_all(&mut app);
    app.update(Message::TreeScrolled {
        offset: 400.0 * ROW_HEIGHT,
        height: 600.0,
    });
    render_all(&mut app);
    app.update(Message::ShowPane(RightPane::Output));
    render_all(&mut app);
}

#[test]
fn labels() {
    assert_eq!(IndentLabel(IndentStyle::Spaces(4)).to_string(), "4 spaces");
    assert_eq!(IndentLabel(IndentStyle::Tab).to_string(), "Tab");
    assert!(
        FormulaLabel(CsvFormulaPolicy::Off)
            .to_string()
            .contains("unsafe")
    );
}

/// Menus offer only real actions, disabled while they cannot run.
#[test]
fn menu_entries_follow_the_state() {
    let mut app = App::new(AppContext::new());
    for menu in ALL_MENUS {
        assert!(!entries(&app, menu).is_empty(), "{menu:?}");
    }
    assert!(!enabled(&app, MenuId::Tools, "Format"), "no input yet");
    assert!(!enabled(&app, MenuId::File, "Save output as…"));
    assert!(!enabled(&app, MenuId::Edit, "Copy output"));
    assert!(!enabled(&app, MenuId::Tools, "Cancel running operation"));
    assert!(enabled(&app, MenuId::File, "Exit"));
    assert!(enabled(&app, MenuId::File, "Open…"));

    app.update(Message::Pasted(Some("[1]".into())));
    assert!(enabled(&app, MenuId::Tools, "Format"));
    assert!(enabled(&app, MenuId::Convert, "JSON to YAML"));
    assert!(enabled(&app, MenuId::Generate, "JSON Schema"));
    assert!(enabled(&app, MenuId::Compare, "Compare with file…"));
    app.update(Message::Run(Operation::Format));
    assert!(enabled(&app, MenuId::Tools, "Cancel running operation"));
    assert!(!enabled(&app, MenuId::File, "Open…"), "busy");
    app.update(Message::Cancel);
    run_op(&mut app, Operation::Format);
    assert!(enabled(&app, MenuId::File, "Save output as…"));
    assert!(enabled(&app, MenuId::Edit, "Copy output"));

    // The theme entries mark exactly the current choice.
    app.update(Message::ThemeSelected(ThemeChoice::Light));
    let marked: Vec<String> = entries(&app, MenuId::View)
        .into_iter()
        .filter(|e| e.checked == Some(true))
        .map(|e| e.label)
        .collect();
    assert_eq!(marked, ["Theme: Cloud Light"]);
    // Shortcuts are shown with the platform's command key.
    let format = entries(&app, MenuId::Tools)
        .into_iter()
        .find(|e| e.label == "Format")
        .unwrap();
    assert_eq!(format.shortcut, Some(format!("{MOD}+Shift+F")));
    // Converter menus list exactly the registry's converters and generators.
    let names = |m| {
        entries(&app, m)
            .into_iter()
            .map(|e| e.label)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        names(MenuId::Convert),
        [
            "JSON to XML",
            "JSON to CSV",
            "JSON to YAML",
            "JSON to JSON Lines"
        ]
    );
    assert_eq!(
        names(MenuId::Generate),
        [
            "JSON to TypeScript",
            "JSON Schema",
            "JSON to C#",
            "JSON to Python",
            "JSON to Rust"
        ]
    );
}

/// The status bar shows real values: cursor, line count and size of the whole input, and
/// says when the editor shows only a preview.
#[test]
fn status_facts_describe_the_input() {
    let mut app = App::new(AppContext::new());
    app.update(Message::WindowResized(iced::Size::new(1280.0, 800.0)));
    assert_eq!(
        status::facts(&app),
        [
            "Ln 1, Col 1",
            "1 line",
            "0 bytes",
            "UTF-8",
            "Spaces: 2",
            "JSON"
        ]
    );
    app.update(Message::Pasted(Some("{\n  \"a\": \"äö\"\n}".into())));
    let facts = status::facts(&app);
    assert_eq!(facts[1], "3 lines");
    assert_eq!(facts[2], "17 bytes");
    app.update(Message::IndentSelected(IndentStyle::Tab));
    assert!(status::facts(&app).contains(&"Tabs".to_string()));
    // The last fact names the format the active tool reads, not always JSON.
    for (tool, format) in [
        (ToolId::FromCsv, "CSV"),
        (ToolId::FromYaml, "YAML"),
        (ToolId::JsonLines, "JSON Lines"),
        (ToolId::Repair, "JSON"),
        (ToolId::Formatter, "JSON"),
    ] {
        app.update(Message::SelectTool(tool));
        assert_eq!(status::facts(&app).last().unwrap(), format, "{tool:?}");
    }
    // Narrow windows keep the essentials only.
    app.update(Message::WindowResized(iced::Size::new(700.0, 500.0)));
    assert_eq!(status::facts(&app).len(), 3);

    let big = format!(
        "[{}1]",
        "1,\n".repeat(crate::app::EDITOR_MAX_BYTES / 3 + 10)
    );
    let lines = big.matches('\n').count() + 1;
    let size = big.len();
    app.update(Message::FileLoaded(Ok(Loaded {
        path: "big.json".into(),
        text: Arc::new(big),
    })));
    let facts = status::facts(&app);
    assert_eq!(app.cursor, None, "no cursor for the read-only preview");
    assert_eq!(
        facts[0],
        format!("{lines} lines"),
        "counted in the whole file"
    );
    assert_eq!(facts[1], jsonfmt_core::human_bytes(size as u64));
    assert!(facts[2].starts_with("Preview: first 1 MiB"), "{facts:?}");
}

/// The output says which operation produced it, and when that was another tool.
#[test]
fn output_header_names_the_producing_operation() {
    let mut app = App::new(AppContext::new());
    app.update(Message::Pasted(Some("{\"b\":1,\"a\":2}".into())));
    run_op(&mut app, Operation::Minify);
    app.update(Message::SelectTool(ToolId::Minify));
    assert_eq!(workspace::output_detail(&app), "Minify · JSON · 13 bytes");
    app.update(Message::SelectTool(ToolId::Formatter));
    assert_eq!(
        workspace::output_detail(&app),
        "Previous operation: Minify · JSON · 13 bytes"
    );
    app.update(Message::SelectTool(ToolId::ToYaml));
    assert!(workspace::output_detail(&app).starts_with("Previous operation:"));
    run_op(&mut app, Operation::Convert);
    assert!(
        workspace::output_detail(&app).starts_with("Convert · YAML"),
        "{}",
        workspace::output_detail(&app)
    );
}

#[test]
fn converter_and_generator_actions_name_what_they_produce() {
    let label = |id| workspace::target_action(crate::tools::tool(id)).map(|(_, l)| l);
    assert_eq!(label(ToolId::ToXml).as_deref(), Some("Convert to XML"));
    assert_eq!(label(ToolId::ToCsv).as_deref(), Some("Convert to CSV"));
    assert_eq!(label(ToolId::ToYaml).as_deref(), Some("Convert to YAML"));
    assert_eq!(
        label(ToolId::ToTypeScript).as_deref(),
        Some("Generate TypeScript")
    );
    assert_eq!(
        label(ToolId::ToJsonSchema).as_deref(),
        Some("Generate JSON Schema")
    );
    assert_eq!(label(ToolId::Formatter), None);
}

#[test]
fn the_more_menu_holds_exactly_what_the_narrow_toolbar_hides() {
    let mut app = App::new(AppContext::new());
    app.update(Message::Pasted(Some("[1]".into())));
    let labels = |app: &App| -> Vec<String> {
        entries(app, MenuId::More)
            .into_iter()
            .map(|e| e.label)
            .collect()
    };
    app.update(Message::WindowResized(iced::Size::new(1100.0, 800.0)));
    let overflow = labels(&app);
    for name in [
        "JSON to XML",
        "JSON to CSV",
        "JSON to YAML",
        "JSON to TypeScript",
        "JSON Schema",
        "Compare with file…",
        "Compare with clipboard",
    ] {
        assert!(overflow.iter().any(|l| l == name), "{name} in {overflow:?}");
    }
    assert!(
        !overflow.iter().any(|l| l == "Minify"),
        "still on the toolbar"
    );
    app.update(Message::WindowResized(iced::Size::new(640.0, 420.0)));
    let minimal = labels(&app);
    assert!(minimal.iter().any(|l| l == "Minify"));
    assert!(minimal.iter().any(|l| l == "Validate"));
    assert!(enabled(&app, MenuId::More, "Minify"));
}

#[test]
fn the_tools_menu_reaches_every_workspace_action() {
    let mut app = App::new(AppContext::new());
    app.update(Message::Pasted(Some("[1]".into())));
    for name in [
        "Format",
        "Minify",
        "Validate",
        "JSONPath query…",
        "Tree view of the input",
        "Compare with file…",
        "Compare with clipboard",
    ] {
        assert!(enabled(&app, MenuId::Tools, name), "{name}");
    }
}

#[test]
fn indentation_offers_presets_custom_and_every_core_width() {
    let presets: Vec<String> = IndentChoice::ALL.iter().map(ToString::to_string).collect();
    assert_eq!(
        presets,
        ["2 spaces", "4 spaces", "8 spaces", "Tab", "Custom…"]
    );
    let widths: Vec<u8> = custom_widths().iter().map(|w| w.0).collect();
    assert_eq!(widths, (1..=IndentStyle::MAX_SPACES).collect::<Vec<_>>());
    assert_eq!(IndentLabel(IndentStyle::Spaces(1)).to_string(), "1 space");
    assert_eq!(custom_widths()[15].to_string(), "16 spaces");
    // Every workspace and the Settings dialog build with the custom picker shown.
    let mut app = App::new(AppContext::new());
    app.update(Message::CustomIndentChosen);
    app.update(Message::CustomIndentSelected(13));
    render_all(&mut app);
    app.update(Message::ShowDialog(ShellDialog::Settings));
    render_all(&mut app);
}

/// The update dialog's content for each state (Phase 5 simplification): versions, official
/// links, platform instructions, and never the release description.
mod update_dialog {
    use super::*;
    use crate::app::{HelpItem, UpdateCheck, UpdateDialog, UpdateFailure};
    use dialogs::{Block, Tone, UpdateModel, update_model};
    use jsonfmt_core::domain::update::{
        INSTALL_SCRIPT_UNIX, INSTALL_SCRIPT_WINDOWS, InstallMethod, Installation, Platform,
        RELEASE_DOWNLOAD_PREFIX, RELEASE_PAGE_PREFIX, Release, ReleaseAsset, ReleaseChannel,
        UPDATE_GUIDE, UpdateCheckError, UpdateReport,
    };

    const NOTES_MARKER: &str = "RELEASE-DESCRIPTION-MARKER";
    const INSTALLED: &str = env!("CARGO_PKG_VERSION");

    /// A mocked release check: `latest` released, the running copy installed by `method` at
    /// `exe` on `os`. The release carries a long description that must never be shown.
    fn report(latest: &str, pre: bool, method: InstallMethod, exe: &str, os: &str) -> UpdateReport {
        let mut r = Release::new(
            latest.parse().unwrap(),
            format!("{RELEASE_PAGE_PREFIX}tag/v{latest}"),
            pre,
        );
        r.published = Some("2027-01-15T10:00:00Z".into());
        r.notes = format!(
            "## Changelog\n{}",
            format!("- {NOTES_MARKER}\n").repeat(5000)
        );
        r.assets = [
            format!("jsonfmt-{latest}-win-x64-setup.exe"),
            format!("jsonfmt-{latest}-win-x64-portable.zip"),
            format!("jsonfmt-{latest}-linux-x64.deb"),
            format!("jsonfmt-{latest}-linux-x64-portable.tar.gz"),
            format!("jsonfmt-{latest}-osx-arm64.dmg"),
        ]
        .into_iter()
        .map(|name| ReleaseAsset {
            url: format!("{RELEASE_DOWNLOAD_PREFIX}v{latest}/{name}"),
            name,
            size: 1000,
            sha256: None,
        })
        .collect();
        let arch = if os == "macos" { "aarch64" } else { "x86_64" };
        UpdateReport::build(
            INSTALLED.parse().unwrap(),
            if pre {
                ReleaseChannel::Prerelease
            } else {
                ReleaseChannel::Stable
            },
            &[r],
            Installation {
                method,
                exe: exe.into(),
            },
            Platform::from_consts(os, arch),
        )
    }

    const WIN_INSTALLER: &str = r"C:\Users\a\AppData\Local\SyntaxDesk\jsonfmt-gui.exe";

    fn dialog(check: UpdateCheck, instructions: bool) -> UpdateDialog {
        UpdateDialog {
            check,
            instructions,
            ..UpdateDialog::default()
        }
    }

    fn done(r: UpdateReport, instructions: bool) -> UpdateModel {
        update_model(&dialog(UpdateCheck::Done(Arc::new(r)), instructions))
    }

    /// Every text the dialog shows.
    fn texts(m: &UpdateModel) -> Vec<String> {
        let mut out = vec![m.title.clone(), m.subtitle.clone()];
        for b in &m.blocks {
            match b {
                Block::Text(s) | Block::Hint(s) | Block::Error(s) | Block::Strong(s) => {
                    out.push(s.clone());
                }
                Block::Command(c) => out.push(c.clone()),
                Block::Steps(steps) => out.extend(steps.iter().cloned()),
                Block::Versions {
                    installed,
                    method,
                    latest,
                    note,
                } => out.extend(
                    [installed.clone(), method.clone(), latest.clone()]
                        .into_iter()
                        .chain(note.clone()),
                ),
                Block::Prereleases => {}
            }
        }
        out.extend(m.buttons.iter().map(|(label, ..)| (*label).to_string()));
        out
    }

    fn labels(m: &UpdateModel) -> Vec<&'static str> {
        m.buttons.iter().map(|(label, ..)| *label).collect()
    }

    fn opens(m: &UpdateModel, label: &str) -> String {
        match m.buttons.iter().find(|(l, ..)| *l == label) {
            Some((_, Message::UpdateOpenLink(url), _)) => url.clone(),
            other => panic!("{label}: {other:?}"),
        }
    }

    fn command(m: &UpdateModel) -> Option<&str> {
        m.blocks.iter().find_map(|b| match b {
            Block::Command(c) => Some(c.as_str()),
            _ => None,
        })
    }

    #[test]
    fn an_available_update_shows_both_versions_and_the_official_release_page() {
        let m = done(
            report(
                "9.1.0",
                false,
                InstallMethod::WindowsInstaller,
                WIN_INSTALLER,
                "windows",
            ),
            false,
        );
        assert_eq!(m.title, "A new update is available");
        assert_eq!(
            m.subtitle,
            "A newer version of SyntaxDesk is ready to download."
        );
        assert_eq!(
            m.blocks[0],
            Block::Versions {
                installed: INSTALLED.into(),
                method: "Windows installer".into(),
                latest: "9.1.0".into(),
                note: Some("Published 2027-01-15".into()),
            }
        );
        assert!(texts(&m).iter().any(|t| t
            == "Update using the supported terminal command or download the latest version \
                from our official GitHub Releases page."));
        assert_eq!(
            labels(&m),
            ["Later", "Update instructions", "Open GitHub Releases"]
        );
        assert_eq!(
            opens(&m, "Open GitHub Releases"),
            format!("{RELEASE_PAGE_PREFIX}tag/v9.1.0")
        );
        assert_eq!(m.buttons[0].1, Message::UpdateDialogClosed);
        assert_eq!(m.buttons[1].1, Message::UpdateInstructions(true));
        assert!(m.buttons[2].2, "Open GitHub Releases is the primary action");
    }

    #[test]
    fn the_release_description_is_never_shown() {
        let methods = [
            (InstallMethod::WindowsInstaller, WIN_INSTALLER, "windows"),
            (
                InstallMethod::WindowsPortable,
                r"D:\sd\jsonfmt-gui.exe",
                "windows",
            ),
            (InstallMethod::LinuxDeb, "/usr/bin/jsonfmt-gui", "linux"),
            (InstallMethod::Unknown, "/x/jsonfmt-gui", "linux"),
            (
                InstallMethod::Development,
                "/src/target/release/jsonfmt-gui",
                "linux",
            ),
        ];
        for (method, exe, os) in methods {
            for pre in [false, true] {
                for instructions in [false, true] {
                    let m = done(report("9.1.0", pre, method, exe, os), instructions);
                    for t in texts(&m) {
                        assert!(
                            !t.contains(NOTES_MARKER) && !t.contains("Changelog"),
                            "{method:?}: {t}"
                        );
                    }
                }
            }
        }
        // Up to date: nothing about the release either.
        let m = done(
            report(
                INSTALLED,
                false,
                InstallMethod::WindowsInstaller,
                WIN_INSTALLER,
                "windows",
            ),
            false,
        );
        assert!(texts(&m).iter().all(|t| !t.contains(NOTES_MARKER)));
    }

    #[test]
    fn up_to_date_shows_the_installed_version_and_ok() {
        let m = done(
            report(
                INSTALLED,
                false,
                InstallMethod::WindowsInstaller,
                WIN_INSTALLER,
                "windows",
            ),
            false,
        );
        assert_eq!(m.title, "You're up to date");
        assert_eq!(
            m.subtitle,
            "You're running the latest version of SyntaxDesk."
        );
        assert_eq!(m.tone, Tone::Success);
        assert_eq!(m.blocks, [Block::Strong(format!("Version {INSTALLED}"))]);
        assert_eq!(
            m.buttons,
            [("OK", Message::UpdateDialogClosed, true)],
            "no release information, one action"
        );
        // Instructions cannot be shown for an installation that is up to date.
        let m2 = done(
            report(
                INSTALLED,
                false,
                InstallMethod::WindowsInstaller,
                WIN_INSTALLER,
                "windows",
            ),
            true,
        );
        assert_eq!(m2, m);
    }

    #[test]
    fn instructions_match_the_platform_and_installation_method() {
        let cases: [(InstallMethod, &str, &str, Option<&str>, &str); 9] = [
            (
                InstallMethod::WindowsInstaller,
                WIN_INSTALLER,
                "windows",
                Some(INSTALL_SCRIPT_WINDOWS),
                "Windows · installed with the SyntaxDesk installer",
            ),
            (
                InstallMethod::WindowsInstaller,
                r"D:\Apps\SyntaxDesk\jsonfmt-gui.exe",
                "windows",
                None,
                "Windows · installed with the SyntaxDesk installer",
            ),
            (
                InstallMethod::WindowsPortable,
                r"D:\sd\jsonfmt-gui.exe",
                "windows",
                None,
                "Windows · portable copy",
            ),
            (
                InstallMethod::MacApp,
                "/Users/a/Applications/SyntaxDesk.app/Contents/MacOS/jsonfmt-gui",
                "macos",
                Some(INSTALL_SCRIPT_UNIX),
                "macOS · app",
            ),
            (
                InstallMethod::MacApp,
                "/Applications/SyntaxDesk.app/Contents/MacOS/jsonfmt-gui",
                "macos",
                None,
                "macOS · app",
            ),
            (
                InstallMethod::LinuxPortable,
                "/home/a/.local/share/jsonfmt/jsonfmt-gui",
                "linux",
                Some(INSTALL_SCRIPT_UNIX),
                "Linux · portable copy",
            ),
            (
                InstallMethod::LinuxDeb,
                "/usr/bin/jsonfmt-gui",
                "linux",
                Some("sudo apt install ./jsonfmt-9.1.0-linux-x64.deb"),
                "Linux · Debian package",
            ),
            (
                InstallMethod::HomebrewCask,
                "/opt/homebrew/Caskroom/jsonfmt-gui/1/SyntaxDesk.app/Contents/MacOS/jsonfmt-gui",
                "macos",
                Some("brew upgrade --cask jsonfmt-gui"),
                "macOS · Homebrew",
            ),
            (
                InstallMethod::WinGet,
                r"C:\Users\a\AppData\Local\Microsoft\WinGet\Packages\p\jsonfmt-gui.exe",
                "windows",
                Some("winget upgrade --id ZuhaibSohail.JSONFormatter"),
                "Windows · WinGet",
            ),
        ];
        for (method, exe, os, expected, subtitle) in cases {
            let m = done(report("9.1.0", false, method, exe, os), true);
            assert_eq!(m.title, "Update instructions");
            assert_eq!(m.subtitle, subtitle, "{exe}");
            assert_eq!(command(&m), expected, "{exe}");
            assert_eq!(
                m.buttons[0],
                ("Back", Message::UpdateInstructions(false), false)
            );
            assert_eq!(
                opens(&m, "Open GitHub Releases"),
                format!("{RELEASE_PAGE_PREFIX}tag/v9.1.0")
            );
            if let Some(c) = expected {
                // The Copy command action copies exactly the command shown.
                assert!(c.len() < 120);
                if expected.is_some_and(|c| c.starts_with("irm") || c.starts_with("curl")) {
                    assert_eq!(opens(&m, "Installation guide"), UPDATE_GUIDE);
                }
            } else {
                // No terminal command: the documented download steps instead.
                assert!(
                    m.blocks
                        .iter()
                        .any(|b| matches!(b, Block::Steps(s) if !s.is_empty())),
                    "{exe}"
                );
                assert!(labels(&m).contains(&"Copy link"));
            }
        }
        // An unknown installation is sent to the installation guide.
        let m = done(
            report(
                "9.1.0",
                false,
                InstallMethod::Unknown,
                "/x/jsonfmt-gui",
                "linux",
            ),
            true,
        );
        assert_eq!(m.subtitle, "Installation method not detected");
        assert_eq!(command(&m), None);
        assert_eq!(opens(&m, "Installation guide"), UPDATE_GUIDE);
        assert!(
            m.buttons.last().unwrap().2,
            "the guide is the primary action"
        );
        // The install scripts install stable releases only: a pre-release is downloaded.
        let m = done(
            report(
                "9.1.0-rc.1",
                true,
                InstallMethod::WindowsInstaller,
                WIN_INSTALLER,
                "windows",
            ),
            true,
        );
        assert_eq!(command(&m), None);
        let m = done(
            report(
                "9.1.0-rc.1",
                true,
                InstallMethod::WindowsInstaller,
                WIN_INSTALLER,
                "windows",
            ),
            false,
        );
        assert!(
            matches!(&m.blocks[0], Block::Versions { note: Some(n), .. } if n.starts_with("Pre-release"))
        );
    }

    #[test]
    fn checking_and_failures_never_claim_a_result() {
        let m = update_model(&dialog(UpdateCheck::Checking, false));
        assert_eq!(m.title, "Checking for updates…");
        assert_eq!(labels(&m), ["Cancel"]);
        assert!(
            m.blocks
                .iter()
                .all(|b| !matches!(b, Block::Versions { .. } | Block::Strong(_)))
        );

        let cases = [
            (
                UpdateFailure::Check(UpdateCheckError::Offline("dns".into())),
                "Couldn't connect to GitHub",
            ),
            (
                UpdateFailure::Check(UpdateCheckError::Timeout),
                "Couldn't connect to GitHub",
            ),
            (
                UpdateFailure::Check(UpdateCheckError::RateLimited),
                "GitHub couldn't answer the update check",
            ),
            (
                UpdateFailure::Check(UpdateCheckError::Network("HTTP status 502".into())),
                "GitHub couldn't answer the update check",
            ),
            (
                UpdateFailure::Check(UpdateCheckError::BadResponse(
                    "expected a list of releases".into(),
                )),
                "The release information couldn't be read",
            ),
            (
                UpdateFailure::Crashed,
                "The update check stopped unexpectedly",
            ),
        ];
        for (failure, title) in cases {
            let m = update_model(&dialog(UpdateCheck::Failed(failure.clone()), false));
            assert_eq!(m.title, title);
            assert_eq!(m.tone, Tone::Warning);
            // The existing error message, as a sentence.
            let Block::Error(e) = &m.blocks[0] else {
                panic!("{:?}", m.blocks)
            };
            let original = failure.to_string();
            assert!(e[1..].starts_with(&original[1..]), "{e}");
            assert!(e.ends_with('.'));
            assert_eq!(labels(&m), ["Close", "Try again"]);
            assert!(
                texts(&m)
                    .iter()
                    .all(|t| !t.contains("up to date") && !t.contains("is available"))
            );
        }
    }

    #[test]
    fn about_keeps_the_privacy_note_and_the_prerelease_choice() {
        let mut app = App::new(AppContext::new());
        app.update(Message::HelpSelected(HelpItem::About));
        let m = update_model(app.update_dialog.as_ref().unwrap());
        assert_eq!(m.title, format!("SyntaxDesk {INSTALLED}"));
        assert!(m.blocks.contains(&Block::Prereleases));
        assert!(texts(&m).iter().any(|t| t.contains("only when you ask")));
        assert_eq!(labels(&m), ["Close", "Check for updates"]);
    }

    #[test]
    fn every_update_dialog_state_renders_in_both_themes() {
        for theme in [ThemeChoice::Dark, ThemeChoice::Light] {
            let mut app = App::new(AppContext::new());
            app.update(Message::ThemeSelected(theme));
            app.update(Message::HelpSelected(HelpItem::CheckForUpdates));
            render_all(&mut app);
            for (method, exe, os) in [
                (InstallMethod::WindowsInstaller, WIN_INSTALLER, "windows"),
                (
                    InstallMethod::WindowsPortable,
                    r"D:\sd\jsonfmt-gui.exe",
                    "windows",
                ),
                (InstallMethod::Unknown, "/x/jsonfmt-gui", "linux"),
            ] {
                let id = app.update_dialog.as_ref().unwrap().check_id;
                app.update(Message::UpdateChecked {
                    id,
                    result: Ok(Arc::new(report("9.1.0", false, method, exe, os))),
                });
                render_all(&mut app);
                app.update(Message::UpdateInstructions(true));
                render_all(&mut app);
                app.update(Message::UpdateCheckRequested);
            }
        }
    }
}
