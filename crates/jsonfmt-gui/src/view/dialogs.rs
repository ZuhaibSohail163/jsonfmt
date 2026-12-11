//! Modal dialogs: confirmations, About / update check (Task 1063), Settings and Keyboard
//! shortcuts. Shown over a dimmed, inert workspace.

use iced::widget::{
    Space, button, checkbox, column, container, pick_list, row, rule, scrollable, text,
};
use iced::{Alignment, Element, Length};
use jsonfmt_core::CsvFormulaPolicy;
use jsonfmt_core::domain::update::{
    InstallMethod, RELEASE_PAGE_PREFIX, Release, ReleaseChannel, Shell, TerminalUpdate,
    UPDATE_GUIDE, UpdateCheckError, UpdateReport,
};

use super::workspace::{FormulaLabel, indent_control};
use crate::app::{
    App, Confirm, Message, ShellDialog, ThemeChoice, UpdateCheck, UpdateDialog, UpdateFailure,
};
use crate::theme::{fonts, metrics, styles};
use crate::ui::icons::{Icon, glyph};

fn frame<'a>(body: impl Into<Element<'a, Message>>, width: f32) -> Element<'a, Message> {
    container(body)
        .padding(metrics::SPACE_XL)
        .max_width(width)
        .style(styles::dialog)
        .into()
}

fn title<'a>(s: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(s).size(18).font(fonts::UI_SEMIBOLD)
}

fn hint<'a>(s: impl text::IntoFragment<'a>) -> iced::widget::Text<'a> {
    text(s).size(metrics::TEXT_SMALL).style(styles::text_muted)
}

fn secondary(label: &'static str, message: Message) -> button::Button<'static, Message> {
    button(text(label).size(metrics::TEXT_BODY))
        .padding([7, 14])
        .style(styles::button_secondary)
        .on_press(message)
}

fn primary(label: &'static str, message: Message) -> button::Button<'static, Message> {
    button(text(label).size(metrics::TEXT_BODY))
        .padding([7, 14])
        .style(styles::button_primary)
        .on_press(message)
}

pub fn confirm(c: &Confirm) -> Element<'static, Message> {
    let (prompt, accept) = c.prompt();
    frame(
        column![
            text(prompt).size(16),
            row![
                primary(accept, Message::ConfirmAccepted),
                secondary("Cancel", Message::ConfirmDismissed),
            ]
            .spacing(10),
            hint("Enter confirms, Esc cancels."),
        ]
        .spacing(14),
        480.0,
    )
}

/// The About / update dialog (Task 1063): a software-update style summary with the result, the
/// installed and latest versions, and links. Release notes are never shown (they stay on the
/// GitHub release page), and nothing is downloaded, installed or run by the dialog.
pub fn update_dialog(d: &UpdateDialog) -> Element<'_, Message> {
    let model = update_model(d);
    let mut body = column![heading(model.icon, model.tone, model.title, model.subtitle)]
        .spacing(metrics::SPACE_L);
    let mut content = column![].spacing(metrics::SPACE_M);
    for block in model.blocks {
        content = content.push(match block {
            Block::Text(s) => text(s).size(metrics::TEXT_BODY).into(),
            Block::Hint(s) => hint(s).into(),
            Block::Error(s) => text(s)
                .size(metrics::TEXT_BODY)
                .style(styles::text_error)
                .into(),
            Block::Strong(s) => text(s)
                .size(metrics::TEXT_BODY)
                .font(fonts::UI_SEMIBOLD)
                .into(),
            Block::Versions {
                installed,
                method,
                latest,
                note,
            } => versions(installed, method, latest, note),
            Block::Command(c) => command_block(c),
            Block::Steps(steps) => {
                let mut list = column![].spacing(6);
                for (i, step) in steps.into_iter().enumerate() {
                    list = list.push(text(format!("{}. {step}", i + 1)).size(13));
                }
                scrollable(list)
                    .height(Length::Shrink)
                    .style(styles::scroll_area)
                    .into()
            }
            Block::Prereleases => prereleases(d),
        });
    }
    body = body.push(content);
    if let Some((notice, is_error)) = &d.notice {
        let notice = text(notice.as_str()).size(metrics::TEXT_SMALL);
        body = body.push(if *is_error {
            notice.style(styles::text_error)
        } else {
            notice.style(styles::text_success)
        });
    }
    let mut actions = row![].spacing(metrics::SPACE_S);
    for (label, message, is_primary) in model.buttons {
        actions = actions.push(if is_primary {
            primary(label, message)
        } else {
            secondary(label, message)
        });
    }
    frame(body.push(actions.wrap().vertical_spacing(8)), 520.0)
}

/// What the update dialog shows, independent of widgets (tested in `view/tests.rs`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct UpdateModel {
    pub icon: Icon,
    pub tone: Tone,
    pub title: String,
    pub subtitle: String,
    pub blocks: Vec<Block>,
    /// Label, message, primary; in reading order (the primary action last).
    pub buttons: Vec<(&'static str, Message, bool)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    Accent,
    Success,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Block {
    Text(String),
    Hint(String),
    Error(String),
    Strong(String),
    Versions {
        installed: String,
        /// How the running copy was installed (shown under its version).
        method: String,
        latest: String,
        note: Option<String>,
    },
    Command(String),
    Steps(Vec<String>),
    Prereleases,
}

const PRIVACY: &str = "Checking for updates contacts api.github.com over HTTPS, only when you \
    ask. Your documents are never sent, and nothing is downloaded or installed automatically.";

pub(crate) fn update_model(d: &UpdateDialog) -> UpdateModel {
    let close = |label| (label, Message::UpdateDialogClosed, false);
    let model = |icon, tone, title: &str, subtitle: &str, blocks, buttons| UpdateModel {
        icon,
        tone,
        title: title.to_string(),
        subtitle: subtitle.to_string(),
        blocks,
        buttons,
    };
    match &d.check {
        UpdateCheck::NotChecked => model(
            Icon::Braces,
            Tone::Accent,
            &format!("SyntaxDesk {}", env!("CARGO_PKG_VERSION")),
            "The developer's desktop toolkit.",
            vec![Block::Hint(PRIVACY.into()), Block::Prereleases],
            vec![
                close("Close"),
                ("Check for updates", Message::UpdateCheckRequested, true),
            ],
        ),
        UpdateCheck::Checking => model(
            Icon::Loader,
            Tone::Accent,
            "Checking for updates…",
            "Asking GitHub for the latest SyntaxDesk release.",
            vec![Block::Hint(PRIVACY.into())],
            vec![close("Cancel")],
        ),
        UpdateCheck::Failed(failure) => model(
            Icon::TriangleAlert,
            Tone::Warning,
            failure_title(failure),
            "SyntaxDesk could not check for updates. Everything else keeps working offline.",
            vec![Block::Error(sentence(&failure.to_string()))],
            vec![
                close("Close"),
                ("Try again", Message::UpdateCheckRequested, true),
            ],
        ),
        UpdateCheck::Done(report) => match report.available() {
            Some(release) if d.instructions => instructions(report, release),
            Some(release) => model(
                Icon::RefreshCw,
                Tone::Accent,
                "A new update is available",
                "A newer version of SyntaxDesk is ready to download.",
                vec![
                    Block::Versions {
                        installed: report.current.to_string(),
                        method: sentence_case(report.installation.method.label()),
                        latest: release.version.to_string(),
                        note: release_note(release),
                    },
                    Block::Text(
                        "Update using the supported terminal command or download the latest \
                         version from our official GitHub Releases page."
                            .into(),
                    ),
                ],
                vec![
                    close("Later"),
                    (
                        "Update instructions",
                        Message::UpdateInstructions(true),
                        false,
                    ),
                    (
                        "Open GitHub Releases",
                        Message::UpdateOpenLink(release.url.clone()),
                        true,
                    ),
                ],
            ),
            None if report.latest.is_none() => model(
                Icon::Info,
                Tone::Accent,
                "No releases yet",
                "No SyntaxDesk release has been published on this channel.",
                vec![Block::Strong(version_line(report))],
                vec![
                    close("Close"),
                    (
                        "Open GitHub Releases",
                        Message::UpdateOpenLink(RELEASE_PAGE_PREFIX.to_string()),
                        true,
                    ),
                ],
            ),
            None => model(
                Icon::CircleCheck,
                Tone::Success,
                "You're up to date",
                "You're running the latest version of SyntaxDesk.",
                vec![Block::Strong(version_line(report))],
                vec![("OK", Message::UpdateDialogClosed, true)],
            ),
        },
    }
}

/// The update instructions for this platform and installation method ([`TerminalUpdate`]):
/// only documented mechanisms, and nothing is run.
fn instructions(report: &UpdateReport, release: &Release) -> UpdateModel {
    let method = report.installation.method;
    let back = ("Back", Message::UpdateInstructions(false), false);
    let releases = |primary| {
        (
            "Open GitHub Releases",
            Message::UpdateOpenLink(release.url.clone()),
            primary,
        )
    };
    let guide = |primary| {
        (
            "Installation guide",
            Message::UpdateOpenLink(UPDATE_GUIDE.to_string()),
            primary,
        )
    };
    let (blocks, buttons) = match report.terminal_update() {
        Some(TerminalUpdate::Script { command, shell }) => (
            vec![
                Block::Text(format!(
                    "Close SyntaxDesk, then run this command in {}. It downloads SyntaxDesk {}, \
                     checks its signature and checksum, and updates this installation.",
                    match shell {
                        Shell::PowerShell => "PowerShell",
                        Shell::Posix => "a terminal",
                    },
                    release.version
                )),
                Block::Command(command.to_string()),
                Block::Hint(
                    "To read the script before running it, follow the installation guide.".into(),
                ),
            ],
            vec![back, guide(false), releases(true)],
        ),
        Some(TerminalUpdate::PackageManager { command }) => (
            vec![
                Block::Text(format!(
                    "This copy is managed by {}. Update it with:",
                    method.label()
                )),
                Block::Command(command),
            ],
            vec![back, releases(true)],
        ),
        Some(TerminalUpdate::AfterDownload { file, command }) => (
            vec![
                Block::Text(format!(
                    "Download {file} from GitHub Releases, then install it with:"
                )),
                Block::Command(command),
                Block::Hint(
                    "Check the download against SHA256SUMS on the release page first.".into(),
                ),
            ],
            vec![back, releases(true)],
        ),
        Some(TerminalUpdate::SeeGuide) => (
            vec![Block::Text(
                "SyntaxDesk can't tell how this copy was installed. The installation guide \
                 explains how to update each kind of installation; the latest version is on \
                 GitHub Releases."
                    .into(),
            )],
            vec![back, releases(false), guide(true)],
        ),
        Some(TerminalUpdate::Download | TerminalUpdate::Rebuild) | None => (
            vec![
                Block::Text(
                    "There is no terminal command for this installation. Update it this way:"
                        .into(),
                ),
                Block::Steps(report.steps.clone()),
            ],
            vec![
                back,
                ("Copy link", Message::UpdateCopy(release.url.clone()), false),
                releases(true),
            ],
        ),
    };
    UpdateModel {
        icon: Icon::Info,
        tone: Tone::Accent,
        title: "Update instructions".into(),
        subtitle: installed_with(method).into(),
        blocks,
        buttons,
    }
}

/// Dialog header: a status icon tile, the title and one line of explanation.
fn heading<'a>(
    icon: Icon,
    tone: Tone,
    title_text: String,
    subtitle: String,
) -> Element<'a, Message> {
    let glyph = glyph(icon, 22.0).style(match tone {
        Tone::Accent => styles::text_accent,
        Tone::Success => styles::icon_success,
        Tone::Warning => styles::icon_warning,
    });
    row![
        container(glyph)
            .center_x(44)
            .center_y(44)
            .style(styles::icon_tile),
        column![
            title(title_text),
            text(subtitle)
                .size(metrics::TEXT_BODY)
                .style(styles::text_muted)
        ]
        .spacing(2),
    ]
    .spacing(metrics::SPACE_M)
    .align_y(Alignment::Center)
    .into()
}

fn prereleases(d: &UpdateDialog) -> Element<'_, Message> {
    let c = checkbox(d.include_prereleases)
        .label("Include pre-releases")
        .text_size(metrics::TEXT_BODY)
        .style(styles::check_box);
    if d.check == UpdateCheck::Checking {
        c.into()
    } else {
        c.on_toggle(Message::UpdatePrereleasesToggled).into()
    }
}

/// "Pre-release" and the publication date under the latest version.
fn release_note(release: &Release) -> Option<String> {
    let date = release
        .published
        .as_deref()
        .map(|p| format!("Published {}", p.get(..10).unwrap_or(p)));
    match (release.prerelease, date) {
        (true, Some(d)) => Some(format!("Pre-release · {d}")),
        (true, None) => Some("Pre-release".into()),
        (false, d) => d,
    }
}

/// Installed → latest, side by side.
fn versions<'a>(
    installed: String,
    method: String,
    latest: String,
    note: Option<String>,
) -> Element<'a, Message> {
    let mut latest_cell = column![
        hint("Latest"),
        text(latest)
            .size(16)
            .font(fonts::UI_SEMIBOLD)
            .style(styles::text_accent)
    ]
    .spacing(2)
    .width(Length::Fill);
    if let Some(note) = note {
        latest_cell = latest_cell.push(hint(note));
    }
    container(
        row![
            column![
                hint("Installed"),
                text(installed).size(16).font(fonts::UI_SEMIBOLD),
                hint(method),
            ]
            .spacing(2)
            .width(Length::Fill),
            glyph(Icon::ChevronRight, metrics::ICON).style(styles::text_muted),
            Space::new().width(metrics::SPACE_M),
            latest_cell,
        ]
        .spacing(metrics::SPACE_S)
        .align_y(Alignment::Center),
    )
    .padding([metrics::SPACE_M, metrics::SPACE_L])
    .style(styles::code_block)
    .into()
}

fn version_line(report: &UpdateReport) -> String {
    let channel = match report.channel {
        ReleaseChannel::Stable => "",
        ReleaseChannel::Prerelease => " · pre-releases included",
    };
    format!("Version {}{channel}", report.current)
}

/// The title of a failed check: connection, GitHub, release data, or a bug (ADR 0010).
fn failure_title(failure: &UpdateFailure) -> &'static str {
    match failure {
        UpdateFailure::Check(UpdateCheckError::Offline(_) | UpdateCheckError::Timeout) => {
            "Couldn't connect to GitHub"
        }
        UpdateFailure::Check(UpdateCheckError::RateLimited | UpdateCheckError::Network(_)) => {
            "GitHub couldn't answer the update check"
        }
        UpdateFailure::Check(UpdateCheckError::BadResponse(_)) => {
            "The release information couldn't be read"
        }
        UpdateFailure::Crashed => "The update check stopped unexpectedly",
    }
}

/// `s` with a capital first letter.
fn sentence_case(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `s` with a capital first letter and a final period.
fn sentence(s: &str) -> String {
    let mut chars = s.chars();
    let mut out: String = match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    };
    if !out.ends_with(['.', '!', '?']) {
        out.push('.');
    }
    out
}

/// A command to run, with its Copy button.
fn command_block<'a>(command: String) -> Element<'a, Message> {
    row![
        container(text(command.clone()).size(13).font(fonts::MONO))
            .padding([metrics::SPACE_S, metrics::SPACE_M])
            .width(Length::Fill)
            .style(styles::code_block),
        button(
            row![
                glyph(Icon::Copy, metrics::ICON),
                text("Copy command").size(metrics::TEXT_BODY)
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        )
        .padding([7, 12])
        .style(styles::button_secondary)
        .on_press(Message::UpdateCopy(command)),
    ]
    .spacing(metrics::SPACE_S)
    .align_y(Alignment::Center)
    .into()
}

/// The platform and installation method, for the instructions header.
fn installed_with(method: InstallMethod) -> &'static str {
    match method {
        InstallMethod::WindowsInstaller => "Windows · installed with the SyntaxDesk installer",
        InstallMethod::WindowsPortable => "Windows · portable copy",
        InstallMethod::LinuxDeb => "Linux · Debian package",
        InstallMethod::LinuxPortable => "Linux · portable copy",
        InstallMethod::MacApp => "macOS · app",
        InstallMethod::HomebrewCask | InstallMethod::HomebrewFormula => "macOS · Homebrew",
        InstallMethod::WinGet => "Windows · WinGet",
        InstallMethod::Development => "Development build",
        InstallMethod::CliArchive | InstallMethod::Unknown => "Installation method not detected",
    }
}

fn setting<'a>(
    label: &'static str,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        text(label)
            .size(metrics::TEXT_BODY)
            .width(Length::Fixed(170.0)),
        control.into()
    ]
    .spacing(metrics::SPACE_M)
    .align_y(Alignment::Center)
    .into()
}

pub fn shell_dialog(app: &App, dialog: ShellDialog) -> Element<'_, Message> {
    match dialog {
        ShellDialog::Settings => settings(app),
        ShellDialog::Shortcuts => shortcuts(),
    }
}

fn drop<'a, T, L, V>(
    list: pick_list::PickList<'a, T, L, V, Message>,
) -> pick_list::PickList<'a, T, L, V, Message>
where
    T: ToString + PartialEq + Clone,
    L: std::borrow::Borrow<[T]> + 'a,
    V: std::borrow::Borrow<T> + 'a,
{
    list.text_size(metrics::TEXT_BODY)
        .padding([6, 10])
        .width(Length::Fixed(220.0))
        .style(styles::drop_down)
        .menu_style(styles::drop_down_menu)
}

fn settings(app: &App) -> Element<'_, Message> {
    frame(
        column![
            title("Settings"),
            setting(
                "Theme",
                drop(pick_list(
                    ThemeChoice::ALL,
                    Some(app.theme),
                    Message::ThemeSelected
                ))
            ),
            setting("Indentation", indent_control(app)),
            setting(
                "Sort keys",
                checkbox(app.settings.sort_keys)
                    .label("Sort object keys (A–Z)")
                    .text_size(metrics::TEXT_BODY)
                    .style(styles::check_box)
                    .on_toggle(Message::SortKeysToggled)
            ),
            setting(
                "CSV formula safety",
                drop(pick_list(
                    CsvFormulaPolicy::ALL.map(FormulaLabel),
                    Some(FormulaLabel(app.settings.csv_formula)),
                    |p| Message::CsvFormulaSelected(p.0)
                ))
            ),
            rule::horizontal(1).style(styles::separator),
            hint(remembered(app)),
            row![
                secondary("Reset to defaults", Message::ResetPreferences),
                Space::new().width(Length::Fill),
                secondary("Close", Message::CloseDialog)
            ],
        ]
        .spacing(14),
        520.0,
    )
}

fn shortcuts() -> Element<'static, Message> {
    let mut table = column![].spacing(6);
    for (keys, action) in crate::shortcuts::TABLE {
        table = table.push(
            row![
                text(keys)
                    .size(metrics::TEXT_BODY)
                    .font(fonts::MONO)
                    .width(Length::Fixed(180.0)),
                text(action).size(metrics::TEXT_BODY),
            ]
            .spacing(metrics::SPACE_M),
        );
    }
    frame(
        column![
            title("Keyboard shortcuts"),
            hint("Cmd on macOS, Ctrl on Windows and Linux."),
            table,
            row![
                Space::new().width(Length::Fill),
                secondary("Close", Message::CloseDialog)
            ],
        ]
        .spacing(14),
        520.0,
    )
}

/// Where the settings are remembered, or that they are not.
fn remembered(app: &App) -> String {
    match &app.prefs.path {
        Some(path) => format!(
            "SyntaxDesk remembers these settings, the sidebar and the panel split in {}. \
             Documents, file names and clipboard contents are never stored.",
            path.display()
        ),
        None => "These settings apply until you close SyntaxDesk (no per-user settings \
                 folder was found)."
            .to_string(),
    }
}
