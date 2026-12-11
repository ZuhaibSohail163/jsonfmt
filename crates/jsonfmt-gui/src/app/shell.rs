//! State of the SyntaxDesk application shell (ADR 0015): selected tool, sidebar, menus, window
//! size and the split between the input and output panels. Plain data and pure functions; the
//! transitions live in `App::update`, so tests drive them without a window.

use iced::Size;
use iced::theme::Mode;
use iced::widget::pane_grid::{self, Axis, Configuration};

use crate::tools::{Category, ToolId};

/// Widget id of the tool search box (focused by Cmd/Ctrl+K).
pub const SEARCH_INPUT: &str = "syntaxdesk-tool-search";

/// Smallest window the layout is designed and checked for (approved 640×420).
pub const MIN_WINDOW: Size = Size::new(640.0, 420.0);
/// Size of a new window.
pub const DEFAULT_WINDOW: Size = Size::new(1280.0, 800.0);
/// Below this window width the sidebar collapses to its icon rail by itself.
pub const AUTO_COLLAPSE_WIDTH: f32 = 960.0;
/// Below this workspace width the input and output panels are stacked.
pub const STACK_WIDTH: f32 = 760.0;
/// Below this window height the workspace header is reduced to one line.
pub const COMPACT_HEIGHT: f32 = 600.0;
/// Workspace width the Formatter needs for its full UI2 toolbar; below it the Convert, Generate
/// and Compare menus move into "More".
pub const FULL_TOOLBAR_WIDTH: f32 = 900.0;
/// Below this workspace width Minify and Validate move into "More" as well.
pub const QUICK_ACTIONS_WIDTH: f32 = 720.0;
/// Limits of the input/output split, so neither panel can be dragged away.
pub const SPLIT_MIN: f32 = 0.25;
pub const SPLIT_MAX: f32 = 0.75;

/// The two panels of the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Input,
    Output,
}

/// Menus of the menu bar and the toolbar. One can be open at a time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuId {
    File,
    Edit,
    View,
    Tools,
    Help,
    Convert,
    Generate,
    Compare,
    /// Overflow of the Formatter toolbar in narrow workspaces.
    More,
}

impl MenuId {
    pub const BAR: [MenuId; 5] = [Self::File, Self::Edit, Self::View, Self::Tools, Self::Help];

    pub fn label(self) -> &'static str {
        match self {
            Self::File => "File",
            Self::Edit => "Edit",
            Self::View => "View",
            Self::Tools => "Tools",
            Self::Help => "Help",
            Self::Convert => "Convert",
            Self::Generate => "Generate",
            Self::Compare => "Compare",
            Self::More => "More",
        }
    }
}

/// How much of a toolbar is shown directly; the rest is in the "More" menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarFit {
    /// Every control.
    Full,
    /// Convert, Generate and Compare are in "More".
    Overflow,
    /// Only the primary action and the options; the other actions are in "More".
    Minimal,
}

/// Dialogs of the shell (the update dialog and confirmations have their own state).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellDialog {
    Settings,
    Shortcuts,
}

#[derive(Debug)]
pub struct Shell {
    pub tool: ToolId,
    /// Text of the tool search box.
    pub search: String,
    pub collapsed: Vec<Category>,
    /// The user's choice for wide windows (Cmd/Ctrl+B, View menu).
    pub sidebar_expanded: bool,
    /// Whether the sidebar is shown expanded in a narrow window (starts collapsed each time
    /// the window becomes narrow).
    pub narrow_sidebar_open: bool,
    pub window: Size,
    pub open_menu: Option<MenuId>,
    pub dialog: Option<ShellDialog>,
    /// Share of the input panel, within [`SPLIT_MIN`, `SPLIT_MAX`].
    pub split: f32,
    pub panes_side_by_side: pane_grid::State<Panel>,
    pub panes_stacked: pane_grid::State<Panel>,
    /// Light or dark preference of the operating system, for the System theme.
    pub os_mode: Mode,
}

impl Default for Shell {
    fn default() -> Self {
        Self {
            tool: ToolId::default(),
            search: String::new(),
            collapsed: Vec::new(),
            sidebar_expanded: true,
            narrow_sidebar_open: false,
            window: DEFAULT_WINDOW,
            open_menu: None,
            dialog: None,
            split: 0.5,
            panes_side_by_side: panes(Axis::Vertical, 0.5),
            panes_stacked: panes(Axis::Horizontal, 0.5),
            os_mode: Mode::None,
        }
    }
}

fn panes(axis: Axis, ratio: f32) -> pane_grid::State<Panel> {
    pane_grid::State::with_configuration(Configuration::Split {
        axis,
        ratio,
        a: Box::new(Configuration::Pane(Panel::Input)),
        b: Box::new(Configuration::Pane(Panel::Output)),
    })
}

impl Shell {
    pub fn is_narrow(&self) -> bool {
        self.window.width < AUTO_COLLAPSE_WIDTH
    }

    /// Whether the sidebar shows names (otherwise only the icon rail).
    pub fn sidebar_open(&self) -> bool {
        if self.is_narrow() {
            self.narrow_sidebar_open
        } else {
            self.sidebar_expanded
        }
    }

    pub fn toggle_sidebar(&mut self) {
        if self.is_narrow() {
            self.narrow_sidebar_open = !self.narrow_sidebar_open;
        } else {
            self.sidebar_expanded = !self.sidebar_expanded;
        }
    }

    pub fn open_sidebar(&mut self) {
        if !self.sidebar_open() {
            self.toggle_sidebar();
        }
    }

    pub fn resized(&mut self, size: Size) {
        let was_narrow = self.is_narrow();
        self.window = size;
        if self.is_narrow() && !was_narrow {
            self.narrow_sidebar_open = false;
        }
    }

    pub fn sidebar_width(&self) -> f32 {
        use crate::theme::metrics::{SIDEBAR_RAIL_WIDTH, SIDEBAR_WIDTH};
        if self.sidebar_open() {
            SIDEBAR_WIDTH
        } else {
            SIDEBAR_RAIL_WIDTH
        }
    }

    /// Panels one above the other: the workspace is too narrow for two editors side by side.
    pub fn stacked(&self) -> bool {
        self.window.width - self.sidebar_width() < STACK_WIDTH
    }

    /// Width available to the workspace content (window minus sidebar, divider and padding).
    pub fn workspace_width(&self) -> f32 {
        self.window.width - self.sidebar_width() - 1.0 - 2.0 * crate::theme::metrics::SPACE_L
    }

    /// How much of the Formatter toolbar fits (UI2 shows all of it).
    pub fn toolbar_fit(&self) -> ToolbarFit {
        let width = self.workspace_width();
        if width >= FULL_TOOLBAR_WIDTH {
            ToolbarFit::Full
        } else if width >= QUICK_ACTIONS_WIDTH {
            ToolbarFit::Overflow
        } else {
            ToolbarFit::Minimal
        }
    }

    pub fn compact(&self) -> bool {
        self.window.height < COMPACT_HEIGHT
    }

    pub fn panes(&self) -> &pane_grid::State<Panel> {
        if self.stacked() {
            &self.panes_stacked
        } else {
            &self.panes_side_by_side
        }
    }

    /// Moves the split; the ratio is kept within the limits and shared by both layouts.
    pub fn set_split(&mut self, ratio: f32) {
        self.split = ratio.clamp(SPLIT_MIN, SPLIT_MAX);
        self.panes_side_by_side = panes(Axis::Vertical, self.split);
        self.panes_stacked = panes(Axis::Horizontal, self.split);
    }

    pub fn toggle_category(&mut self, category: Category) {
        if let Some(i) = self.collapsed.iter().position(|c| *c == category) {
            self.collapsed.remove(i);
        } else {
            self.collapsed.push(category);
        }
    }

    /// A category's tools are hidden when it is collapsed, except while searching.
    pub fn category_open(&self, category: Category) -> bool {
        !self.search.trim().is_empty() || !self.collapsed.contains(&category)
    }

    pub fn toggle_menu(&mut self, menu: MenuId) {
        self.open_menu = if self.open_menu == Some(menu) {
            None
        } else {
            Some(menu)
        };
    }
}

/// The split of a pane grid state (tests use it to build resize events).
#[cfg(test)]
pub fn split_of(state: &pane_grid::State<Panel>) -> pane_grid::Split {
    match state.layout() {
        pane_grid::Node::Split { id, .. } => *id,
        pane_grid::Node::Pane(_) => panic!("the workspace always has one split"),
    }
}
