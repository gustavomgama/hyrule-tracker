mod tokens;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use iced::futures::channel::mpsc;
use iced::theme::Palette;
use iced::widget::{button, column, container, row, space, text, Space};
use iced::{Alignment, Border, Color, Element, Font, Length, Padding, Task, Theme};
use tokens::*;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
    KEYEVENTF_KEYUP, MOD_ALT, MOD_CONTROL, VK_CONTROL, VK_L, VK_MENU,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FindWindowW, GetMessageW, GetWindowLongPtrW, GetWindowRect, WindowFromPoint, GWL_EXSTYLE, MSG,
    WM_HOTKEY, WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

const TITLE: &str = "Hyrule Tracker overlay";
const HOTKEY_ID: i32 = 1;
const ROWS: [(&str, &str, bool); 5] = [
    ("Items", "24/90", false),
    ("Equipment", "8/20", false),
    ("Bosses", "5/8", false),
    ("Songs", "6/6", true),
    ("Skulltulas", "24/100", false),
];

static LOCKED: AtomicBool = AtomicBool::new(true);
static HOTKEY_READY: AtomicBool = AtomicBool::new(false);

fn main() -> iced::Result {
    if std::env::args().any(|arg| arg == "--selfcheck") {
        std::thread::spawn(|| std::process::exit(self_check()));
    }

    iced::application(Overlay::boot, Overlay::update, Overlay::view)
        .title(TITLE)
        .theme(theme)
        .window(iced::window::Settings {
            size: iced::Size::new(360.0, 420.0),
            position: iced::window::Position::Centered,
            transparent: true,
            decorations: false,
            resizable: false,
            level: iced::window::Level::AlwaysOnTop,
            ..Default::default()
        })
        .antialiasing(true)
        .default_font(ui())
        .run()
}

fn theme(_: &Overlay) -> Theme {
    Theme::custom(
        "Hyrule overlay",
        Palette {
            background: Color::TRANSPARENT,
            text: OV_TEXT,
            primary: OV_ACCENT,
            success: OV_LIVE,
            warning: OV_WARN,
            danger: OV_HEART,
        },
    )
}

fn ui() -> Font {
    Font {
        family: iced::font::Family::Name("Bahnschrift"),
        ..Font::DEFAULT
    }
}

fn ui_bold() -> Font {
    Font {
        family: iced::font::Family::Name("Bahnschrift"),
        weight: iced::font::Weight::Semibold,
        ..Font::DEFAULT
    }
}

#[derive(Debug, Clone, Copy)]
enum Message {
    Window(Option<iced::window::Id>),
    Locked(bool),
    Lock,
}

struct Overlay {
    window: Option<iced::window::Id>,
    locked: bool,
}

impl Overlay {
    fn boot() -> (Self, Task<Message>) {
        let (sender, receiver) = mpsc::channel(8);
        std::thread::spawn(move || hotkeys(sender));

        (
            Self {
                window: None,
                locked: LOCKED.load(Ordering::SeqCst),
            },
            Task::batch([
                iced::window::latest().map(Message::Window),
                Task::stream(receiver),
            ]),
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Window(id) => self.window = id,
            Message::Locked(locked) => {
                LOCKED.store(locked, Ordering::SeqCst);
                self.locked = locked;
            }
            Message::Lock => {
                LOCKED.store(true, Ordering::SeqCst);
                self.locked = true;
            }
        }

        self.passthrough()
    }

    fn passthrough(&self) -> Task<Message> {
        match (self.window, self.locked) {
            (Some(id), true) => iced::window::enable_mouse_passthrough(id),
            (Some(id), false) => iced::window::disable_mouse_passthrough(id),
            (None, _) => Task::none(),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let mut panel = column![];

        if !self.locked {
            panel = panel.push(
                container(
                    row![
                        text("drag").size(CONTROLS_SIZE).color(OV_AREA),
                        text("Counters").size(CONTROLS_SIZE),
                        space::horizontal(),
                        button(text("Lock").size(CONTROLS_SIZE))
                            .on_press(Message::Lock)
                            .padding([2.0, 6.0]),
                    ]
                    .spacing(6.0)
                    .align_y(Alignment::Center),
                )
                .padding([6.0, 8.0])
                .width(Length::Fill)
                .style(|_: &Theme| container::Style {
                    background: Some(OV_CONTROLS.into()),
                    border: Border {
                        radius: iced::border::Radius {
                            top_left: RADIUS,
                            top_right: RADIUS,
                            ..Default::default()
                        },
                        ..Border::default()
                    },
                    ..container::Style::default()
                }),
            );
        }

        panel = panel
            .push(strip(
                row![
                    text("Hyrule Field").size(SMALL_SIZE).color(OV_AREA),
                    space::horizontal(),
                    text("Live").size(TINY_SIZE).color(OV_LIVE),
                ]
                .spacing(8.0)
                .align_y(Alignment::Center),
                [6.0, 12.0, 0.0, 12.0],
            ))
            .push(strip(
                row![
                    slot(OV_HEART),
                    text("12").size(SUMMARY_SIZE).font(ui_bold()),
                    text("+2/4").size(SMALL_SIZE).color(OV_MUTED),
                    slot(OV_TOKEN),
                    text("24").size(SUMMARY_SIZE).font(ui_bold()),
                    space::horizontal(),
                    text("62.4%").size(SUMMARY_SIZE).font(ui_bold()),
                ]
                .spacing(6.0)
                .align_y(Alignment::Center),
                [8.0, 12.0, 4.0, 12.0],
            ))
            .push(strip(
                text("Claim: Heart Container")
                    .size(SMALL_SIZE)
                    .color(OV_WARN)
                    .font(ui_bold()),
                [0.0, 12.0, 4.0, 12.0],
            ));

        for (label, count, full) in ROWS {
            let color = if full { OV_ROW_FULL } else { OV_TEXT };
            panel = panel.push(strip(
                row![
                    text(label).size(BODY_SIZE).color(color),
                    space::horizontal(),
                    text(count).size(BODY_SIZE).font(ui_bold()).color(color),
                ]
                .spacing(8.0),
                [2.0, 12.0, 2.0, 12.0],
            ));
        }

        container(panel)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(move |_| panel_style(self.locked))
            .into()
    }
}

fn panel_style(locked: bool) -> container::Style {
    container::Style {
        background: Some(OV_BG.into()),
        border: Border {
            radius: RADIUS.into(),
            width: if locked { 1.0 } else { 2.0 },
            color: if locked { OV_BORDER } else { OV_ACCENT },
        },
        ..container::Style::default()
    }
}

fn strip<'a>(content: impl Into<Element<'a, Message>>, padding: [f32; 4]) -> Element<'a, Message> {
    container(content)
        .padding(Padding {
            top: padding[0],
            right: padding[1],
            bottom: padding[2],
            left: padding[3],
        })
        .width(Length::Fill)
        .into()
}

fn slot(color: Color) -> Element<'static, Message> {
    container(Space::new().width(ICON_SIZE))
        .height(ICON_SIZE)
        .style(move |_: &Theme| container::Style {
            background: Some(color.into()),
            border: Border {
                radius: 4.0.into(),
                ..Border::default()
            },
            ..container::Style::default()
        })
        .into()
}

fn hotkeys(mut sender: mpsc::Sender<Message>) {
    let ok = unsafe { RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, MOD_CONTROL | MOD_ALT, VK_L as u32) };
    if ok == 0 {
        return;
    }
    HOTKEY_READY.store(true, Ordering::SeqCst);

    let mut message = MSG::default();
    loop {
        let result = unsafe { GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) };
        if result <= 0 {
            return;
        }
        if message.message == WM_HOTKEY && message.wParam as i32 == HOTKEY_ID {
            let locked = !LOCKED.load(Ordering::SeqCst);
            LOCKED.store(locked, Ordering::SeqCst);
            let _ = sender.try_send(Message::Locked(locked));
        }
    }
}

fn key(vk: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn press_lock_hotkey() {
    let events = [
        key(VK_CONTROL, 0),
        key(VK_MENU, 0),
        key(VK_L, 0),
        key(VK_L, KEYEVENTF_KEYUP),
        key(VK_MENU, KEYEVENTF_KEYUP),
        key(VK_CONTROL, KEYEVENTF_KEYUP),
    ];

    unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
}

fn self_check() -> i32 {
    let mut report = String::new();
    let mut pass = true;

    let hwnd = wait_window(Duration::from_secs(20)).unwrap_or(std::ptr::null_mut());
    check(
        &mut report,
        &mut pass,
        "window_found",
        !hwnd.is_null(),
        format!("hwnd={:#x}", hwnd as usize),
    );
    if hwnd.is_null() {
        return write_report(report, pass);
    }

    let locked = wait_for(
        || ex_style(hwnd) & WS_EX_TRANSPARENT != 0,
        Duration::from_secs(10),
    );
    let ex = ex_style(hwnd);
    check(&mut report, &mut pass, "locked_transparent", locked, format!("ex={ex:#x}"));
    check(
        &mut report,
        &mut pass,
        "locked_layered",
        ex & WS_EX_LAYERED != 0,
        format!("ex={ex:#x}"),
    );
    check(
        &mut report,
        &mut pass,
        "always_on_top",
        ex & WS_EX_TOPMOST != 0,
        format!("ex={ex:#x}"),
    );
    check(
        &mut report,
        &mut pass,
        "locked_click_through",
        centre_target(hwnd) != hwnd,
        format!("hit={:#x}", centre_target(hwnd) as usize),
    );

    check(
        &mut report,
        &mut pass,
        "hotkey_registered",
        wait_for(|| HOTKEY_READY.load(Ordering::SeqCst), Duration::from_secs(10)),
        "ctrl+alt+l".to_string(),
    );

    press_lock_hotkey();
    check(
        &mut report,
        &mut pass,
        "hotkey_unlocks",
        wait_for(|| !LOCKED.load(Ordering::SeqCst), Duration::from_secs(5)),
        String::new(),
    );
    check(
        &mut report,
        &mut pass,
        "unlocked_takes_input",
        wait_for(
            || ex_style(hwnd) & WS_EX_TRANSPARENT == 0,
            Duration::from_secs(5),
        ),
        format!("ex={:#x}", ex_style(hwnd)),
    );
    check(
        &mut report,
        &mut pass,
        "unlocked_hit",
        centre_target(hwnd) == hwnd,
        format!("hit={:#x}", centre_target(hwnd) as usize),
    );

    press_lock_hotkey();
    check(
        &mut report,
        &mut pass,
        "hotkey_relocks",
        wait_for(|| LOCKED.load(Ordering::SeqCst), Duration::from_secs(5)),
        String::new(),
    );
    check(
        &mut report,
        &mut pass,
        "relocked_click_through",
        wait_for(
            || ex_style(hwnd) & WS_EX_TRANSPARENT != 0,
            Duration::from_secs(5),
        ) && centre_target(hwnd) != hwnd,
        format!("ex={:#x}", ex_style(hwnd)),
    );

    write_report(report, pass)
}

fn check(report: &mut String, pass: &mut bool, name: &str, ok: bool, detail: String) {
    *pass &= ok;
    let verdict = if ok { "pass" } else { "fail" };
    report.push_str(&format!("check {name}={verdict} {detail}\n"));
}

fn write_report(body: String, pass: bool) -> i32 {
    let verdict = if pass { "pass" } else { "fail" };
    let text = format!("{body}selfcheck={verdict}\n");
    let _ = std::fs::write("selfcheck.log", &text);
    print!("{text}");
    if pass {
        0
    } else {
        1
    }
}

fn ex_style(hwnd: HWND) -> u32 {
    unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 }
}

fn centre_target(hwnd: HWND) -> HWND {
    let mut rect = RECT::default();
    unsafe { GetWindowRect(hwnd, &mut rect) };

    let point = POINT {
        x: (rect.left + rect.right) / 2,
        y: (rect.top + rect.bottom) / 2,
    };

    unsafe { WindowFromPoint(point) }
}

fn wait_window(timeout: Duration) -> Option<HWND> {
    let name: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
    let start = Instant::now();

    while start.elapsed() < timeout {
        let hwnd = unsafe { FindWindowW(std::ptr::null(), name.as_ptr()) };
        if !hwnd.is_null() {
            return Some(hwnd);
        }
        std::thread::sleep(Duration::from_millis(100));
    }

    None
}

fn wait_for(mut probe: impl FnMut() -> bool, timeout: Duration) -> bool {
    let start = Instant::now();

    while start.elapsed() < timeout {
        if probe() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    probe()
}
