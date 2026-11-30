//! Phase 0 spike (see rust/MAP.md): a drive-selection table and a flash progress
//! screen in iced, with CJK and accented drive names. The drives are fake; this
//! spike writes nothing to any disk.

use iced::widget::{button, column, container, progress_bar, row, scrollable, text};
use iced::{Element, Length, Subscription, Task};
use std::time::Duration;

#[derive(Debug, Clone)]
enum Message {
    Select(usize),
    Flash,
    Tick,
    Back,
}

#[derive(Debug, Clone)]
struct Drive {
    name: &'static str,
    path: &'static str,
    size_gb: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Screen {
    Select,
    Flashing,
}

struct App {
    screen: Screen,
    drives: Vec<Drive>,
    selected: Option<usize>,
    progress: f32,
}

impl App {
    fn new() -> Self {
        Self {
            screen: Screen::Select,
            drives: vec![
                Drive { name: "SanDisk Ultra", path: "/dev/disk2", size_gb: 16 },
                Drive { name: "闪迪 U盘 (USB 3.0)", path: "/dev/disk3", size_gb: 32 },
                Drive { name: "Kingston DataTraveler", path: "/dev/disk4", size_gb: 8 },
                Drive { name: "ドラゴンクエスト SD", path: "/dev/disk5", size_gb: 64 },
                Drive { name: "Café Stick Été", path: "/dev/disk6", size_gb: 4 },
                Drive { name: "Tháng Mười USB", path: "/dev/disk7", size_gb: 16 },
            ],
            selected: None,
            progress: 0.0,
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Select(i) => self.selected = Some(i),
            Message::Flash => {
                if self.selected.is_some() {
                    self.progress = 0.0;
                    self.screen = Screen::Flashing;
                }
            }
            Message::Tick => {
                if self.screen == Screen::Flashing {
                    self.progress = (self.progress + 0.01).min(1.0);
                }
            }
            Message::Back => {
                self.screen = Screen::Select;
                self.progress = 0.0;
            }
        }
        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        if self.screen == Screen::Flashing {
            iced::time::every(Duration::from_millis(50)).map(|_| Message::Tick)
        } else {
            Subscription::none()
        }
    }

    fn view(&self) -> Element<'_, Message> {
        match self.screen {
            Screen::Select => self.view_select(),
            Screen::Flashing => self.view_flashing(),
        }
    }

    fn view_select(&self) -> Element<'_, Message> {
        let mut list = column![].spacing(6);
        for (i, drive) in self.drives.iter().enumerate() {
            let label = format!("{}  ·  {} GB  ·  {}", drive.name, drive.size_gb, drive.path);
            let marker = if self.selected == Some(i) { "● " } else { "○ " };
            list = list.push(button(text(format!("{marker}{label}"))).on_press(Message::Select(i)).width(Length::Fill));
        }

        let flash = button(text("Flash")).on_press_maybe(self.selected.map(|_| Message::Flash));

        container(
            column![
                text("Select a drive").size(24),
                scrollable(list).height(Length::Fill),
                row![flash].spacing(8),
            ]
            .spacing(16),
        )
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_flashing(&self) -> Element<'_, Message> {
        let target = self
            .selected
            .and_then(|i| self.drives.get(i))
            .map(|d| d.name)
            .unwrap_or("-");
        let done = self.progress >= 1.0;

        container(
            column![
                text(format!("Flashing {target}")).size(24),
                progress_bar(0.0..=1.0, self.progress),
                text(format!("{:.0}%", self.progress * 100.0)),
                row![button(text(if done { "Done" } else { "Cancel" })).on_press(Message::Back)],
            ]
            .spacing(16),
        )
        .padding(24)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn main() -> iced::Result {
    iced::application(App::new, App::update, App::view)
        .subscription(App::subscription)
        .title("Etcher spike")
        .run()
}
