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
use iced::widget::{button, column, container, mouse_area, progress_bar, row, scrollable, stack, svg, text, text_input, toggler, Space};
use iced::{Background, Border, Color, Element, Font, Length, Size, Subscription, Task, Theme};

use crate::job::{self, Job, Stage};
use crate::{mica, settings, source, win};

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
const FILE_ICON: &[u8] = include_bytes!("../assets/lucide/file.svg");
const LINK_ICON: &[u8] = include_bytes!("../assets/lucide/link.svg");
const COPY_ICON: &[u8] = include_bytes!("../assets/lucide/copy.svg");
const TRIANGLE_ICON: &[u8] = include_bytes!("../assets/lucide/triangle-alert.svg");
const CIRCLE_CHECK_ICON: &[u8] = include_bytes!("../assets/lucide/circle-check.svg");
const TGT_ICON: &[u8] = include_bytes!("../assets/brand/tgt.svg");
/// The original's large-drive threshold: LARGE_DRIVE_SIZE in shared/drive-constraints.ts.
const LARGE_DRIVE_BYTES: u64 = 128_000_000_000;
// Modal colours (rendition's white card, styled-components.tsx Modal, drive-status-warning-modal).
const DARK_TEXT: Color = rgb(0x2f, 0x30, 0x33);
const MODAL_BORDER: Color = rgb(0x2a, 0x50, 0x6f);
const WARNING: Color = rgb(0xfc, 0xa3, 0x21); // colors.warning / the warning triangle
const WARNING_BG: Color = rgb(0xff, 0xf5, 0xe6);
const SUB_BLUE: Color = rgb(0x5b, 0x82, 0xa7); // the "N found" count
const GREY_TEXT: Color = rgb(0x7e, 0x80, 0x85); // the finish page's grey (FlashResults)

/// A dialog over the main screen (the original's Modal and SmallModal).
#[derive(Debug, Clone)]
enum Dialog {
    /// A failed write: "Attention" with the message, Retry or Cancel.
    Attention(String),
    /// A drive over 128 GB: "WARNING!", Yes I'm sure or Change target.
    LargeDrive,
    /// Flash from URL: the URL box, OK or Cancel.
    Url,
}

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
    /// The source flow under the pointer (FlowSelector's onMouseEnter), if any.
    flow_hover: Option<usize>,
    /// The dialog on top of the main screen, if any.
    dialog: Option<Dialog>,
    /// The text in the Flash from URL box.
    url: String,
    /// The app window, once it has opened (the Mica backdrop is applied to it).
    window: Option<iced::window::Id>,
}

#[derive(Debug, Clone)]
pub enum Message {
    PickImage,
    ImagePicked(Option<PathBuf>),
    ClearImage,
    FlowHover(Option<usize>),
    CancelFlash,
    SkipValidation,
    RetryFlash,
    CancelAttention,
    ConfirmLargeDrive,
    ChangeTarget,
    OpenUrl,
    UrlInput(String),
    UrlOk,
    CloseDialog,
    /// The Settings choice between Etcher's theme (false) and the Windows Mica theme (true).
    SetWindowsTheme(bool),
    /// The app window has opened: its id, to apply the Mica backdrop to it.
    WindowOpened(iced::window::Id),
    /// A source flow that this build does not have yet (names it in the notice).
    NotBuilt(&'static str),
    OpenDrivePicker,
    CloseDrivePicker,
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
        .title("balenaEtcher")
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
            // Transparent only for the Windows theme (mica.rs); the Etcher theme is opaque.
            transparent: WINDOWS_THEME_AVAILABLE,
            ..Default::default()
        })
        .style(|_: &App, _: &Theme| iced::theme::Style {
            background_color: window_bg(),
            text_color: ink(),
        })
        .run()
}

/// Whether the Windows 11 Mica theme is on (settings key WINDOWS_THEME). Read by the window
/// background, the title bar and the Settings card.
static MICA: AtomicBool = AtomicBool::new(false);

/// The Windows theme is off until its client area shows the Mica backdrop. With the current
/// renderer it comes out white (DX12, Vulkan) or black (OpenGL); see mica.rs and ADR-017.
const WINDOWS_THEME_AVAILABLE: bool = false;

fn mica() -> bool {
    WINDOWS_THEME_AVAILABLE && MICA.load(Ordering::Relaxed)
}

/// The background of the window's root: transparent under Mica, so the backdrop shows.
fn window_bg() -> Color {
    if mica() {
        Color::TRANSPARENT
    } else {
        bg()
    }
}

/// Applies the Mica backdrop and the title bar colour to the window, if it is open.
fn apply_window_theme(app: &App) -> Task<Message> {
    match app.window {
        Some(id) if WINDOWS_THEME_AVAILABLE => {
            let (mica, dark) = (mica(), !light());
            iced::window::run(id, move |window: &dyn iced::window::Window| {
                mica::apply(window, mica, dark)
            })
            .discard()
        }
        _ => Task::none(),
    }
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
        flow_hover: None,
        dialog: None,
        url: String::new(),
        window: None,
    };
    LIGHT.store(settings::get_bool(settings::LIGHT_MODE, false), Ordering::Relaxed);
    MICA.store(settings::get_bool(settings::WINDOWS_THEME, false), Ordering::Relaxed);
    #[cfg(feature = "preview")]
    {
        let mut app = app;
        if apply_preview(&mut app) {
            return (app, Task::none());
        }
        return (app, load_disks());
    }
    #[cfg(not(feature = "preview"))]
    (app, load_disks())
}

/// Screenshot preview (feature `preview`): ETCHER_PREVIEW picks a state, ETCHER_PREVIEW_IMAGE the
/// image file. Returns false when no preview is asked for. Writes nothing.
#[cfg(feature = "preview")]
fn apply_preview(app: &mut App) -> bool {
    let Ok(mode) = std::env::var("ETCHER_PREVIEW") else { return false };
    if std::env::var("ETCHER_PREVIEW_MICA").is_ok() {
        MICA.store(true, Ordering::Relaxed);
    }
    if let Ok(image) = std::env::var("ETCHER_PREVIEW_IMAGE") {
        app.image = Some(PathBuf::from(image));
    }
    app.disks = vec![win::Disk {
        number: 4,
        size: 4_027_580_416,
        removable: true,
        holds_system: false,
        volumes: vec!['F'],
        model: "UFD 2.0 Silicon-Power4G USB Device".into(),
    }];
    app.selected = Some(0);
    match mode.as_str() {
        "picker" => app.screen = Screen::DrivePicker,
        "starting" => app.job = Some(job::Job::preview(Stage::Idle, 0.0, None, false)),
        "flashing" => app.job = Some(job::Job::preview(Stage::Writing, 0.45, None, false)),
        "validating" => app.job = Some(job::Job::preview(Stage::Verifying, 0.6, None, false)),
        "finishing" => app.job = Some(job::Job::preview(Stage::Writing, 1.0, None, false)),
        "done" => app.job = Some(job::Job::preview(Stage::Done, 1.0, None, false)),
        "skipped" => app.job = Some(job::Job::preview(Stage::Done, 1.0, None, true)),
        "failed" => {
            app.job = Some(job::Job::preview(Stage::Failed, 0.3, Some("The write failed: the drive stopped responding."), false));
            app.dialog = Some(Dialog::Attention("The write failed: the drive stopped responding.".into()));
        }
        "attention" => {
            app.job = Some(job::Job::preview(Stage::Failed, 0.3, Some("The write failed: the drive stopped responding."), false));
            app.dialog = Some(Dialog::Attention("The write failed: the drive stopped responding.".into()));
        }
        "large" => {
            app.disks[0].size = 200_000_000_000;
            app.dialog = Some(Dialog::LargeDrive);
        }
        "url" => app.dialog = Some(Dialog::Url),
        "settings" => app.screen = Screen::Settings,
        _ => return false,
    }
    true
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
    let ticks = if is_flashing(app) {
        iced::time::every(Duration::from_millis(150)).map(|_| Message::Tick)
    } else {
        Subscription::none()
    };
    // The window's id, when it opens, for the Mica backdrop.
    let opened = iced::window::open_events().map(Message::WindowOpened);
    Subscription::batch([ticks, opened])
}

fn is_flashing(app: &App) -> bool {
    app.job.as_ref().map(|j| j.stage() != Stage::Done).unwrap_or(false)
}

fn start_flash(app: &mut App) {
    if let (Some(image), Some(i)) = (app.image.clone(), app.selected) {
        if let Some(disk) = app.disks.get(i).cloned() {
            let job = Job::new();
            job::start(job.clone(), image, disk);
            app.job = Some(job);
        }
    }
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
        Message::FlowHover(hover) => {
            app.flow_hover = hover;
            Task::none()
        }
        Message::NotBuilt(label) => {
            app.notice = Some(format!("{label} is not built yet."));
            Task::none()
        }
        Message::ClearImage => {
            // The original's Cancel link calls deselectImage: the source step is empty again.
            app.image = None;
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
            let large = app
                .selected
                .and_then(|i| app.disks.get(i))
                .is_some_and(|d| d.size > LARGE_DRIVE_BYTES);
            if large {
                app.dialog = Some(Dialog::LargeDrive);
            } else {
                start_flash(app);
            }
            Task::none()
        }
        Message::FlashAnother => {
            // The original's restart(): the targets are cleared and the image stays selected.
            app.job = None;
            app.selected = None;
            Task::none()
        }
        Message::RetryFlash => {
            app.job = None;
            app.dialog = None;
            Task::none()
        }
        Message::CancelAttention => {
            app.job = None;
            app.dialog = None;
            app.selected = None;
            Task::none()
        }
        Message::ConfirmLargeDrive => {
            app.dialog = None;
            start_flash(app);
            Task::none()
        }
        Message::ChangeTarget => {
            app.dialog = None;
            app.screen = Screen::DrivePicker;
            load_disks()
        }
        Message::OpenUrl => {
            app.dialog = Some(Dialog::Url);
            Task::none()
        }
        Message::UrlInput(value) => {
            app.url = value;
            Task::none()
        }
        Message::UrlOk => {
            // Downloading from a URL is not part of this build yet.
            app.dialog = None;
            app.notice = Some("Flash from URL is not built yet.".into());
            Task::none()
        }
        Message::CloseDialog => {
            app.dialog = None;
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
            // The title bar follows the light or dark mode.
            apply_window_theme(app)
        }
        Message::SetWindowsTheme(value) => {
            MICA.store(value, Ordering::Relaxed);
            if let Err(e) = settings::set_bool(settings::WINDOWS_THEME, value) {
                app.notice = Some(format!("Could not save settings: {e}"));
            }
            apply_window_theme(app)
        }
        Message::WindowOpened(id) => {
            app.window = Some(id);
            apply_window_theme(app)
        }
        Message::OpenHelp => {
            // Opens the support page in the default browser, as the original does.
            if let Err(e) = std::process::Command::new("explorer.exe").arg(SUPPORT_URL).spawn() {
                app.notice = Some(format!("Could not open the help page: {e}"));
            }
            Task::none()
        }
        Message::Tick => {
            // A cancelled write has stopped: clear the job so the Flash! button returns. A failed
            // write opens the "Attention" dialog once (flash-state errors in Flash.tsx).
            if let Some(job) = app.job.clone() {
                match job.stage() {
                    Stage::Cancelled => app.job = None,
                    Stage::Failed if app.dialog.is_none() => {
                        app.dialog = Some(Dialog::Attention(
                            job.error().unwrap_or_else(|| "Something went wrong.".into()),
                        ));
                    }
                    _ => {}
                }
            }
            Task::none()
        }
        Message::CancelFlash => {
            if let Some(job) = &app.job {
                job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            Task::none()
        }
        Message::SkipValidation => {
            if let Some(job) = &app.job {
                job.skip.store(true, std::sync::atomic::Ordering::Relaxed);
            }
            Task::none()
        }
    }
}

// ---- view --------------------------------------------------------------------------------------

fn view(app: &App) -> Element<'_, Message> {
    let body = {
        let finished = app.job.as_ref().is_some_and(|j| j.stage() == Stage::Done);
        let base = if finished { view_finish(app) } else { view_main(app) };
        let card = match (&app.dialog, app.screen) {
            (Some(Dialog::Attention(message)), _) => Some(attention_card(message)),
            (Some(Dialog::LargeDrive), _) => Some(large_drive_card(app)),
            (Some(Dialog::Url), _) => Some(url_card(app)),
            (None, Screen::DrivePicker) => Some(picker_card(app)),
            (None, Screen::Settings) => Some(settings_card(app)),
            _ => None,
        };
        match card {
            Some(card) => overlay(base, card),
            None => base,
        }
    };
    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(window_bg())),
            ..Default::default()
        })
        .into()
}

fn view_main(app: &App) -> Element<'_, Message> {
    let header = header_bar();

    // Three 200px steps. Their centres sit at about 158, 398 and 632 of the 800px window, as in the
    // original (MainPage margin 55px). The 120px lines (StepBorder) are drawn over the gaps at
    // icon height, so they are a layer on top of the steps row, not part of it.
    let steps_row = row![
        source_step(app),
        Space::new().width(43),
        target_step(app),
        Space::new().width(34),
        flash_step(app),
    ]
    .align_y(iced::Alignment::Start);
    let lines = column![
        Space::new().height(19),
        row![
            Space::new().width(210),
            step_line(),
            Space::new().width(135),
            step_line(),
        ],
    ];
    let steps = stack![
        container(steps_row).padding([0, 55]).width(Length::Fill),
        lines,
    ]
    .width(Length::Fill);

    let notice: Element<'_, Message> = match &app.notice {
        Some(n) => text(n.as_str()).size(14).color(DANGER).into(),
        None => Space::new().height(0).into(),
    };

    // The steps sit in the middle of the space below the header; the notice stays at the bottom.
    column![
        header,
        Space::new().height(Length::FillPortion(4)),
        container(steps).width(Length::Fill),
        Space::new().height(Length::FillPortion(5)),
        container(notice).padding([0, 55]).width(Length::Fill),
    ]
    .into()
}

/// The header: the wordmark centred, the settings and help icons at the right (MainPage.tsx).
fn header_bar() -> Element<'static, Message> {
    let wordmark = svg(wordmark()).width(123).height(22);
    row![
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
    .padding([14, 16])
    .into()
}

/// The line between two steps: 2px tall, at the middle of the 40px step icons (StepBorder).
fn step_line() -> Element<'static, Message> {
    container(Space::new().width(120).height(2))
        .style(|_| container::Style {
            background: Some(Background::Color(line())),
            ..Default::default()
        })
        .into()
}

fn source_step(app: &App) -> Element<'_, Message> {
    let picked = app.image.as_ref();
    let disabled = is_flashing(app);
    let body: Element<'_, Message> = match picked {
        Some(p) => {
            // StepNameButton, then the Cancel link (mb 14), then the size (DetailsText).
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("image");
            let detail = source::file_size(p).map(human_bytes).unwrap_or_default();
            column![
                container(text(middle_ellipsis(name, 20)).size(16).color(ink()))
                    .height(52)
                    .align_y(iced::alignment::Vertical::Center),
                // The original drops the Cancel link while flashing (`!flashing && !imageLoading`).
                if disabled {
                    Space::new().height(0).into()
                } else {
                    link_button("Cancel", true, Message::ClearImage)
                },
                Space::new().height(if disabled { 0 } else { 13 }),
                text(detail).size(16).color(DISABLED_TEXT),
            ]
            .align_x(iced::alignment::Horizontal::Center)
            .into()
        }
        None => {
            // The original's three source flows (FlowSelector). The first is the default and is
            // cyan until the pointer is over one of them; then the hovered flow is cyan.
            let hovered = app.flow_hover;
            let primary = |i: usize| match hovered {
                None => i == 0,
                Some(j) => j == i,
            };
            column![
                flow_button(0, "Flash from file", FILE_ICON, primary(0), Message::PickImage),
                flow_button(1, "Flash from URL", LINK_ICON, primary(1), Message::OpenUrl),
                flow_button(2, "Clone drive", COPY_ICON, primary(2), Message::NotBuilt("Clone drive")),
            ]
            .into()
        }
    };
    step_column(
        icon(IMAGE_ICON, 40.0, if picked.is_some() { ink() } else { soft() }),
        body,
        30.0,
    )
}

fn target_step(app: &App) -> Element<'_, Message> {
    let has_image = app.image.is_some();
    let flashing = is_flashing(app);
    let chosen = app.selected.and_then(|i| app.disks.get(i));
    let body: Element<'_, Message> = match chosen {
        Some(disk) => {
            // The device name (as the original's drive description), then Change, then the size.
            let name = if disk.model.is_empty() { "Untitled Device" } else { disk.model.as_str() };
            column![
                container(text(middle_ellipsis(name, 20)).size(16).color(ink()))
                    .height(52)
                    .align_y(iced::alignment::Vertical::Center),
                // The original drops the Change link while flashing (`!props.flashing`).
                if flashing {
                    Space::new().height(0).into()
                } else {
                    link_button("Change", has_image, Message::OpenDrivePicker)
                },
                Space::new().height(if flashing { 0 } else { 13 }),
                text(human_bytes(disk.size)).size(16).color(DISABLED_TEXT),
            ]
            .align_x(iced::alignment::Horizontal::Center)
            .into()
        }
        None => step_button("Select target", has_image && !flashing, PRIMARY, Message::OpenDrivePicker),
    };
    step_column(
        icon(DRIVE_ICON, 40.0, if chosen.is_some() { ink() } else { soft() }),
        body,
        30.0,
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
    .width(200)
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
    .width(200)
    .into()
}

fn format_eta(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    format!("{}m{}s", total / 60, total % 60)
}

/// The progress block shown in place of the Flash! button (ProgressButton, progress-button.tsx):
/// a status line with the position and a Cancel (or Skip) link, then a 12px bar. The original's
/// status strings are used: Starting..., Flashing..., Validating..., and Finishing... at 100%.
fn job_status(job: &Job) -> Element<'_, Message> {
    let pct = (job.fraction() * 100.0).round() as u32;
    match job.stage() {
        Stage::Idle => progress_block("Starting...", None, None, 0.0, track()),
        Stage::Writing if pct >= 100 => progress_block("Finishing...", None, None, 1.0, FLASHING),
        Stage::Writing => progress_block(
            "Flashing...",
            Some((format!("{pct}%"), FLASHING)),
            Some(("Cancel", Message::CancelFlash)),
            pct as f32 / 100.0,
            FLASHING,
        ),
        Stage::Verifying if pct >= 100 => progress_block("Finishing...", None, None, 1.0, VERIFYING),
        Stage::Verifying => progress_block(
            "Validating...",
            Some((format!("{pct}%"), VERIFYING)),
            Some(("Skip", Message::SkipValidation)),
            pct as f32 / 100.0,
            VERIFYING,
        ),
        // The finish page replaces the main screen; a failure opens the Attention dialog.
        Stage::Done | Stage::Failed | Stage::Cancelled => Space::new().height(0).into(),
    }
}

/// The semibold face the original's progress line uses (fontWeight 600).
fn semibold() -> Font {
    Font {
        family: Family::Name("Source Sans Pro"),
        weight: iced::font::Weight::Semibold,
        ..Font::DEFAULT
    }
}

fn progress_block(
    status: &str,
    position: Option<(String, Color)>,
    link: Option<(&'static str, Message)>,
    fraction: f32,
    bar: Color,
) -> Element<'static, Message> {
    let mut head = row![text(format!("{status} ")).font(semibold()).size(16).color(WHITE)]
        .align_y(iced::Alignment::Center);
    if let Some((pos, color)) = position {
        head = head.push(text(pos).font(semibold()).size(16).color(color));
    }
    head = head.push(Space::new().width(Length::Fill));
    if let Some((label, message)) = link {
        head = head.push(progress_link(label, message));
    }
    column![
        // 42px above the progress line, against 30px above the Flash! button (marginTop).
        Space::new().height(12),
        head,
        Space::new().height(6),
        progress_bar(0.0..=1.0, fraction)
            .length(Length::Fill)
            .girth(12)
            .style(move |_| progress_bar::Style {
                background: Background::Color(track()),
                bar: Background::Color(bar),
                border: Border {
                    radius: 14.0.into(),
                    ..Default::default()
                },
            }),
    ]
    .width(200)
    .into()
}

/// The Cancel and Skip links on the progress line: 14px semibold, primary colour, no fill.
fn progress_link(label: &'static str, on_press: Message) -> Element<'static, Message> {
    button(text(label).font(semibold()).size(14))
        .padding(0)
        .on_press(on_press)
        .style(|_, status| button::Style {
            background: None,
            text_color: if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                rgb(0x8f, 0x92, 0x97)
            } else {
                PRIMARY
            },
            ..Default::default()
        })
        .into()
}

fn step_column<'a>(icon_el: Element<'a, Message>, body: Element<'a, Message>, gap: f32) -> Element<'a, Message> {
    column![icon_el, Space::new().height(gap), body]
        .width(200)
        .align_x(iced::alignment::Horizontal::Center)
        .into()
}

/// A rounded step button, 200 wide and 48 tall, as in the original theme (button radius 24px).
fn step_button<'a>(label: &'a str, enabled: bool, fill: Color, on_press: Message) -> Element<'a, Message> {
    let text_color = if fill == SECONDARY_BG { Color::BLACK } else { Color::WHITE };
    button(
        container(text(label).size(16))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .width(200)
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

/// One source flow: an icon and a label in a 200x48 pill. Plain (white at 70%) unless `primary`
/// (cyan). Pointer enter and exit report to the app, which decides the default (FlowSelector).
fn flow_button(index: usize, label: &'static str, icon_bytes: &'static [u8], primary: bool, on_press: Message) -> Element<'static, Message> {
    let fg = if primary { WHITE } else { Color::from_rgba(1.0, 1.0, 1.0, 0.7) };
    let content = row![icon(icon_bytes, 16.0, fg), text(label).size(16).color(fg)]
        .spacing(8)
        .align_y(iced::Alignment::Center);
    let pill = button(
        container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .width(200)
    .height(48)
    .padding(0)
    .on_press(on_press)
    .style(move |_, _| button::Style {
        background: primary.then_some(Background::Color(PRIMARY)),
        text_color: fg,
        border: Border {
            radius: 24.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });
    mouse_area(pill)
        .on_enter(Message::FlowHover(Some(index)))
        .on_exit(Message::FlowHover(None))
        .into()
}

/// A text link in the primary colour, as the original's `ChangeButton plain`: 14px, no fill.
fn link_button(label: &str, enabled: bool, on_press: Message) -> Element<'static, Message> {
    button(text(label.to_string()).size(14))
        .padding(0)
        .on_press_maybe(enabled.then_some(on_press))
        .style(move |_, status| {
            let color = if !enabled {
                DISABLED_TEXT
            } else if matches!(status, button::Status::Hovered | button::Status::Pressed) {
                rgb(0x8f, 0x92, 0x97)
            } else {
                PRIMARY
            };
            button::Style {
                background: None,
                text_color: color,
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


/// The settings modal (components/settings/settings.tsx). Only the setting the Rust app uses is
/// listed: error reporting (ADR-009) and auto-update (ADR-010) are not part of this build.
/// The Theme choice: Etcher's own theme, or the Windows 11 Mica theme.
fn theme_row() -> Element<'static, Message> {
    let windows = mica();
    row![
        text("Theme").size(16).color(DARK_TEXT).width(Length::Fill),
        theme_choice("Etcher", !windows, true, Message::SetWindowsTheme(false)),
        theme_choice(
            "Windows",
            windows,
            WINDOWS_THEME_AVAILABLE && mica::supported(),
            Message::SetWindowsTheme(true),
        ),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center)
    .into()
}

/// One of the two theme choices: a 110x36 pill, solid when it is the current one.
fn theme_choice(label: &'static str, selected: bool, enabled: bool, on_press: Message) -> Element<'static, Message> {
    let disabled = rgb(0xc8, 0xcb, 0xcf);
    button(
        container(text(label).size(14))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .width(110)
    .height(36)
    .padding(0)
    .on_press_maybe(enabled.then_some(on_press))
    .style(move |_, _| {
        let edge = if !enabled { disabled } else { MODAL_BORDER };
        button::Style {
            background: Some(Background::Color(if selected { PRIMARY } else { Color::WHITE })),
            text_color: if selected { WHITE } else { edge },
            border: Border {
                color: if selected { PRIMARY } else { edge },
                width: 1.0,
                radius: 18.0.into(),
            },
            ..Default::default()
        }
    })
    .into()
}

/// Shown under the theme choice when the Windows theme cannot be used.
fn theme_note() -> Element<'static, Message> {
    let note = if !WINDOWS_THEME_AVAILABLE {
        "Not available yet: the window cannot show the Windows backdrop with this renderer."
    } else if !mica::supported() {
        "The Windows theme needs Windows 11 22H2 or later."
    } else {
        return Space::new().height(0).into();
    };
    text(note).size(13).color(GREY_TEXT).into()
}

/// The settings modal (components/settings/settings.tsx), as a card over the main screen. The
/// original's error-reporting and auto-update toggles are not in this build (ADR-009, ADR-010).
/// The Light mode switch is an addition of this build; the original has no such switch.
fn settings_card(app: &App) -> Element<'static, Message> {
    let trim = row![
        text("Trim unallocated space on raw images (in ext-type partitions)")
            .size(16)
            .color(DARK_TEXT)
            .width(Length::Fill),
        toggler(app.auto_blockmapping).on_toggle(Message::SetAutoBlockmapping),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);
    let light_mode = row![
        text("Light mode").size(16).color(DARK_TEXT).width(Length::Fill),
        toggler(light()).on_toggle(Message::SetLightMode),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);
    modal_card(
        776.0,
        text("Settings").size(24).color(DARK_TEXT).into(),
        column![trim, light_mode, theme_row(), theme_note()].spacing(14).into(),
        modal_button("OK".into(), true, PRIMARY, true, Message::CloseSettings),
    )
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

/// The original's `prettyBytes` (pretty-bytes): decimal units and three significant digits, with
/// trailing zeros dropped, so 4_027_580_416 reads "4.03 GB" and 596_000_000 reads "596 MB".
fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 9] = ["B", "kB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    let decimals = if value < 10.0 {
        2
    } else if value < 100.0 {
        1
    } else {
        0
    };
    let number = format!("{value:.decimals$}");
    let number = if number.contains('.') {
        number.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        number
    };
    format!("{number} {}", UNITS[unit])
}

/// The original's `middleEllipsis` (lib/gui/app/utils/middle-ellipsis.ts): a name longer than
/// `limit` keeps its first and last characters around an ellipsis.
fn middle_ellipsis(input: &str, limit: usize) -> String {
    let chars: Vec<char> = input.chars().collect();
    if chars.len() <= limit {
        return input.to_string();
    }
    let side = (limit - 1) / 2;
    let left: String = chars[..side].iter().collect();
    let right: String = chars[chars.len() - side..].iter().collect();
    format!("{left}…{right}")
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


// ---- dialogs and the finish page --------------------------------------------------------------

/// The original's dimmed page behind a dialog: the card is centred.
fn overlay<'a>(base: Element<'a, Message>, card: Element<'static, Message>) -> Element<'a, Message> {
    let layer = container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(|_| container::Style {
            background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.5))),
            ..Default::default()
        });
    stack![base, layer].into()
}

/// The original's Modal: a white card with a title, a body and a footer of buttons.
fn modal_card(
    width: f32,
    title: Element<'static, Message>,
    body: Element<'static, Message>,
    footer: Element<'static, Message>,
) -> Element<'static, Message> {
    container(column![
        container(title).padding([24, 30]).width(Length::Fill),
        container(body).padding([0, 30]).width(Length::Fill),
        container(footer)
            .padding([0, 30])
            .width(Length::Fill)
            .height(80)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    ])
    .width(width)
    .style(|_| container::Style {
        background: Some(Background::Color(Color::WHITE)),
        text_color: Some(DARK_TEXT),
        border: Border {
            radius: 7.0.into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .into()
}

/// A modal button, 200x48: solid (primary), or outlined in `accent` (the original's Cancel).
fn modal_button(label: String, primary: bool, accent: Color, enabled: bool, on_press: Message) -> Element<'static, Message> {
    button(
        container(text(label).size(16))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .width(200)
    .height(48)
    .padding(0)
    .on_press_maybe(enabled.then_some(on_press))
    .style(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let disabled_fill = rgb(0xc8, 0xcb, 0xcf);
        if primary {
            let fill = if !enabled {
                disabled_fill
            } else if hovered {
                lighten(accent)
            } else {
                accent
            };
            button::Style {
                background: Some(Background::Color(fill)),
                text_color: WHITE,
                border: Border {
                    radius: 24.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            }
        } else {
            let fg = if enabled { accent } else { disabled_fill };
            button::Style {
                background: Some(Background::Color(Color::WHITE)),
                text_color: fg,
                border: Border {
                    color: fg,
                    width: 1.0,
                    radius: 24.0.into(),
                },
                ..Default::default()
            }
        }
    })
    .into()
}

/// "Attention" (SmallModal, 400px): the message of a failed write, with Retry and Cancel.
fn attention_card(message: &str) -> Element<'static, Message> {
    modal_card(
        400.0,
        text("Attention").size(24).color(DARK_TEXT).into(),
        text(message.to_string()).size(16).color(DARK_TEXT).into(),
        row![
            modal_button("Cancel".into(), false, MODAL_BORDER, true, Message::CancelAttention),
            modal_button("Retry".into(), true, PRIMARY, true, Message::RetryFlash),
        ]
        .spacing(20)
        .into(),
    )
}

/// The large-drive warning (drive-status-warning-modal.tsx).
fn large_drive_card(app: &App) -> Element<'static, Message> {
    let (name, size) = app
        .selected
        .and_then(|i| app.disks.get(i))
        .map(|d| {
            let name = if d.model.is_empty() { "Untitled Device".to_string() } else { d.model.clone() };
            (name, human_bytes(d.size))
        })
        .unwrap_or_default();
    let badge = container(text("Large drive").size(13))
        .padding([2, 8])
        .style(|_| container::Style {
            background: Some(Background::Color(rgb(0xe6, 0xe6, 0xe6))),
            border: Border {
                radius: 4.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
    let title = column![
        icon(TRIANGLE_ICON, 32.0, WARNING),
        text("WARNING! ").size(24).color(WARNING),
    ]
    .align_x(iced::alignment::Horizontal::Center);
    let list = container(
        row![
            text(middle_ellipsis(&name, 28)).font(semibold()).size(16).color(DARK_TEXT),
            text(size).size(16).color(DARK_TEXT),
            badge,
        ]
        .spacing(12)
        .align_y(iced::Alignment::Center),
    )
    .padding([12, 16])
    .width(420)
    .style(|_| container::Style {
        background: Some(Background::Color(WARNING_BG)),
        ..Default::default()
    });
    let body = column![
        text("You are about to erase an unusually large drive").size(24).color(DARK_TEXT),
        Space::new().height(16),
        list,
        Space::new().height(16),
        text("Are you sure the selected drive is not a storage drive?")
            .font(semibold())
            .size(16)
            .color(DARK_TEXT),
    ]
    .align_x(iced::alignment::Horizontal::Center);
    // reverseFooterButtons: the action is on the left, the Change target cancel on the right.
    let footer = row![
        modal_button("Yes, I'm sure".into(), true, PRIMARY, true, Message::ConfirmLargeDrive),
        modal_button("Change target".into(), false, WARNING, true, Message::ChangeTarget),
    ]
    .spacing(20);
    modal_card(
        776.0,
        container(title)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .into(),
        container(body)
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .into(),
        footer.into(),
    )
}

/// "Use Image URL" (URLSelector). Downloading is not built yet, so OK says so.
fn url_card(app: &App) -> Element<'static, Message> {
    // A white field on the white card, as rendition's Input (the default style is for the dark page).
    let input = text_input("Enter a valid URL", &app.url)
        .on_input(Message::UrlInput)
        .padding(10)
        .size(16)
        .style(|_, _| text_input::Style {
            background: Background::Color(Color::WHITE),
            border: Border {
                color: rgb(0xc8, 0xcb, 0xcf),
                width: 1.0,
                radius: 4.0.into(),
            },
            icon: GREY_TEXT,
            placeholder: rgb(0x8f, 0x92, 0x97),
            value: DARK_TEXT,
            selection: rgb(0xb3, 0xdd, 0xf5),
        });
    let ok_enabled = !app.url.trim().is_empty();
    modal_card(
        776.0,
        text("Use Image URL").size(24).color(DARK_TEXT).into(),
        column![input].into(),
        row![
            modal_button("Cancel".into(), false, MODAL_BORDER, true, Message::CloseDialog),
            modal_button("OK".into(), true, PRIMARY, ok_enabled, Message::UrlOk),
        ]
        .spacing(20)
        .into(),
    )
}

/// The drive table (drive-selector.tsx): Name, Size and Location columns, a checkbox per row,
/// and Cancel and "Select N" in the footer.
fn picker_card(app: &App) -> Element<'static, Message> {
    let selected = usize::from(app.selected.is_some());
    let title = row![
        text("Select target").size(24).color(DARK_TEXT),
        text(format!("{} found", app.disks.len()))
            .size(11)
            .font(semibold())
            .color(SUB_BLUE),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);
    let body: Element<'static, Message> = if app.disks.is_empty() {
        column![
            icon(TGT_ICON, 40.0, DARK_TEXT),
            text("Plug a target drive").font(semibold()).size(16).color(DARK_TEXT),
        ]
        .spacing(12)
        .align_x(iced::alignment::Horizontal::Center)
        .width(Length::Fill)
        .into()
    } else {
        let head = row![
            // The row's padding (6), the checkbox (16) and the gap (10) come before the name.
            Space::new().width(32),
            text("Name").font(semibold()).size(13).color(DARK_TEXT).width(260),
            text("Size").font(semibold()).size(13).color(DARK_TEXT).width(100),
            text("Location").font(semibold()).size(13).color(DARK_TEXT).width(220),
        ]
        .align_y(iced::Alignment::Center);
        let mut list = column![].spacing(0);
        for (i, disk) in app.disks.iter().enumerate() {
            list = list.push(picker_row(i, disk, app.selected == Some(i)));
        }
        column![head, scrollable(list).height(Length::Fill)]
            .spacing(6)
            .height(260)
            .into()
    };
    modal_card(
        776.0,
        title.into(),
        body,
        row![
            modal_button("Cancel".into(), false, MODAL_BORDER, true, Message::CloseDrivePicker),
            modal_button(
                format!("Select {selected}"),
                true,
                PRIMARY,
                selected > 0,
                Message::CloseDrivePicker,
            ),
        ]
        .spacing(20)
        .into(),
    )
}

/// One drive row: the checkbox, the name (32 characters at most), the size and the location.
fn picker_row(index: usize, disk: &win::Disk, picked: bool) -> Element<'static, Message> {
    let name = if disk.model.is_empty() { "Untitled Device".to_string() } else { disk.model.clone() };
    let mark: Element<'static, Message> = if picked {
        icon(CHECK_ICON, 12.0, WHITE)
    } else {
        Space::new().into()
    };
    let checkbox = container(mark)
        .width(16)
        .height(16)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(move |_| container::Style {
            background: picked.then_some(Background::Color(PRIMARY)),
            border: Border {
                color: if picked { PRIMARY } else { rgb(0x8f, 0x92, 0x97) },
                width: 1.5,
                radius: 3.0.into(),
            },
            ..Default::default()
        });
    let content = row![
        checkbox,
        text(middle_ellipsis(&name, 32)).size(14).color(DARK_TEXT).width(260),
        text(human_bytes(disk.size)).size(14).color(DARK_TEXT).width(100),
        text(format!(r"\\.\PHYSICALDRIVE{}", disk.number))
            .size(14)
            .color(DARK_TEXT)
            .width(220),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center);
    button(content)
        .padding([10, 6])
        .width(Length::Fill)
        .on_press(Message::SelectDisk(index))
        .style(|_, status| button::Style {
            background: matches!(status, button::Status::Hovered)
                .then_some(Background::Color(rgb(0xf2, 0xf3, 0xf5))),
            text_color: DARK_TEXT,
            border: Border {
                color: rgb(0xed, 0xed, 0xed),
                width: 1.0,
                radius: 0.0.into(),
            },
            ..Default::default()
        })
        .into()
}

/// The finish page (finish.tsx and flash-results.tsx): the result, the counts, the average speed,
/// and Flash another. It replaces the main screen under the header.
fn view_finish(app: &App) -> Element<'_, Message> {
    let Some(job) = app.job.as_ref() else {
        return Space::new().into();
    };
    let name = app
        .image
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("image")
        .to_string();
    let speed = job.average_mb_s().unwrap_or(0.0);
    let dot = container(Space::new())
        .width(14)
        .height(14)
        .style(|_| container::Style {
            background: Some(Background::Color(SUCCESS)),
            border: Border {
                radius: 7.0.into(),
                ..Default::default()
            },
            ..Default::default()
        });
    let mut results = column![
        icon(FLASH_ICON, 40.0, GREY_TEXT),
        Space::new().height(10),
        icon(CIRCLE_CHECK_ICON, 28.0, SUCCESS),
        Space::new().height(6),
        text(middle_ellipsis(&name, 24)).size(16).color(GREY_TEXT),
        Space::new().height(17),
        text("Flash Completed!").size(24).color(WHITE),
    ]
    .align_x(iced::alignment::Horizontal::Center);
    if job.was_skipped() {
        results = results.push(Space::new().height(8));
        results = results.push(text("Validation has been skipped").size(14).color(GREY_TEXT));
    }
    results = results.push(Space::new().height(32));
    results = results.push(
        row![
            dot,
            text("1").size(16).color(WHITE),
            text("Successful target").size(16).color(GREY_TEXT),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
    );
    results = results.push(Space::new().height(8));
    results = results.push(
        text(format!("Effective speed: {speed:.1} MB/s"))
            .size(10)
            .font(semibold())
            .color(GREY_TEXT),
    );
    results = results.push(Space::new().height(32));
    results = results.push(step_button("Flash another", true, PRIMARY, Message::FlashAnother));
    column![
        header_bar(),
        container(results)
            .padding([20, 0])
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center),
    ]
    .into()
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
            model: "UFD 2.0 Silicon-Power USB Device".into(),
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
            flow_hover: None,
            dialog: None,
            url: String::new(),
            window: None,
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
        assert_eq!(human_bytes(1_500), "1.5 kB");
        assert_eq!(human_bytes(596_000_000), "596 MB");
        assert_eq!(human_bytes(4_027_580_416), "4.03 GB");
        assert_eq!(human_bytes(2_520_776_704), "2.52 GB");
        assert_eq!(format_eta(75.4), "1m15s");
        assert_eq!(format_eta(9.0), "0m9s");
    }

    #[test]
    fn long_names_are_cut_in_the_middle_like_the_original() {
        // The original's middleEllipsis(name, 20): 9 characters, an ellipsis, 9 characters.
        assert_eq!(
            middle_ellipsis("2023-10-10-raspios-bookworm-armhf-lite.img", 20),
            "2023-10-1…-lite.img"
        );
        assert_eq!(middle_ellipsis("SanDisk", 20), "SanDisk");
    }
}
