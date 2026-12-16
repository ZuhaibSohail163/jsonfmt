//! The application chrome: the in-window menu bar (under the native title bar) and the
//! searchable, categorized sidebar (ADR 0015, docs/GUI.md "Layout").

use iced::widget::{
    Space, button, column, container, row, rule, scrollable, stack, text, text_input, tooltip,
};
use iced::{Alignment, Element, Length};

use super::{MOD, tip};
use crate::app::{
    App, HelpItem, MenuId, Message, RightPane, SEARCH_INPUT, ShellDialog, ThemeChoice, ToolbarFit,
};
use crate::theme::{fonts, metrics, styles};
use crate::tools::{self, Category, Focus, TOOLS, ToolId};
use crate::ui::dropdown::drop_down;
use crate::ui::icons::{Icon, glyph, icon_button};
use crate::worker::Operation;

/// Height of the menu bar.
pub const MENU_BAR_HEIGHT: f32 = 40.0;

/// One entry of a menu. `message: None` shows the entry disabled.
pub struct Entry {
    pub label: String,
    pub shortcut: Option<String>,
    pub message: Option<Message>,
    /// Radio-style mark (theme entries).
    pub checked: Option<bool>,
}

pub enum Item {
    Entry(Entry),
    Separator,
}

fn entry(label: impl Into<String>, shortcut: Option<&str>, message: Option<Message>) -> Item {
    Item::Entry(Entry {
        label: label.into(),
        shortcut: shortcut.map(|s| format!("{MOD}+{s}")),
        message,
        checked: None,
    })
}

fn plain(label: impl Into<String>, shortcut: Option<&str>, message: Option<Message>) -> Item {
    Item::Entry(Entry {
        label: label.into(),
        shortcut: shortcut.map(str::to_string),
        message,
        checked: None,
    })
}

/// The entries of `menu` in the current state. Every entry performs a real action; entries
/// that cannot run now are shown disabled rather than hidden, so the menus stay stable.
pub fn items(app: &App, menu: MenuId) -> Vec<Item> {
    let idle = app.running.is_none() && !app.loading_file;
    let can_run = idle && !app.input_is_empty();
    let has_output = app.output.is_some();
    let when = |ok: bool, m: Message| ok.then_some(m);
    match menu {
        MenuId::File => vec![
            entry("New", Some("N"), when(idle, Message::NewRequested)),
            entry("Open…", Some("O"), when(idle, Message::OpenRequested)),
            Item::Separator,
            entry(
                "Save output as…",
                Some("S"),
                when(idle && has_output, Message::SaveRequested),
            ),
            Item::Separator,
            plain("Exit", None, Some(Message::ExitRequested)),
        ],
        MenuId::Edit => vec![
            plain(
                "Paste (replace input)",
                None,
                when(idle, Message::PasteRequested),
            ),
            entry(
                "Copy output",
                Some("Shift+C"),
                when(has_output, Message::CopyOutput),
            ),
            plain("Select all input", None, Some(Message::SelectAllInput)),
            Item::Separator,
            entry(
                "Find…",
                Some("F"),
                when(app.large_input.is_none(), Message::FindOpen(false)),
            ),
            plain(
                "Replace…",
                Some(crate::shortcuts::REPLACE_KEYS),
                when(app.large_input.is_none(), Message::FindOpen(true)),
            ),
        ],
        MenuId::View => {
            let mut v = vec![
                entry("Search tools", Some("K"), Some(Message::FocusSearch)),
                entry(
                    if app.shell.sidebar_open() {
                        "Collapse sidebar"
                    } else {
                        "Expand sidebar"
                    },
                    Some("B"),
                    Some(Message::ToggleSidebar),
                ),
                Item::Separator,
                plain(
                    "Output as text",
                    None,
                    Some(Message::ShowPane(RightPane::Output)),
                ),
                plain(
                    "Input as tree",
                    None,
                    when(
                        can_run || app.tree.is_some(),
                        Message::ShowPane(RightPane::Tree),
                    ),
                ),
                Item::Separator,
            ];
            v.extend(ThemeChoice::ALL.map(|choice| {
                Item::Entry(Entry {
                    label: format!("Theme: {choice}"),
                    shortcut: None,
                    message: Some(Message::ThemeSelected(choice)),
                    checked: Some(app.theme == choice),
                })
            }));
            v
        }
        MenuId::Tools => vec![
            entry(
                "Format",
                Some("Shift+F"),
                when(can_run, Message::Run(Operation::Format)),
            ),
            entry(
                "Minify",
                Some("Shift+M"),
                when(can_run, Message::Run(Operation::Minify)),
            ),
            entry(
                "Validate",
                Some("Shift+L"),
                when(can_run, Message::Run(Operation::Validate)),
            ),
            entry(
                format!("Convert to {}", app.settings.target.display_name()),
                Some("Shift+E"),
                when(can_run, Message::Run(Operation::Convert)),
            ),
            Item::Separator,
            // The query needs its expression field: open the JSONPath workspace.
            plain(
                "JSONPath query…",
                None,
                Some(Message::SelectTool(ToolId::JsonPath)),
            ),
            plain(
                "Tree view of the input",
                None,
                when(can_run, Message::ShowTree),
            ),
            plain(
                "Compare with file…",
                None,
                when(can_run, Message::CompareFileRequested),
            ),
            plain(
                "Compare with clipboard",
                None,
                when(can_run, Message::CompareClipboardRequested),
            ),
            Item::Separator,
            plain(
                "Cancel running operation",
                Some("Esc"),
                when(app.running.is_some(), Message::Cancel),
            ),
        ],
        MenuId::Help => std::iter::once(plain(
            "Keyboard shortcuts",
            None,
            Some(Message::ShowDialog(ShellDialog::Shortcuts)),
        ))
        .chain(
            HelpItem::ALL
                .map(|item| plain(item.to_string(), None, Some(Message::HelpSelected(item)))),
        )
        .collect(),
        MenuId::Convert | MenuId::Generate => TOOLS
            .iter()
            .filter_map(|t| match (menu, t.focus) {
                (MenuId::Convert, Focus::Convert(f)) | (MenuId::Generate, Focus::Generate(f))
                    if app.targets.contains(&f) =>
                {
                    Some(plain(t.name, None, when(can_run, Message::ConvertTo(f))))
                }
                _ => None,
            })
            .collect(),
        MenuId::More => {
            // What the narrow Formatter toolbar does not show itself.
            let mut v = Vec::new();
            if app.shell.toolbar_fit() == ToolbarFit::Minimal {
                v.push(entry(
                    "Minify",
                    Some("Shift+M"),
                    when(can_run, Message::Run(Operation::Minify)),
                ));
                v.push(entry(
                    "Validate",
                    Some("Shift+L"),
                    when(can_run, Message::Run(Operation::Validate)),
                ));
                v.push(Item::Separator);
            }
            for id in [MenuId::Convert, MenuId::Generate] {
                v.extend(items(app, id));
                v.push(Item::Separator);
            }
            v.extend(items(app, MenuId::Compare));
            v
        }
        MenuId::Compare => vec![
            plain(
                "Compare with file…",
                None,
                when(can_run, Message::CompareFileRequested),
            ),
            plain(
                "Compare with clipboard",
                None,
                when(can_run, Message::CompareClipboardRequested),
            ),
        ],
    }
}

/// The panel of an open menu.
fn panel(items: Vec<Item>) -> Element<'static, Message> {
    let column = items
        .into_iter()
        .fold(column![].spacing(2), |col, item| match item {
            Item::Separator => {
                col.push(container(rule::horizontal(1).style(styles::separator)).padding([4, 4]))
            }
            Item::Entry(e) => {
                let mark: Element<'_, Message> = match e.checked {
                    Some(true) => glyph(Icon::Check, metrics::ICON).into(),
                    _ => Space::new().width(metrics::ICON).into(),
                };
                let shortcut = e.shortcut.unwrap_or_default();
                let label = row![
                    mark,
                    text(e.label).size(metrics::TEXT_BODY).width(Length::Fill),
                    text(shortcut).size(metrics::TEXT_SMALL),
                ]
                .spacing(metrics::SPACE_S)
                .align_y(Alignment::Center);
                col.push(
                    button(label)
                        .width(Length::Fill)
                        .padding([6, 10])
                        .style(styles::menu_item)
                        .on_press_maybe(e.message.map(|m| Message::MenuAction(Box::new(m)))),
                )
            }
        });
    container(column)
        .padding(4)
        .width(280)
        .style(styles::dialog)
        .into()
}

/// `control` with the menu `id` attached; the menu is built only while it is open.
pub fn with_menu<'a>(
    app: &'a App,
    id: MenuId,
    control: Element<'a, Message>,
) -> Element<'a, Message> {
    let open = app.shell.open_menu == Some(id);
    let menu: Element<'a, Message> = if open {
        panel(items(app, id))
    } else {
        Space::new().into()
    };
    drop_down(control, menu, open, Message::CloseMenus).into()
}

pub fn menu_bar(app: &App) -> Element<'_, Message> {
    let brand = row![
        glyph(Icon::Braces, metrics::ICON_LARGE).style(styles::text_accent),
        text("SyntaxDesk").size(16).font(fonts::UI_SEMIBOLD),
    ]
    .spacing(metrics::SPACE_S)
    .align_y(Alignment::Center);
    let menus = MenuId::BAR.iter().fold(row![].spacing(2), |r, &id| {
        let open = app.shell.open_menu == Some(id);
        let title = button(text(id.label()).size(metrics::TEXT_BODY))
            .padding([5, 10])
            .style(styles::menu_title(open))
            .on_press(Message::ToggleMenu(id));
        r.push(with_menu(app, id, title.into()))
    });
    let dark = app.tokens().is_dark;
    let theme_button = icon_button(
        if dark { Icon::Sun } else { Icon::Moon },
        if dark {
            "Switch to Cloud Light"
        } else {
            "Switch to Midnight Dark"
        },
        Some(Message::ToggleTheme),
    );
    container(
        row![
            brand,
            container(rule::vertical(1).style(styles::separator)).height(20),
            menus,
            Space::new().width(Length::Fill),
            theme_button,
        ]
        .spacing(metrics::SPACE_M)
        .align_y(Alignment::Center),
    )
    .height(MENU_BAR_HEIGHT)
    .padding([0, 12])
    .center_y(MENU_BAR_HEIGHT)
    .style(styles::menu_bar)
    .into()
}

fn tool_row(app: &App, tool: &'static tools::Tool) -> Element<'static, Message> {
    let active = app.shell.tool == tool.id;
    button(
        row![
            glyph(tool.icon, metrics::ICON),
            text(tool.name).size(metrics::TEXT_BODY).font(if active {
                fonts::UI_SEMIBOLD
            } else {
                fonts::UI
            }),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding([7, 10])
    .style(styles::sidebar_item(active))
    .on_press(Message::SelectTool(tool.id))
    .into()
}

fn nav_row(
    icon: Icon,
    label: &'static str,
    extra: Option<String>,
    message: Message,
) -> Element<'static, Message> {
    let mut content = row![
        glyph(icon, metrics::ICON),
        text(label).size(metrics::TEXT_BODY).width(Length::Fill),
    ]
    .spacing(10)
    .align_y(Alignment::Center);
    if let Some(extra) = extra {
        content = content.push(
            text(extra)
                .size(metrics::TEXT_SMALL)
                .style(styles::text_muted),
        );
    }
    button(content)
        .width(Length::Fill)
        .padding([7, 10])
        .style(styles::sidebar_item(false))
        .on_press(message)
        .into()
}

/// The application-level actions at the foot of the sidebar.
const FOOTER: [(Icon, &str, Message); 3] = [
    (
        Icon::Settings,
        "Settings",
        Message::ShowDialog(ShellDialog::Settings),
    ),
    (
        Icon::RefreshCw,
        "Check for Updates",
        Message::HelpSelected(HelpItem::CheckForUpdates),
    ),
    (
        Icon::Info,
        "About SyntaxDesk",
        Message::HelpSelected(HelpItem::About),
    ),
];

pub fn sidebar(app: &App) -> Element<'_, Message> {
    if !app.shell.sidebar_open() {
        return rail(app);
    }
    let search = text_input("Search tools…", &app.shell.search)
        .id(SEARCH_INPUT)
        .on_input(Message::SearchChanged)
        .on_submit(Message::SearchSubmitted)
        .icon(text_input::Icon {
            font: crate::ui::icons::FONT,
            code_point: Icon::Search.codepoint(),
            size: Some(metrics::ICON.into()),
            spacing: 8.0,
            side: text_input::Side::Left,
        })
        .size(metrics::TEXT_BODY)
        .padding([7, 10])
        .style(styles::text_field);
    // The shortcut hint inside the empty field, as in UI2 (assets/design/). Hidden while the
    // user types so it never covers the query; clicks pass through to the field.
    let search: Element<'_, Message> = if app.shell.search.is_empty() {
        stack![
            search,
            container(
                text(format!("{MOD}+K"))
                    .size(metrics::TEXT_SMALL)
                    .style(styles::text_muted)
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding([0, 10])
            .align_right(Length::Fill)
            .center_y(Length::Fill),
        ]
        .into()
    } else {
        search.into()
    };
    let search_row = row![
        tip(
            search,
            format!("Search tools ({MOD}+K); Enter opens the first match")
        ),
        icon_button(
            Icon::PanelLeftClose,
            "Collapse sidebar (Cmd/Ctrl+B)",
            Some(Message::ToggleSidebar)
        ),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    let mut list = column![].spacing(2);
    let mut any = false;
    for category in Category::ALL {
        let matches: Vec<_> = tools::search(&app.shell.search)
            .filter(|t| t.category == category)
            .collect();
        if matches.is_empty() {
            continue;
        }
        any = true;
        let open = app.shell.category_open(category);
        let header = button(
            row![
                text(category.label().to_uppercase())
                    .size(metrics::TEXT_CATEGORY)
                    .font(fonts::UI_SEMIBOLD)
                    .width(Length::Fill),
                glyph(
                    if open {
                        Icon::ChevronUp
                    } else {
                        Icon::ChevronDown
                    },
                    metrics::TEXT_SMALL
                ),
            ]
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding([10, 10])
        .style(styles::tab(false))
        .on_press(Message::ToggleCategory(category));
        list = list.push(header);
        if open {
            for tool in matches {
                list = list.push(tool_row(app, tool));
            }
        }
    }
    if !any {
        list = list.push(
            container(
                text("No tools match the search.")
                    .size(metrics::TEXT_SMALL)
                    .style(styles::text_muted),
            )
            .padding([8, 10]),
        );
    }

    let version = format!("v{}", env!("CARGO_PKG_VERSION"));
    let mut footer = column![rule::horizontal(1).style(styles::separator)].spacing(2);
    for (i, (icon, label, message)) in FOOTER.into_iter().enumerate() {
        let extra = (i == FOOTER.len() - 1).then(|| version.clone());
        footer = footer.push(nav_row(icon, label, extra, message));
    }

    container(
        column![
            search_row,
            scrollable(list)
                .height(Length::Fill)
                .style(styles::scroll_area),
            footer,
        ]
        .spacing(metrics::SPACE_S),
    )
    .width(metrics::SIDEBAR_WIDTH)
    .height(Length::Fill)
    .padding(metrics::SPACE_S)
    .style(styles::sidebar)
    .into()
}

/// A square button of the collapsed sidebar, named by its tooltip.
fn rail_button(
    icon: Icon,
    label: String,
    active: bool,
    message: Message,
) -> Element<'static, Message> {
    let b = button(
        container(glyph(icon, metrics::ICON))
            .center_x(metrics::CONTROL_HEIGHT)
            .center_y(metrics::CONTROL_HEIGHT),
    )
    .padding(0)
    .style(styles::sidebar_item(active))
    .on_press(message);
    tooltip(
        b,
        container(text(label).size(metrics::TEXT_SMALL))
            .padding([4, 8])
            .style(styles::tooltip),
        tooltip::Position::Right,
    )
    .gap(6)
    .into()
}

/// The collapsed sidebar: one icon per tool, named by tooltips.
fn rail(app: &App) -> Element<'_, Message> {
    let mut tools = column![]
        .spacing(2)
        .width(Length::Fill)
        .align_x(Alignment::Center);
    for tool in &TOOLS {
        tools = tools.push(rail_button(
            tool.icon,
            tool.name.to_string(),
            app.shell.tool == tool.id,
            Message::SelectTool(tool.id),
        ));
    }
    let mut footer = column![rule::horizontal(1).style(styles::separator)]
        .spacing(2)
        .align_x(Alignment::Center);
    for (icon, label, message) in FOOTER {
        footer = footer.push(rail_button(icon, label.to_string(), false, message));
    }
    container(
        column![
            rail_button(
                Icon::PanelLeftOpen,
                format!("Expand sidebar ({MOD}+B)"),
                false,
                Message::ToggleSidebar
            ),
            rail_button(
                Icon::Search,
                format!("Search tools ({MOD}+K)"),
                false,
                Message::FocusSearch
            ),
            rule::horizontal(1).style(styles::separator),
            // A thin scrollbar at the rail's edge, in the 8 px gutter beside the 32 px buttons: the
            // default 10 px bar covered the icons when the list overflows (640 x 420 window).
            scrollable(tools)
                .width(Length::Fill)
                .height(Length::Fill)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(3)
                        .scroller_width(3)
                        .margin(1),
                ))
                .style(styles::scroll_area),
            footer,
        ]
        .spacing(metrics::SPACE_XS)
        .align_x(Alignment::Center),
    )
    .width(metrics::SIDEBAR_RAIL_WIDTH)
    .height(Length::Fill)
    .padding([metrics::SPACE_S, 0.0])
    .style(styles::sidebar)
    .into()
}
