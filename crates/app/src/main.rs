use std::io;
use std::path::{Path, PathBuf};

use app::controller::{Controller, FolderOutcome, Refresh};
use app::settings::SettingsStore;
use app::{dialog, view, Dataset};
use htcore::Tracker;
use iced::keyboard::key::Named;
use iced::keyboard::{Event as KeyboardEvent, Key};
use iced::window;
use iced::{Element, Size, Subscription, Task, Theme};
use ui::checklist::Checklist;
use ui::overview::{self, Overview};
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
    controller: Option<Controller>,
    refresh: Option<Refresh>,
    status: Option<String>,
}

#[derive(Debug, Clone)]
enum Message {
    Shell(shell::Message),
    Key(KeyboardEvent),
    Resized(f32),
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let (controller, refresh, status) = boot();
        let mut overview = match (&controller, &refresh) {
            (Some(controller), Some(refresh)) => view::overview(controller, refresh),
            _ => Overview::empty(),
        };
        overview.status = status.clone();
        (
            Self {
                shell: Shell::new(1280.0, overview, Checklist::empty()),
                controller,
                refresh,
                status,
            },
            Task::none(),
        )
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Shell(message) => {
                if let shell::Message::Overview(action) = &message {
                    match action.clone() {
                        overview::Message::Scan => self.scan(),
                        overview::Message::Browse => {
                            if let Some(dir) = dialog::pick_folder() {
                                self.open(&dir);
                            }
                        }
                        overview::Message::OpenFolder => {
                            let path = self.shell.overview().save_path.trim().to_string();
                            if path.is_empty() {
                                let mut overview = self.shell.overview().clone();
                                overview.status =
                                    Some("Type or paste a save folder path.".to_string());
                                self.shell.set_overview(overview);
                            } else {
                                self.open(Path::new(&path));
                            }
                        }
                        _ => {}
                    }
                }
                self.shell.update(message);
            }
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

    fn scan(&mut self) {
        let outcome = self.controller.as_mut().map(Controller::scan_folders);
        if let Some(outcome) = outcome {
            self.apply(outcome);
        }
    }

    fn open(&mut self, dir: &Path) {
        let outcome = self
            .controller
            .as_mut()
            .map(|controller| controller.pick_folder(dir));
        if let Some(outcome) = outcome {
            self.apply(outcome);
        }
    }

    fn apply(&mut self, outcome: io::Result<FolderOutcome>) {
        self.status = match outcome {
            Ok(FolderOutcome::Used(_)) => None,
            Ok(FolderOutcome::NoFolder) => Some("No save folder is set.".to_string()),
            Ok(FolderOutcome::NoSlots) => Some("No saves were found in that folder.".to_string()),
            Ok(FolderOutcome::Incompatible) => {
                Some("That folder is not a Hyrule save folder.".to_string())
            }
            Err(error) => Some(format!("Could not open the save folder: {error}")),
        };
        self.rebuild();
    }

    fn rebuild(&mut self) {
        let save_path = self.shell.overview().save_path.clone();
        let (Some(controller), Some(refresh)) = (self.controller.as_mut(), self.refresh.as_mut())
        else {
            return;
        };
        *refresh = controller.refresh(false, true);
        let mut overview = view::overview(controller, refresh);
        overview.status = self.status.clone();
        overview.save_path = save_path;
        self.shell.set_overview(overview);
    }
}

fn boot() -> (Option<Controller>, Option<Refresh>, Option<String>) {
    let source = if Path::new("data/checklist.json").exists() {
        Dataset::load(Path::new("."))
    } else {
        Dataset::embedded()
    };
    let dataset = match source {
        Ok(dataset) => dataset,
        Err(error) => {
            return (
                None,
                None,
                Some(format!("Save data files are missing: {error}")),
            );
        }
    };
    let settings = SettingsStore::load(settings_file());
    let learned = settings.data.learned.clone();
    let tracker = Tracker::new(dataset.checklist, dataset.mapping, &learned);
    let mut controller = Controller::new(settings, tracker);
    let mut status = None;
    if let Err(error) = controller.start() {
        status = Some(format!("Could not read the save folder: {error}"));
    }
    let refresh = controller.refresh(false, true);
    (Some(controller), Some(refresh), status)
}

fn settings_file() -> PathBuf {
    std::env::var_os("APPDATA").map_or_else(
        || PathBuf::from("settings.json"),
        |dir| {
            PathBuf::from(dir)
                .join("hyrule-tracker")
                .join("settings.json")
        },
    )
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
