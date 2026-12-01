//! The app state and what changes it. This is the GPUI counterpart of the iced app's `App` and
//! `update` (rust/app/src/ui.rs): the same fields, the same rules, the same strings.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use etcher_engine::{job::Job, job::Stage, settings, win};
use gpui::{
    Context, FocusHandle, Keystroke, Window, WindowBackgroundAppearance, WindowAppearance,
    WeakEntity,
};

/// The original's large-drive threshold: LARGE_DRIVE_SIZE in shared/drive-constraints.ts.
pub const LARGE_DRIVE_BYTES: u64 = 128_000_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Main,
    DrivePicker,
    Settings,
}

/// A dialog over the main screen (the original's Modal and SmallModal).
#[derive(Clone)]
pub enum Dialog {
    /// A failed write: "Attention" with the message, Retry or Cancel.
    Attention(String),
    /// A drive over 128 GB: "WARNING!", Yes I'm sure or Change target.
    LargeDrive,
    /// Flash from URL: the URL box, OK or Cancel.
    Url,
}

pub struct EtcherApp {
    pub screen: Screen,
    pub dialog: Option<Dialog>,
    pub image: Option<PathBuf>,
    pub disks: Vec<win::Disk>,
    pub selected: Option<usize>,
    pub notice: Option<String>,
    pub job: Option<Arc<Job>>,
    pub auto_blockmapping: bool,
    pub light_mode: bool,
    pub windows_theme: bool,
    /// The source flow under the pointer (FlowSelector's onMouseEnter), if any.
    pub flow_hover: Option<usize>,
    /// The text in the Flash from URL box.
    pub url: String,
    /// Keeps the URL box's keys with the dialog.
    pub url_focus: FocusHandle,
    ticking: bool,
}

impl EtcherApp {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut app = Self {
            screen: Screen::Main,
            dialog: None,
            image: None,
            disks: Vec::new(),
            selected: None,
            notice: None,
            job: None,
            auto_blockmapping: settings::get_bool(settings::AUTO_BLOCKMAPPING, true),
            light_mode: settings::get_bool(settings::LIGHT_MODE, false),
            windows_theme: settings::get_bool(settings::WINDOWS_THEME, false),
            flow_hover: None,
            url: String::new(),
            url_focus: cx.focus_handle(),
            ticking: false,
        };
        #[cfg(feature = "preview")]
        if app.apply_preview(cx) {
            return app;
        }
        app.load_disks(cx);
        app
    }

    pub fn is_flashing(&self) -> bool {
        self.job.as_ref().is_some_and(|j| j.stage() != Stage::Done)
    }

    /// The background of the window for the current theme.
    pub fn window_background(&self) -> WindowBackgroundAppearance {
        if self.windows_theme {
            WindowBackgroundAppearance::MicaBackdrop
        } else {
            WindowBackgroundAppearance::Opaque
        }
    }

    /// The system's app mode, for the Windows theme's colours.
    pub fn system_dark(window: &Window) -> bool {
        matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        )
    }

    fn load_disks(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let disks = cx
                .background_executor()
                .spawn(async { win::list_disks().map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |app, cx| {
                match disks {
                    Ok(disks) => {
                        app.disks = disks.into_iter().filter(|d| d.is_target()).collect();
                        if app.selected.is_some_and(|i| i >= app.disks.len()) {
                            app.selected = None;
                        }
                        app.notice = None;
                    }
                    Err(e) => app.notice = Some(format!("Could not list drives: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Opens the image picker. The filter is the iced app's: the same disk image types.
    pub fn pick_image(&mut self, cx: &mut Context<Self>) {
        if self.is_flashing() {
            return;
        }
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let file = rfd::AsyncFileDialog::new()
                .add_filter(
                    "Disk images",
                    &["img", "iso", "raw", "bin", "gz", "xz", "bz2", "zip", "wic", "vhd", "sdcard", "rpi-sdimg"],
                )
                .pick_file()
                .await;
            if let Some(file) = file {
                let path = file.path().to_path_buf();
                let _ = this.update(cx, |app, cx| {
                    app.image = Some(path);
                    app.notice = None;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn clear_image(&mut self) {
        if !self.is_flashing() {
            self.image = None;
        }
    }

    pub fn open_picker(&mut self, cx: &mut Context<Self>) {
        if self.image.is_some() && !self.is_flashing() {
            self.screen = Screen::DrivePicker;
            self.load_disks(cx);
        }
    }

    pub fn select_disk(&mut self, index: usize) {
        self.selected = Some(index);
    }

    /// Flash!: a large drive asks first (tryFlash in Flash.tsx), any other drive starts at once.
    pub fn flash(&mut self, cx: &mut Context<Self>) {
        let large = self
            .selected
            .and_then(|i| self.disks.get(i))
            .is_some_and(|d| d.size > LARGE_DRIVE_BYTES);
        if large {
            self.dialog = Some(Dialog::LargeDrive);
        } else {
            self.start_flash(cx);
        }
    }

    pub fn start_flash(&mut self, cx: &mut Context<Self>) {
        if let (Some(image), Some(i)) = (self.image.clone(), self.selected) {
            if let Some(disk) = self.disks.get(i).cloned() {
                let job = Job::new();
                etcher_engine::job::start(job.clone(), image, disk);
                self.job = Some(job);
                self.ensure_ticking(cx);
            }
        }
    }

    /// Redraws the progress while a job runs. One loop at a time.
    fn ensure_ticking(&mut self, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
                let keep = this.update(cx, |app, cx| {
                    app.tick();
                    cx.notify();
                    if !app.is_flashing() {
                        app.ticking = false;
                    }
                    app.is_flashing()
                });
                match keep {
                    Ok(true) => continue,
                    _ => break,
                }
            }
        })
        .detach();
    }

    /// A cancelled write clears its job, so Flash! returns. A failed write opens the Attention dialog
    /// once (flash-state errors in Flash.tsx).
    pub fn tick(&mut self) {
        let Some(job) = self.job.clone() else { return };
        match job.stage() {
            Stage::Cancelled => self.job = None,
            Stage::Failed if self.dialog.is_none() => {
                self.dialog = Some(Dialog::Attention(
                    job.error().unwrap_or_else(|| "Something went wrong.".into()),
                ));
            }
            _ => {}
        }
    }

    pub fn cancel_flash(&mut self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn skip_validation(&mut self) {
        if let Some(job) = &self.job {
            job.skip.store(true, Ordering::Relaxed);
        }
    }

    pub fn retry_flash(&mut self) {
        self.job = None;
        self.dialog = None;
    }

    pub fn cancel_attention(&mut self) {
        self.job = None;
        self.dialog = None;
        self.selected = None;
    }

    pub fn confirm_large_drive(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        self.start_flash(cx);
    }

    pub fn change_target(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        self.screen = Screen::DrivePicker;
        self.load_disks(cx);
    }

    /// Flash another: the targets are cleared and the image stays selected (restart() in finish.tsx).
    pub fn flash_another(&mut self) {
        self.job = None;
        self.selected = None;
    }

    pub fn open_url(&mut self) {
        self.dialog = Some(Dialog::Url);
    }

    pub fn close_dialog(&mut self) {
        self.dialog = None;
    }

    /// OK on the URL box. Downloading is not part of this build yet, so it says so.
    pub fn url_ok(&mut self) {
        self.dialog = None;
        self.notice = Some("Flash from URL is not built yet.".into());
    }

    /// Clone drive: not built yet.
    pub fn clone_not_built(&mut self) {
        self.notice = Some("Clone drive is not built yet.".into());
    }

    /// Keys for the URL box: letters, backspace, Enter (OK), Escape (Cancel).
    pub fn url_key(&mut self, keystroke: &Keystroke) {
        match keystroke.key.as_str() {
            "backspace" => {
                self.url.pop();
            }
            "escape" => self.dialog = None,
            "enter" => {
                if !self.url.trim().is_empty() {
                    self.url_ok();
                }
            }
            _ => {
                if !keystroke.modifiers.control && !keystroke.modifiers.platform {
                    if let Some(text) = &keystroke.key_char {
                        self.url.push_str(text);
                    }
                }
            }
        }
    }

    pub fn set_light_mode(&mut self, value: bool) {
        self.light_mode = value;
        if let Err(e) = settings::set_bool(settings::LIGHT_MODE, value) {
            self.notice = Some(format!("Could not save settings: {e}"));
        }
    }

    pub fn set_auto_blockmapping(&mut self, value: bool) {
        self.auto_blockmapping = value;
        if let Err(e) = settings::set_bool(settings::AUTO_BLOCKMAPPING, value) {
            self.notice = Some(format!("Could not save settings: {e}"));
        }
    }

    pub fn set_windows_theme(&mut self, value: bool, window: &mut Window) {
        self.windows_theme = value;
        if let Err(e) = settings::set_bool(settings::WINDOWS_THEME, value) {
            self.notice = Some(format!("Could not save settings: {e}"));
        }
        window.set_background_appearance(self.window_background());
    }

    #[cfg(feature = "preview")]
    fn apply_preview(&mut self, cx: &mut Context<Self>) -> bool {
        use std::env;
        let Ok(mode) = env::var("ETCHER_PREVIEW") else { return false };
        if let Ok(image) = env::var("ETCHER_PREVIEW_IMAGE") {
            self.image = Some(PathBuf::from(image));
        }
        if env::var("ETCHER_PREVIEW_LIGHT").is_ok() {
            self.light_mode = true;
        }
        if env::var("ETCHER_PREVIEW_WINDOWS").is_ok() {
            self.windows_theme = true;
        }
        self.disks = vec![win::Disk {
            number: 4,
            size: 4_027_580_416,
            removable: true,
            holds_system: false,
            volumes: vec!['F'],
            model: "UFD 2.0 Silicon-Power4G USB Device".into(),
        }];
        self.selected = Some(0);
        let message = "The write failed: the drive stopped responding.";
        match mode.as_str() {
            "idle" => {
                self.image = None;
                self.selected = None;
            }
            "picker" => self.screen = Screen::DrivePicker,
            "settings" => self.screen = Screen::Settings,
            "starting" => self.job = Some(Job::preview(Stage::Idle, 0.0, None, false)),
            "flashing" => self.job = Some(Job::preview(Stage::Writing, 0.45, None, false)),
            "validating" => self.job = Some(Job::preview(Stage::Verifying, 0.6, None, false)),
            "finishing" => self.job = Some(Job::preview(Stage::Writing, 1.0, None, false)),
            "done" => self.job = Some(Job::preview(Stage::Done, 1.0, None, false)),
            "skipped" => self.job = Some(Job::preview(Stage::Done, 1.0, None, true)),
            "attention" | "failed" => {
                self.job = Some(Job::preview(Stage::Failed, 0.3, Some(message), false));
                self.dialog = Some(Dialog::Attention(message.into()));
            }
            "large" => {
                self.disks[0].size = 200_000_000_000;
                self.dialog = Some(Dialog::LargeDrive);
            }
            "url" => self.dialog = Some(Dialog::Url),
            _ => return false,
        }
        let _ = cx;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_extensions_are_the_engines() {
        use etcher_engine::source;
        assert!(source::is_supported(std::path::Path::new("a.img.xz")));
        assert!(!source::is_supported(std::path::Path::new("a.txt")));
    }
}
