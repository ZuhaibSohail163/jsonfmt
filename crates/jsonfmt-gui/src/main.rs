use iced::widget::{column, text, text_editor};
use iced::Element;

#[derive(Default)]
struct App {
    content: text_editor::Content,
}

#[derive(Debug, Clone)]
enum Message {
    Edit(text_editor::Action),
}

fn update(app: &mut App, message: Message) {
    match message {
        Message::Edit(action) => app.content.perform(action),
    }
}

fn view(app: &App) -> Element<'_, Message> {
    column![
        text("jsonfmt").size(24),
        text_editor(&app.content)
            .placeholder("Paste JSON here...")
            .on_action(Message::Edit),
    ]
        .padding(16)
        .spacing(12)
        .into()
}

fn main() -> iced::Result {
    iced::run(update, view)
}