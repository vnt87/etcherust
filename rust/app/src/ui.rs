//! The window: a three-step flow (image, drive, flash), in a dark theme with one accent colour.
//!
//! Default look (accepted in the plan): dark, one accent, no balena branding.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use iced::widget::{button, column, container, progress_bar, row, scrollable, text, Space};
use iced::{Background, Border, Color, Element, Length, Subscription, Task, Theme};

use crate::job::{self, Job, Stage};
use crate::{source, win};

const BG: Color = Color::from_rgb(0.059, 0.067, 0.082);
const CARD: Color = Color::from_rgb(0.090, 0.102, 0.129);
const CARD_EDGE: Color = Color::from_rgb(0.145, 0.160, 0.200);
const TEXT: Color = Color::from_rgb(0.902, 0.910, 0.933);
const MUTED: Color = Color::from_rgb(0.560, 0.580, 0.640);
const ACCENT: Color = Color::from_rgb(0.357, 0.549, 1.000);
const DANGER: Color = Color::from_rgb(1.000, 0.420, 0.420);
const OK: Color = Color::from_rgb(0.239, 0.839, 0.549);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Image,
    Drive,
    Flash,
}

pub struct App {
    step: Step,
    image: Option<PathBuf>,
    disks: Vec<win::Disk>,
    selected: Option<usize>,
    notice: Option<String>,
    job: Option<Arc<Job>>,
}

#[derive(Debug, Clone)]
pub enum Message {
    PickImage,
    ImagePicked(Option<PathBuf>),
    Refresh,
    DisksLoaded(Result<Vec<win::Disk>, String>),
    SelectDisk(usize),
    Next,
    Back,
    Flash,
    StartOver,
    Tick,
}

pub fn run() -> iced::Result {
    iced::application(boot, update, view)
        .subscription(subscription)
        .theme(theme)
        .title("Etcher")
        .window_size((900.0, 640.0))
        .run()
}

fn boot() -> (App, Task<Message>) {
    let app = App {
        step: Step::Image,
        image: None,
        disks: Vec::new(),
        selected: None,
        notice: None,
        job: None,
    };
    (app, load_disks())
}

fn load_disks() -> Task<Message> {
    Task::perform(
        async { win::list_disks().map_err(|e| e.to_string()) },
        Message::DisksLoaded,
    )
}

fn theme(_: &App) -> Theme {
    Theme::custom(
        "Etcher".to_string(),
        iced::theme::Palette {
            background: BG,
            text: TEXT,
            primary: ACCENT,
            success: OK,
            warning: Color::from_rgb(0.961, 0.725, 0.259),
            danger: DANGER,
        },
    )
}

fn subscription(app: &App) -> Subscription<Message> {
    let busy = app
        .job
        .as_ref()
        .map(|j| matches!(j.stage(), Stage::Writing | Stage::Verifying))
        .unwrap_or(false);
    if busy {
        iced::time::every(Duration::from_millis(150)).map(|_| Message::Tick)
    } else {
        Subscription::none()
    }
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::PickImage => Task::perform(
            async {
                rfd::AsyncFileDialog::new()
                    .add_filter(
                        "Disk images",
                        &["img", "iso", "raw", "bin", "gz", "xz", "bz2", "zip", "wic", "vhd", "sdcard", "rpi-sdimg"],
                    )
                    .pick_file()
                    .await
                    .map(|h| h.path().to_path_buf())
            },
            Message::ImagePicked,
        ),
        Message::ImagePicked(path) => {
            if let Some(p) = path {
                if source::is_supported(&p) {
                    app.image = Some(p);
                    app.notice = None;
                } else {
                    app.notice = Some("That file type is not supported yet.".into());
                }
            }
            Task::none()
        }
        Message::Refresh => load_disks(),
        Message::DisksLoaded(result) => {
            match result {
                Ok(disks) => {
                    app.disks = disks.into_iter().filter(|d| d.is_target()).collect();
                    if app.selected.is_some_and(|i| i >= app.disks.len()) {
                        app.selected = None;
                    }
                    app.notice = None;
                }
                Err(e) => app.notice = Some(format!("Could not list drives: {e}")),
            }
            Task::none()
        }
        Message::SelectDisk(i) => {
            app.selected = Some(i);
            Task::none()
        }
        Message::Next => {
            app.step = match app.step {
                Step::Image => Step::Drive,
                Step::Drive | Step::Flash => Step::Flash,
            };
            Task::none()
        }
        Message::Back => {
            if app.job.is_none() {
                app.step = match app.step {
                    Step::Flash => Step::Drive,
                    Step::Drive => Step::Image,
                    Step::Image => Step::Image,
                };
            }
            Task::none()
        }
        Message::Flash => {
            if let (Some(image), Some(i)) = (app.image.clone(), app.selected) {
                if let Some(disk) = app.disks.get(i).cloned() {
                    let job = Job::new();
                    job::start(job.clone(), image, disk);
                    app.job = Some(job);
                }
            }
            Task::none()
        }
        Message::StartOver => {
            app.job = None;
            app.step = Step::Image;
            app.selected = None;
            Task::none()
        }
        Message::Tick => Task::none(),
    }
}

fn view(app: &App) -> Element<'_, Message> {
    let body = match app.step {
        Step::Image => view_image(app),
        Step::Drive => view_drive(app),
        Step::Flash => view_flash(app),
    };
    let content = column![header(app), body].spacing(24).padding(32);
    container(content)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(BG)),
            ..Default::default()
        })
        .into()
}

fn header(app: &App) -> Element<'_, Message> {
    let steps = row![
        step_chip("1", "Image", app.step == Step::Image, app.image.is_some()),
        step_chip("2", "Drive", app.step == Step::Drive, app.selected.is_some()),
        step_chip("3", "Flash", app.step == Step::Flash, false),
    ]
    .spacing(12);
    row![
        column![
            text("Etcher").size(30).color(TEXT),
            text("Write an image to a drive, then check it").size(14).color(MUTED),
        ]
        .spacing(4),
        Space::new().width(Length::Fill),
        steps,
    ]
    .align_y(iced::Alignment::Center)
    .into()
}

fn step_chip<'a>(n: &'a str, label: &'a str, active: bool, done: bool) -> Element<'a, Message> {
    let color = if active {
        ACCENT
    } else if done {
        OK
    } else {
        MUTED
    };
    container(text(format!("{n}  {label}")).size(13).color(color))
        .padding([6, 12])
        .style(move |_| container::Style {
            background: Some(Background::Color(CARD)),
            border: Border {
                radius: 999.0.into(),
                width: 1.0,
                color: if active { ACCENT } else { CARD_EDGE },
            },
            ..Default::default()
        })
        .into()
}

fn card<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .padding(28)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(CARD)),
            border: Border {
                radius: 18.0.into(),
                width: 1.0,
                color: CARD_EDGE,
            },
            ..Default::default()
        })
        .into()
}

fn notice<'a>(app: &'a App) -> Element<'a, Message> {
    match &app.notice {
        Some(n) => text(n.as_str()).size(14).color(DANGER).into(),
        None => Space::new().height(0).into(),
    }
}

fn view_image(app: &App) -> Element<'_, Message> {
    let chosen = match &app.image {
        Some(p) => {
            let size = source::file_size(p).map(human_bytes).unwrap_or_else(|_| "?".into());
            column![
                text(p.file_name().and_then(|n| n.to_str()).unwrap_or("image")).size(18).color(TEXT),
                text(format!("{} · {}", p.display(), size)).size(13).color(MUTED),
            ]
            .spacing(6)
        }
        None => column![text("No image chosen yet").size(16).color(MUTED)],
    };
    let actions = row![
        button(text("Choose image…").size(14)).on_press(Message::PickImage).padding([10, 18]),
        Space::new().width(Length::Fill),
        button(text("Continue").size(14))
            .on_press_maybe(app.image.as_ref().map(|_| Message::Next))
            .padding([10, 18])
            .style(button::primary),
    ]
    .spacing(12);
    column![
        card(
            column![
                text("Choose an image").size(22).color(TEXT),
                text("Disk images: img, iso, raw, gz, xz, bz2, zip. dmg is not supported yet.")
                    .size(13)
                    .color(MUTED),
                Space::new().height(8),
                chosen,
                Space::new().height(16),
                actions,
            ]
            .spacing(8),
        ),
        notice(app),
    ]
    .spacing(12)
    .into()
}

fn view_drive(app: &App) -> Element<'_, Message> {
    let mut list = column![].spacing(10);
    if app.disks.is_empty() {
        list = list.push(
            text("No removable drives found. Plug one in, then press Refresh.")
                .size(15)
                .color(MUTED),
        );
    }
    for (i, disk) in app.disks.iter().enumerate() {
        let picked = app.selected == Some(i);
        let letters = disk.volumes.iter().map(|c| format!("{c}:")).collect::<Vec<_>>().join(" ");
        let label = column![
            text(format!("{letters}   ·   {}", human_bytes(disk.size))).size(17).color(TEXT),
            text(format!("Disk {} · removable", disk.number)).size(13).color(MUTED),
        ]
        .spacing(4);
        list = list.push(
            button(label)
                .on_press(Message::SelectDisk(i))
                .padding([14, 18])
                .width(Length::Fill)
                .style(if picked { button::primary } else { button::secondary }),
        );
    }
    let actions = row![
        button(text("Back").size(14)).on_press(Message::Back).padding([10, 18]),
        button(text("Refresh").size(14)).on_press(Message::Refresh).padding([10, 18]),
        Space::new().width(Length::Fill),
        button(text("Continue").size(14))
            .on_press_maybe(app.selected.map(|_| Message::Next))
            .padding([10, 18])
            .style(button::primary),
    ]
    .spacing(12);
    column![
        container(card(
            column![
                text("Choose a drive").size(22).color(TEXT),
                text("Only removable drives are listed. The system drive is never offered.")
                    .size(13)
                    .color(MUTED),
                scrollable(list).height(Length::Fill),
                actions,
            ]
            .spacing(14),
        ))
        .height(Length::Fill),
        notice(app),
    ]
    .spacing(12)
    .into()
}

fn view_flash(app: &App) -> Element<'_, Message> {
    let disk = app.selected.and_then(|i| app.disks.get(i));
    let target = disk
        .map(|d| {
            let letters = d.volumes.iter().map(|c| format!("{c}:")).collect::<Vec<_>>().join(" ");
            format!("{letters} ({})", human_bytes(d.size))
        })
        .unwrap_or_else(|| "no drive".into());
    let image = app
        .image
        .as_ref()
        .and_then(|p| p.file_name().and_then(|n| n.to_str()))
        .unwrap_or("no image")
        .to_string();

    let body: Element<'_, Message> = match app.job.as_ref() {
        None => column![
            text(format!("{image}  →  {target}")).size(18).color(TEXT),
            text(format!("Everything on {target} will be erased.")).size(16).color(DANGER),
            text("Writing needs administrator rights. Start this app from an elevated terminal.")
                .size(13)
                .color(MUTED),
            Space::new().height(12),
            row![
                button(text("Back").size(14)).on_press(Message::Back).padding([10, 18]),
                Space::new().width(Length::Fill),
                button(text("Erase and flash").size(14))
                    .on_press(Message::Flash)
                    .padding([10, 18])
                    .style(button::danger),
            ],
        ]
        .spacing(10)
        .into(),
        Some(job) => {
            let pct = (job.fraction() * 100.0).round() as u32;
            let (headline, color) = match job.stage() {
                Stage::Writing => (format!("Writing… {pct}%"), TEXT),
                Stage::Verifying => (format!("Verifying… {pct}%"), TEXT),
                Stage::Done => ("Done. The drive matches the image.".to_string(), OK),
                Stage::Failed => ("Something went wrong.".to_string(), DANGER),
                Stage::Idle => ("Starting…".to_string(), MUTED),
            };
            let detail: Element<'_, Message> = match (job.stage(), job.error()) {
                (Stage::Failed, Some(e)) => text(e).size(14).color(DANGER).into(),
                _ => Space::new().height(0).into(),
            };
            let finished = matches!(job.stage(), Stage::Done | Stage::Failed);
            column![
                text(format!("{image}  →  {target}")).size(16).color(MUTED),
                text(headline).size(24).color(color),
                progress_bar(0.0..=1.0, job.fraction()).length(Length::Fill).girth(10),
                detail,
                Space::new().height(12),
                row![
                    Space::new().width(Length::Fill),
                    button(text(if finished { "Start over" } else { "Working…" }).size(14))
                        .on_press_maybe(finished.then_some(Message::StartOver))
                        .padding([10, 18])
                        .style(button::primary),
                ],
            ]
            .spacing(14)
            .into()
        }
    };
    column![card(body), notice(app)].spacing(12).into()
}

fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(number: u32, removable: bool, holds_system: bool) -> win::Disk {
        win::Disk {
            number,
            size: 4_027_580_416,
            removable,
            holds_system,
            volumes: vec!['F'],
        }
    }

    fn app() -> App {
        App {
            step: Step::Image,
            image: None,
            disks: Vec::new(),
            selected: None,
            notice: None,
            job: None,
        }
    }

    #[test]
    fn steps_move_forward_and_back() {
        let mut a = app();
        let _ = update(&mut a, Message::Next);
        assert_eq!(a.step, Step::Drive);
        let _ = update(&mut a, Message::Next);
        assert_eq!(a.step, Step::Flash);
        let _ = update(&mut a, Message::Back);
        assert_eq!(a.step, Step::Drive);
        let _ = update(&mut a, Message::Back);
        assert_eq!(a.step, Step::Image);
        let _ = update(&mut a, Message::Back);
        assert_eq!(a.step, Step::Image, "Back at the first step stays there");
    }

    #[test]
    fn only_target_disks_are_offered() {
        let mut a = app();
        let loaded = vec![disk(2, false, true), disk(3, false, false), disk(4, true, false)];
        let _ = update(&mut a, Message::DisksLoaded(Ok(loaded)));
        let numbers: Vec<u32> = a.disks.iter().map(|d| d.number).collect();
        assert_eq!(numbers, vec![4], "system and fixed disks are never offered");
    }

    #[test]
    fn selection_is_cleared_when_the_list_shrinks() {
        let mut a = app();
        let _ = update(&mut a, Message::DisksLoaded(Ok(vec![disk(4, true, false), disk(5, true, false)])));
        let _ = update(&mut a, Message::SelectDisk(1));
        assert_eq!(a.selected, Some(1));
        let _ = update(&mut a, Message::DisksLoaded(Ok(vec![disk(4, true, false)])));
        assert_eq!(a.selected, None);
    }

    #[test]
    fn a_failed_listing_shows_a_notice() {
        let mut a = app();
        let _ = update(&mut a, Message::DisksLoaded(Err("access denied".into())));
        assert!(a.notice.as_deref().unwrap_or("").contains("access denied"));
    }

    #[test]
    fn sizes_read_naturally() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(4_027_580_416), "4.0 GB");
        assert_eq!(human_bytes(2_520_776_704), "2.5 GB");
    }
}
