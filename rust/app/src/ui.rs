//! The window: a 1:1 port of the original Etcher main screen (800x480, not resizable).
//!
//! Colours, sizes and strings come from the original: `lib/gui/app/theme.ts`,
//! `lib/gui/app/pages/main/MainPage.tsx`, `lib/gui/app/pages/main/Flash.tsx`,
//! `lib/gui/app/components/progress-button/`, and `lib/gui/app/i18n/en.ts`. Brand SVGs are the
//! original's own (`lib/gui/assets`). Icons the original drew with Font Awesome are Lucide icons
//! (ISC licence, see assets/lucide).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use iced::font::Family;
use iced::widget::{button, column, container, progress_bar, row, scrollable, svg, text, toggler, Space};
use iced::{Background, Border, Color, Element, Font, Length, Size, Subscription, Task, Theme};

use crate::job::{self, Job, Stage};
use crate::{settings, source, win};

// ---- theme.ts ----------------------------------------------------------------------------------
const APP_BG: Color = rgb(0x4d, 0x50, 0x57); // colors.dark.background
const WHITE: Color = rgb(0xff, 0xff, 0xff); // colors.dark.foreground
const SOFT_TEXT: Color = rgb(0xdd, 0xdd, 0xdd); // colors.dark.soft.foreground
const DISABLED_BG: Color = rgb(0x3a, 0x3c, 0x41); // colors.dark.disabled.background
const DISABLED_TEXT: Color = rgb(0x78, 0x7c, 0x7f); // colors.dark.disabled.foreground
const PRIMARY: Color = rgb(0x00, 0xae, 0xef); // colors.primary.background
const SECONDARY_BG: Color = rgb(0xdd, 0xdd, 0xdd); // colors.secondary.background
const DANGER: Color = rgb(0xd9, 0x53, 0x4f); // colors.danger.background
const SUCCESS: Color = rgb(0x5f, 0xb8, 0x35); // colors.success.background
// ---- progress-button.tsx, Flash.tsx ------------------------------------------------------------
const TRACK: Color = rgb(0x2f, 0x30, 0x33); // progress track background
const FLASHING: Color = rgb(0xda, 0x60, 0xff); // colors.flashing
const VERIFYING: Color = rgb(0x1a, 0xc1, 0x35); // colors.verifying
const STATS: Color = rgb(0x7e, 0x80, 0x85); // speed and ETA line

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb8(r, g, b)
}

// ---- light and dark mode (Settings) ------------------------------------------------------------
// The dark values are the constants above. The light values are the original's `colors.light`
// (theme.ts): #fff background, #666 foreground, #b3b3b3 soft text, #d5d5d5 disabled background.
static LIGHT: AtomicBool = AtomicBool::new(false);

fn light() -> bool {
    LIGHT.load(Ordering::Relaxed)
}

fn bg() -> Color {
    if light() { rgb(0xff, 0xff, 0xff) } else { APP_BG }
}

fn ink() -> Color {
    if light() { rgb(0x66, 0x66, 0x66) } else { WHITE }
}

fn soft() -> Color {
    if light() { rgb(0xb3, 0xb3, 0xb3) } else { SOFT_TEXT }
}

fn line() -> Color {
    if light() { rgb(0xb3, 0xb3, 0xb3) } else { WHITE }
}

fn disabled_bg() -> Color {
    if light() { rgb(0xd5, 0xd5, 0xd5) } else { DISABLED_BG }
}

fn track() -> Color {
    if light() { rgb(0xd5, 0xd5, 0xd5) } else { TRACK }
}

/// The wordmark's white text is #666 in light mode; the handles are built once per mode.
fn wordmark() -> svg::Handle {
    static DARK: OnceLock<svg::Handle> = OnceLock::new();
    static LIGHT_HANDLE: OnceLock<svg::Handle> = OnceLock::new();
    if light() {
        LIGHT_HANDLE
            .get_or_init(|| {
                let text = String::from_utf8_lossy(ETCHER_WORDMARK).replace("fill:#fff", "fill:#666");
                svg::Handle::from_memory(text.into_bytes())
            })
            .clone()
    } else {
        DARK.get_or_init(|| svg::Handle::from_memory(ETCHER_WORDMARK)).clone()
    }
}

// The original's help button opens this page (its default when an image has no support URL).
const SUPPORT_URL: &str = "https://github.com/balena-io/etcher/blob/master/docs/SUPPORT.md";

// ---- assets ------------------------------------------------------------------------------------
const FONT_REGULAR: &[u8] = include_bytes!("../assets/fonts/SourceSansPro-Regular.ttf");
const FONT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/SourceSansPro-SemiBold.ttf");
const APP_ICON: &[u8] = include_bytes!("../assets/brand/icon.png");
const ETCHER_WORDMARK: &[u8] = include_bytes!("../assets/brand/etcher.svg");
const IMAGE_ICON: &[u8] = include_bytes!("../assets/brand/image.svg");
const DRIVE_ICON: &[u8] = include_bytes!("../assets/brand/drive.svg");
const FLASH_ICON: &[u8] = include_bytes!("../assets/brand/flash.svg");
const SETTINGS_ICON: &[u8] = include_bytes!("../assets/lucide/settings.svg");
const HELP_ICON: &[u8] = include_bytes!("../assets/lucide/circle-help.svg");
const CHECK_ICON: &[u8] = include_bytes!("../assets/lucide/check.svg");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Main,
    DrivePicker,
    Settings,
}

pub struct App {
    screen: Screen,
    image: Option<PathBuf>,
    disks: Vec<win::Disk>,
    selected: Option<usize>,
    notice: Option<String>,
    job: Option<Arc<Job>>,
    /// The original's "Trim unallocated space on raw images" setting (autoBlockmapping).
    auto_blockmapping: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    PickImage,
    ImagePicked(Option<PathBuf>),
    OpenDrivePicker,
    CloseDrivePicker,
    Refresh,
    DisksLoaded(Result<Vec<win::Disk>, String>),
    SelectDisk(usize),
    Flash,
    FlashAnother,
    OpenSettings,
    CloseSettings,
    SetAutoBlockmapping(bool),
    SetLightMode(bool),
    OpenHelp,
    Tick,
}

pub fn run() -> iced::Result {
    iced::application(boot, update, view)
        .subscription(subscription)
        .theme(theme)
        .title("Etcher")
        .font(FONT_REGULAR)
        .font(FONT_SEMIBOLD)
        .default_font(Font {
            family: Family::Name("Source Sans Pro"),
            ..Font::DEFAULT
        })
        .window(iced::window::Settings {
            size: Size::new(800.0, 480.0),
            resizable: false,
            icon: app_icon(),
            ..Default::default()
        })
        .run()
}

fn boot() -> (App, Task<Message>) {
    let app = App {
        screen: Screen::Main,
        image: None,
        disks: Vec::new(),
        selected: None,
        notice: None,
        job: None,
        auto_blockmapping: settings::get_bool(settings::AUTO_BLOCKMAPPING, true),
    };
    LIGHT.store(settings::get_bool(settings::LIGHT_MODE, false), Ordering::Relaxed);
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
            background: bg(),
            text: ink(),
            primary: PRIMARY,
            success: SUCCESS,
            warning: rgb(0xfc, 0xa3, 0x21),
            danger: DANGER,
        },
    )
}

fn subscription(app: &App) -> Subscription<Message> {
    // Redraw while the job runs, so progress, speed and failures show up as they happen.
    if is_flashing(app) {
        iced::time::every(Duration::from_millis(150)).map(|_| Message::Tick)
    } else {
        Subscription::none()
    }
}

fn is_flashing(app: &App) -> bool {
    app.job
        .as_ref()
        .map(|j| !matches!(j.stage(), Stage::Done | Stage::Failed))
        .unwrap_or(false)
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::PickImage => {
            if is_flashing(app) {
                return Task::none();
            }
            Task::perform(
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
            )
        }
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
        Message::OpenDrivePicker => {
            if app.image.is_some() && !is_flashing(app) {
                app.screen = Screen::DrivePicker;
                return load_disks();
            }
            Task::none()
        }
        Message::CloseDrivePicker => {
            app.screen = Screen::Main;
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
        Message::FlashAnother => {
            app.job = None;
            app.image = None;
            app.selected = None;
            Task::none()
        }
        Message::OpenSettings => {
            app.screen = Screen::Settings;
            Task::none()
        }
        Message::CloseSettings => {
            app.screen = Screen::Main;
            Task::none()
        }
        Message::SetAutoBlockmapping(value) => {
            app.auto_blockmapping = value;
            if let Err(e) = settings::set_bool(settings::AUTO_BLOCKMAPPING, value) {
                app.notice = Some(format!("Could not save settings: {e}"));
            }
            Task::none()
        }
        Message::SetLightMode(value) => {
            LIGHT.store(value, Ordering::Relaxed);
            if let Err(e) = settings::set_bool(settings::LIGHT_MODE, value) {
                app.notice = Some(format!("Could not save settings: {e}"));
            }
            Task::none()
        }
        Message::OpenHelp => {
            // Opens the support page in the default browser, as the original does.
            if let Err(e) = std::process::Command::new("explorer.exe").arg(SUPPORT_URL).spawn() {
                app.notice = Some(format!("Could not open the help page: {e}"));
            }
            Task::none()
        }
        Message::Tick => Task::none(),
    }
}

// ---- view --------------------------------------------------------------------------------------

fn view(app: &App) -> Element<'_, Message> {
    let body = match app.screen {
        Screen::Main => view_main(app),
        Screen::DrivePicker => view_drive_picker(app),
        Screen::Settings => view_settings(app),
    };
    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(bg())),
            ..Default::default()
        })
        .into()
}

fn view_main(app: &App) -> Element<'_, Message> {
    // Header: wordmark centred; settings and help icons at the right (MainPage.tsx).
    let wordmark = svg(wordmark()).width(123).height(22);
    let header = row![
        Space::new().width(Length::Fill),
        wordmark,
        container(
            row![
                icon_button(SETTINGS_ICON, Message::OpenSettings),
                Space::new().width(12),
                icon_button(HELP_ICON, Message::OpenHelp),
            ]
            .align_y(iced::Alignment::Center),
        )
        .width(Length::Fill)
        .align_right(Length::Fill),
    ]
    .align_y(iced::Alignment::Center)
    .padding([14, 16]);

    let steps = row![
        source_step(app),
        step_line(),
        target_step(app),
        step_line(),
        flash_step(app),
    ]
    .align_y(iced::Alignment::Start);

    let notice: Element<'_, Message> = match &app.notice {
        Some(n) => text(n.as_str()).size(14).color(DANGER).into(),
        None => Space::new().height(0).into(),
    };

    // The steps sit in the middle of the space below the header; the notice stays at the bottom.
    column![
        header,
        Space::new().height(Length::FillPortion(1)),
        container(steps).padding([0, 55]).width(Length::Fill),
        Space::new().height(Length::FillPortion(1)),
        container(notice).padding([0, 55]).width(Length::Fill),
    ]
    .into()
}

/// The line between two steps: 2px tall, at the middle of the 40px step icons (StepBorder).
fn step_line() -> Element<'static, Message> {
    column![
        Space::new().height(19),
        container(Space::new().width(Length::Fill).height(2))
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(line())),
                ..Default::default()
            }),
    ]
    .width(75)
    .into()
}

fn source_step(app: &App) -> Element<'_, Message> {
    let picked = app.image.as_ref();
    let disabled = is_flashing(app);
    let body: Element<'_, Message> = match picked {
        Some(p) => {
            let title = p.file_name().and_then(|n| n.to_str()).unwrap_or("image").to_string();
            let detail = source::file_size(p).map(human_bytes).unwrap_or_default();
            column![
                text(title).size(18).color(ink()).align_x(iced::alignment::Horizontal::Center),
                text(detail).size(14).color(soft()),
                step_button("Change", !disabled, SECONDARY_BG, Message::PickImage),
            ]
            .spacing(10)
            .align_x(iced::alignment::Horizontal::Center)
            .into()
        }
        None => step_button("Select source", !disabled, PRIMARY, Message::PickImage),
    };
    step_column(
        icon(IMAGE_ICON, 40.0, if picked.is_some() { ink() } else { soft() }),
        body,
        18.0,
    )
}

fn target_step(app: &App) -> Element<'_, Message> {
    let has_image = app.image.is_some();
    let flashing = is_flashing(app);
    let chosen = app.selected.and_then(|i| app.disks.get(i));
    let body: Element<'_, Message> = match chosen {
        Some(disk) => {
            let letters = disk.volumes.iter().map(|c| format!("{c}:")).collect::<Vec<_>>().join(" ");
            column![
                text(letters).size(18).color(ink()).align_x(iced::alignment::Horizontal::Center),
                text(human_bytes(disk.size)).size(14).color(soft()),
                step_button("Change", has_image && !flashing, SECONDARY_BG, Message::OpenDrivePicker),
            ]
            .spacing(10)
            .align_x(iced::alignment::Horizontal::Center)
            .into()
        }
        None => step_button("Select target", has_image && !flashing, PRIMARY, Message::OpenDrivePicker),
    };
    step_column(
        icon(DRIVE_ICON, 40.0, if chosen.is_some() { ink() } else { soft() }),
        body,
        18.0,
    )
}

/// The third step: the flash icon, the Flash! button or progress block 30px below it, then the
/// speed and ETA line (Flash.tsx).
fn flash_step(app: &App) -> Element<'_, Message> {
    let ready = app.image.is_some() && app.selected.is_some();
    let (body, stats): (Element<'_, Message>, Element<'_, Message>) = match app.job.as_ref() {
        None => (
            step_button("Flash!", ready, PRIMARY, Message::Flash),
            Space::new().height(0).into(),
        ),
        Some(job) => (job_status(job), speed_line(job)),
    };
    let icon_color = if ready || app.job.is_some() { ink() } else { soft() };
    column![
        icon_size(FLASH_ICON, 27.0, 40.0, icon_color),
        Space::new().height(30),
        body,
        stats,
    ]
    .width(180)
    .align_x(iced::alignment::Horizontal::Center)
    .into()
}

/// The speed and ETA line under the progress bar (Flash.tsx: "{speed} MB/s" and "ETA: {eta}").
fn speed_line(job: &Job) -> Element<'_, Message> {
    if job.stage() != Stage::Writing {
        return Space::new().height(0).into();
    }
    let Some(speed) = job.speed_mb_s() else {
        return Space::new().height(0).into();
    };
    let eta = job.eta_secs().map(format_eta).unwrap_or_default();
    row![
        text(format!("{speed:.2} MB/s")).size(14).color(STATS),
        Space::new().width(Length::Fill),
        text(format!("ETA: {eta}")).size(14).color(STATS),
    ]
    .width(180)
    .into()
}

fn format_eta(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    format!("{}m{}s", total / 60, total % 60)
}

/// The progress block shown in place of the Flash! button (progress-button.tsx).
fn job_status(job: &Job) -> Element<'_, Message> {
    let pct = (job.fraction() * 100.0).round() as u32;
    match job.stage() {
        Stage::Idle => text("Starting...").size(16).color(soft()).into(),
        Stage::Writing => progress_block("Flashing...", pct, FLASHING),
        Stage::Verifying => progress_block("Validating...", pct, VERIFYING),
        Stage::Done => column![
            text("Completed").size(18).color(SUCCESS),
            step_button("Flash another", true, PRIMARY, Message::FlashAnother),
        ]
        .spacing(12)
        .align_x(iced::alignment::Horizontal::Center)
        .into(),
        Stage::Failed => column![
            text("Failed").size(18).color(DANGER),
            text(job.error().unwrap_or_default()).size(13).color(soft()),
            step_button("Flash another", true, PRIMARY, Message::FlashAnother),
        ]
        .spacing(10)
        .align_x(iced::alignment::Horizontal::Center)
        .into(),
    }
}

fn progress_block(label: &str, pct: u32, color: Color) -> Element<'static, Message> {
    column![
        row![
            text(format!("{label} ")).size(16).color(ink()),
            text(format!("{pct}%")).size(16).color(color),
        ],
        progress_bar(0.0..=1.0, pct as f32 / 100.0)
            .length(Length::Fill)
            .girth(12)
            .style(move |_| progress_bar::Style {
                background: Background::Color(track()),
                bar: Background::Color(color),
                border: Border {
                    radius: 14.0.into(),
                    ..Default::default()
                },
            }),
    ]
    .spacing(6)
    .width(180)
    .into()
}

fn step_column<'a>(icon_el: Element<'a, Message>, body: Element<'a, Message>, gap: f32) -> Element<'a, Message> {
    column![icon_el, Space::new().height(gap), body]
        .width(180)
        .align_x(iced::alignment::Horizontal::Center)
        .into()
}

/// A rounded step button, 180 wide and 48 tall, as in the original theme (button radius 24px).
fn step_button<'a>(label: &'a str, enabled: bool, fill: Color, on_press: Message) -> Element<'a, Message> {
    let text_color = if fill == SECONDARY_BG { Color::BLACK } else { Color::WHITE };
    button(
        container(text(label).size(16))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .width(180)
    .height(48)
    .padding(0)
    .on_press_maybe(enabled.then_some(on_press))
    .style(move |_, status| {
        let (bg, fg) = if !enabled {
            (disabled_bg(), DISABLED_TEXT)
        } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
            (lighten(fill), text_color)
        } else {
            (fill, text_color)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                radius: 24.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    })
    .into()
}

fn lighten(c: Color) -> Color {
    Color {
        r: (c.r + 0.06).min(1.0),
        g: (c.g + 0.06).min(1.0),
        b: (c.b + 0.06).min(1.0),
        a: c.a,
    }
}

fn view_drive_picker(app: &App) -> Element<'_, Message> {
    let mut list = column![].spacing(8);
    if app.disks.is_empty() {
        list = list.push(text("Plug a target drive").size(16).color(soft()));
    }
    for (i, disk) in app.disks.iter().enumerate() {
        let picked = app.selected == Some(i);
        let letters = disk.volumes.iter().map(|c| format!("{c}:")).collect::<Vec<_>>().join(" ");
        let label = row![
            column![
                text(letters).size(18).color(ink()),
                text(format!("{} · removable", human_bytes(disk.size))).size(13).color(soft()),
            ]
            .spacing(2)
            .width(Length::Fill),
            if picked {
                icon(CHECK_ICON, 18.0, ink())
            } else {
                Space::new().width(18).into()
            },
        ]
        .align_y(iced::Alignment::Center);
        list = list.push(
            button(label)
                .on_press(Message::SelectDisk(i))
                .padding([10, 14])
                .width(Length::Fill)
                .style(move |_, status| {
                    let bg = if picked {
                        PRIMARY
                    } else if matches!(status, button::Status::Hovered) {
                        Color::from_rgba(1.0, 1.0, 1.0, 0.08)
                    } else {
                        Color::from_rgba(0.0, 0.0, 0.0, 0.12)
                    };
                    button::Style {
                        background: Some(Background::Color(bg)),
                        text_color: ink(),
                        border: Border {
                            radius: 12.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    }
                }),
        );
    }
    let footer = row![
        step_button("Cancel", true, SECONDARY_BG, Message::CloseDrivePicker),
        Space::new().width(Length::Fill),
        step_button("Refresh", true, PRIMARY, Message::Refresh),
        step_button("Done", app.selected.is_some(), PRIMARY, Message::CloseDrivePicker),
    ]
    .spacing(12);

    container(
        column![
            text("Select target").size(24).color(ink()),
            text("Only removable drives are listed. The system drive is never offered.")
                .size(14)
                .color(soft()),
            scrollable(list).height(Length::Fill),
            footer,
        ]
        .spacing(14),
    )
    .padding([28, 55])
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// The settings modal (components/settings/settings.tsx). Only the setting the Rust app uses is
/// listed: error reporting (ADR-009) and auto-update (ADR-010) are not part of this build.
fn view_settings(app: &App) -> Element<'_, Message> {
    let light_mode = row![
        text("Light mode").size(16).color(ink()).width(Length::Fill),
        toggler(light()).on_toggle(Message::SetLightMode),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);

    let trim = row![
        text("Trim unallocated space on raw images (in ext-type partitions)")
            .size(16)
            .color(ink())
            .width(Length::Fill),
        toggler(app.auto_blockmapping).on_toggle(Message::SetAutoBlockmapping),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);

    container(
        column![
            text("Settings").size(24).color(ink()),
            light_mode,
            trim,
            Space::new().height(Length::Fill),
            row![
                Space::new().width(Length::Fill),
                step_button("Done", true, PRIMARY, Message::CloseSettings),
            ],
        ]
        .spacing(24),
    )
    .padding([28, 55])
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

fn icon_button(bytes: &'static [u8], on_press: Message) -> Element<'static, Message> {
    button(icon(bytes, 16.0, soft()))
        .on_press(on_press)
        .padding(4)
        .style(|_, status| button::Style {
            background: None,
            text_color: if matches!(status, button::Status::Hovered) { ink() } else { soft() },
            ..Default::default()
        })
        .into()
}

fn icon(bytes: &'static [u8], size: f32, color: Color) -> Element<'static, Message> {
    icon_size(bytes, size, size, color)
}

fn icon_size(bytes: &'static [u8], width: f32, height: f32, color: Color) -> Element<'static, Message> {
    svg(svg::Handle::from_memory(bytes))
        .width(width)
        .height(height)
        .style(move |_, _| svg::Style { color: Some(color) })
        .into()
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

/// The window icon: the upstream Etcher icon (assets/icon.png), decoded to RGBA.
fn app_icon() -> Option<iced::window::Icon> {
    let mut reader = png::Decoder::new(APP_ICON).read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    buf.truncate(info.buffer_size());
    iced::window::icon::from_rgba(buf, info.width, info.height).ok()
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
            screen: Screen::Main,
            image: None,
            disks: Vec::new(),
            selected: None,
            notice: None,
            job: None,
            auto_blockmapping: true,
        }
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
    fn the_drive_picker_needs_an_image_first() {
        let mut a = app();
        let _ = update(&mut a, Message::OpenDrivePicker);
        assert_eq!(a.screen, Screen::Main);
        a.image = Some(PathBuf::from("x.img"));
        let _ = update(&mut a, Message::OpenDrivePicker);
        assert_eq!(a.screen, Screen::DrivePicker);
        let _ = update(&mut a, Message::CloseDrivePicker);
        assert_eq!(a.screen, Screen::Main);
    }

    #[test]
    fn settings_open_and_close() {
        let mut a = app();
        let _ = update(&mut a, Message::OpenSettings);
        assert_eq!(a.screen, Screen::Settings);
        let _ = update(&mut a, Message::CloseSettings);
        assert_eq!(a.screen, Screen::Main);
    }

    #[test]
    fn a_failed_listing_shows_a_notice() {
        let mut a = app();
        let _ = update(&mut a, Message::DisksLoaded(Err("access denied".into())));
        assert!(a.notice.as_deref().unwrap_or("").contains("access denied"));
    }

    #[test]
    fn sizes_and_eta_read_naturally() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(4_027_580_416), "4.0 GB");
        assert_eq!(human_bytes(2_520_776_704), "2.5 GB");
        assert_eq!(format_eta(75.4), "1m15s");
        assert_eq!(format_eta(9.0), "0m9s");
    }
}
