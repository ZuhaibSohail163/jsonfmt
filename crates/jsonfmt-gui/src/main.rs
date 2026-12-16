//! `jsonfmt-gui`: the SyntaxDesk desktop application (iced).
//!
//! Usage: `jsonfmt-gui [FILE]`. The optional FILE is opened in the window
//! (Task 1041). This binary always opens a window; it never runs headless
//! operations. Those belong to the separate `jsonfmt` CLI.
//!
//! Modules: `launch` (arguments), `app` (state machine), `effects` (side
//! effects), `view` (widgets), `worker` (bridge to `jsonfmt-core`),
//! `shortcuts` (keyboard table). This file only wires them into iced.

// Release builds on Windows are GUI-subsystem programs (no console window).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod effects;
mod highlight;
mod launch;
mod preferences;
mod shortcuts;
// SyntaxDesk design system, icons and shell (ADR 0015).
mod theme;
mod tools;
mod tree;
mod ui;
mod view;
mod worker;

use std::path::PathBuf;

use iced::{Subscription, Task, keyboard, window};
use jsonfmt_core::AppContext;

use app::{App, Message};
use effects::run_effect;
use launch::{Launch, parse_args};

fn main() -> iced::Result {
    let file = match parse_args(std::env::args_os().skip(1)) {
        Launch::Window { file } => file,
        Launch::PrintAndExit { text, code } => {
            if code == 0 {
                #[allow(clippy::print_stdout)]
                {
                    println!("{text}");
                }
            } else {
                eprintln!("{text}");
            }
            std::process::exit(code);
        }
    };

    iced::application(move || boot(file.clone()), update, view::view)
        .title(App::title)
        .theme(|app: &App| Some(app.iced_theme()))
        .font(ui::icons::FONT_BYTES)
        .default_font(theme::fonts::UI)
        .subscription(subscription)
        .exit_on_close_request(false)
        .window(window::Settings {
            size: app::DEFAULT_WINDOW,
            min_size: Some(app::MIN_WINDOW),
            icon: window_icon(),
            ..window::Settings::default()
        })
        .run()
}

fn window_icon() -> Option<window::Icon> {
    // Raw 64x64 RGBA generated alongside the PNG/ICO/ICNS set (assets/icons).
    window::icon::from_rgba(
        include_bytes!("../../../assets/icons/icon-64.rgba").to_vec(),
        64,
        64,
    )
    .ok()
}

fn boot(file: Option<PathBuf>) -> (App, Task<Message>) {
    let mut app = App::new(AppContext::new());
    // A bounded read (at most 16 KiB) before the first frame: the window opens in the
    // remembered theme instead of flashing the default one (ADR 0016).
    let settings = preferences::location();
    let loaded = settings
        .as_deref()
        .map(preferences::load)
        .unwrap_or_default();
    app.restore_preferences(settings, loaded);
    // The OS light/dark preference, for the System theme.
    let theme = iced::system::theme().map(Message::SystemThemeChanged);
    let task = match file {
        Some(path) => {
            let effect = app.update(Message::OpenPicked(Some(path)));
            run_effect(&app, effect)
        }
        None => Task::none(),
    };
    (app, Task::batch([theme, task]))
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    let effect = app.update(message);
    run_effect(app, effect)
}

fn subscription(_app: &App) -> Subscription<Message> {
    Subscription::batch([
        keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, modifiers, .. } => {
                Some(Message::KeyPressed(key, modifiers))
            }
            keyboard::Event::ModifiersChanged(modifiers) => {
                Some(Message::ModifiersChanged(modifiers))
            }
            _ => None,
        }),
        window::close_requests().map(Message::CloseRequested),
        window::resize_events().map(|(_, size)| Message::WindowResized(size)),
        iced::system::theme_changes().map(Message::SystemThemeChanged),
    ])
}
