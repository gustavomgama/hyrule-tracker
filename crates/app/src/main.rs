use iced::keyboard::key::Named;
use iced::keyboard::{Event as KeyboardEvent, Key};
use iced::window;
use iced::{Element, Size, Subscription, Task, Theme};
use ui::overview::Overview;
use ui::shell::{self, Shell};

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .title("Hyrule Tracker")
        .theme(theme)
        .window_size([1280.0, 820.0])
        .subscription(App::subscription)
        .run()
}

struct App {
    shell: Shell,
}

#[derive(Debug, Clone)]
enum Message {
    Shell(shell::Message),
    Key(KeyboardEvent),
    Resized(f32),
}

impl App {
    fn new() -> (Self, Task<Message>) {
        (
            Self {
                shell: Shell::new(1280.0, Overview::empty()),
            },
            Task::none(),
        )
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Shell(message) => self.shell.update(message),
            Message::Resized(width) => self.shell.update(shell::Message::Resized(width)),
            Message::Key(event) => {
                if let Some(message) = shell_message(&event) {
                    self.shell.update(message);
                }
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        self.shell.view().map(Message::Shell)
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            iced::keyboard::listen().map(Message::Key),
            window::resize_events()
                .map(|(_, size): (window::Id, Size)| Message::Resized(size.width)),
        ])
    }
}

fn theme(_: &App) -> Theme {
    ui::theme::theme()
}

fn shell_message(event: &KeyboardEvent) -> Option<shell::Message> {
    let KeyboardEvent::KeyPressed { key, modifiers, .. } = event else {
        return None;
    };
    match key {
        Key::Named(Named::Tab) if modifiers.shift() => Some(shell::Message::FocusPrevious),
        Key::Named(Named::Tab) => Some(shell::Message::FocusNext),
        Key::Named(Named::Enter | Named::Space) => Some(shell::Message::Activate),
        _ => None,
    }
}
