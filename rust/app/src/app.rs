//! The app state and what changes it. This is the GPUI counterpart of the iced app's `App` and
//! `update` (rust/app/src/ui.rs): the same fields, the same rules, the same strings.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use etcherust_engine::{badblocks, check, download, job::Job, job::Stage, probe, settings, win};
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
    /// A warning from the image checks (source-selector.tsx), with OK.
    Notice { title: String, message: String },
    /// The image's checksums; the window computes them when the dialog opens.
    Checksums,
    /// Check for bad blocks: a confirmation (it erases the drive), then the progress, then the result.
    BadBlocks,
}

/// The original's texts for the two image warnings (en.ts: looksLikeWindowsImage and
/// missingPartitionTable, without the links).
const WINDOWS_MESSAGE: &str = "It looks like you are trying to burn a Windows image.\n\nUnlike other images, Windows images require special processing to be made bootable. Use a tool designed for this, such as Rufus (Windows), WoeUSB (Linux), or Boot Camp Assistant (macOS).";
const PARTITION_MESSAGE: &str = "It looks like this is not a bootable image.\n\nThe image does not appear to contain a partition table, and might not be recognized or bootable by your device.";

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
    /// What the checks found in the chosen image, once they have run.
    pub probe: Option<probe::Probe>,
    /// The image's checksums, once computed (or the error).
    pub checksums: Option<Result<probe::Digests, String>>,
    /// The bad-block check, while it runs and while its result is on the dialog.
    pub check: Option<Arc<badblocks::Job>>,
    /// The download of a link, while it runs (Flash from URL).
    pub download: Option<Arc<download::Job>>,
    /// The file name the download is for, shown while it runs.
    pub download_name: Option<String>,
    /// For an image that came from a download: whether it was checked against a checksum. None for a picked file.
    pub download_verified: Option<bool>,
    /// Whether the drive table is refreshing every few seconds.
    picker_refreshing: bool,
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
            probe: None,
            checksums: None,
            picker_refreshing: false,
            check: None,
            download: None,
            download_name: None,
            download_verified: None,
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
                        let chosen = app.selected.and_then(|i| app.disks.get(i)).map(|d| d.number);
                        app.disks = disks.into_iter().filter(|d| d.is_target()).collect();
                        app.selected = chosen.and_then(|n| app.disks.iter().position(|d| d.number == n));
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
                    app.check_image(cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    pub fn clear_image(&mut self) {
        if !self.is_flashing() {
            self.image = None;
            self.probe = None;
            self.download_verified = None;
        }
    }

    /// Runs the image checks in the background, then shows the first warning: a Windows image, else a
    /// missing partition table (source-selector.tsx). The warnings do not stop the write.
    pub fn check_image(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.image.clone() else { return };
        self.probe = None;
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let (path, result) = cx
                .background_executor()
                .spawn(async move {
                    let result = probe::probe(&path);
                    (path, result)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                // A different image may have been picked while the checks ran.
                if app.image.as_ref() != Some(&path) {
                    return;
                }
                if let Ok(probe) = result {
                    if probe.looks_like_windows {
                        app.dialog = Some(Dialog::Notice {
                            title: "Possible Windows image detected".into(),
                            message: WINDOWS_MESSAGE.into(),
                        });
                    } else if !probe.has_partition_table {
                        app.dialog = Some(Dialog::Notice {
                            title: "Missing partition table".into(),
                            message: PARTITION_MESSAGE.into(),
                        });
                    }
                    app.probe = Some(probe);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Why the drive at `index` cannot take the chosen image, if it cannot (too small, or it holds the image).
    pub fn conflict_at(&self, index: usize) -> Option<check::Conflict> {
        let disk = self.disks.get(index)?;
        let image = self.image.as_ref()?;
        let size = self.probe.as_ref()?.file_size;
        check::conflict(disk, image, size)
    }

    /// The checksums dialog: computes the four digests in the background.
    pub fn open_checksums(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.image.clone() else { return };
        self.dialog = Some(Dialog::Checksums);
        self.checksums = None;
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { probe::digests(&path).map_err(|e| e.to_string()) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.checksums = Some(result);
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether a bad-block check is running. It holds the drive, so nothing else may write to it.
    pub fn check_running(&self) -> bool {
        matches!(
            self.check.as_ref().map(|job| job.stage()),
            Some(badblocks::CheckStage::Writing | badblocks::CheckStage::Reading)
        )
    }

    /// Opens the bad-block check for the chosen drive. A finished check from before starts again.
    pub fn open_check(&mut self) {
        if self.selected.is_none() || self.is_flashing() {
            return;
        }
        if !self.check_running() {
            self.check = None;
        }
        self.dialog = Some(Dialog::BadBlocks);
    }

    /// Starts the check on the chosen drive. It replaces all the data on the drive, as a write does.
    pub fn start_check(&mut self, cx: &mut Context<Self>) {
        if self.check_running() {
            return;
        }
        let Some(disk) = self.selected.and_then(|i| self.disks.get(i)).cloned() else {
            return;
        };
        let job = badblocks::Job::new();
        badblocks::start(job.clone(), disk, None, etcherust_engine::log::default_path());
        self.check = Some(job);
        self.ensure_check_ticking(cx);
    }

    /// Redraws the check's progress until it ends.
    fn ensure_check_ticking(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let keep = this.update(cx, |app, cx| {
                    cx.notify();
                    // Idle counts as running: the thread has not started yet when the first tick comes.
                    matches!(
                        app.check.as_ref().map(|job| job.stage()),
                        Some(badblocks::CheckStage::Idle | badblocks::CheckStage::Writing | badblocks::CheckStage::Reading)
                    )
                });
                match keep {
                    Ok(true) => continue,
                    _ => break,
                }
            }
        })
        .detach();
    }

    /// Stop: asks a running check to end. It leaves the drive partly written.
    pub fn stop_check(&mut self) {
        if let Some(job) = &self.check {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// OK on the check's result: closes the dialog and forgets the finished check.
    pub fn close_check(&mut self) {
        if !self.check_running() {
            self.check = None;
            self.dialog = None;
        }
    }

    /// Whether a link is downloading, or being checked after it.
    pub fn download_running(&self) -> bool {
        matches!(
            self.download.as_ref().map(|job| job.stage()),
            Some(download::Stage::Downloading | download::Stage::Verifying)
        )
    }

    /// Starts downloading a link. Nothing is erased here: the download is only a file until it is written.
    pub fn start_download(&mut self, url: String, cx: &mut Context<Self>) {
        if self.is_flashing() || self.check_running() || self.download_running() {
            return;
        }
        let job = download::Job::new();
        let dir = download::default_dir().unwrap_or_else(std::env::temp_dir);
        let request = download::Request {
            url: url.clone(),
            dir,
            sha256: None,
            log: etcherust_engine::log::default_path(),
        };
        download::start(job.clone(), request);
        self.download = Some(job);
        self.download_name = download::file_name_of(&url);
        self.image = None;
        self.probe = None;
        self.download_verified = None;
        self.ensure_download_ticking(cx);
        cx.notify();
    }

    /// Cancel on a download: stops it. The engine removes the partial file.
    pub fn cancel_download(&mut self) {
        if let Some(job) = &self.download {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Makes a finished download the image, or shows why it failed.
    fn tick_download(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.download.clone() else { return };
        match job.stage() {
            download::Stage::Ready => {
                self.download = None;
                self.image = job.file();
                self.download_verified = Some(job.verified());
                self.check_image(cx);
            }
            download::Stage::Failed => {
                self.download = None;
                self.dialog = Some(Dialog::Attention(
                    job.error().unwrap_or_else(|| "The download failed.".into()),
                ));
            }
            download::Stage::Cancelled => self.download = None,
            _ => {}
        }
    }

    /// Redraws the download's progress until it ends.
    fn ensure_download_ticking(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(250)).await;
                let keep = this.update(cx, |app, cx| {
                    app.tick_download(cx);
                    cx.notify();
                    app.download.is_some()
                });
                match keep {
                    Ok(true) => continue,
                    _ => break,
                }
            }
        })
        .detach();
    }

    /// Keeps the drive table current while it is open: a stick plugged in or removed shows up.
    pub fn keep_picker_fresh(&mut self, cx: &mut Context<Self>) {
        if self.picker_refreshing {
            return;
        }
        self.picker_refreshing = true;
        cx.spawn(async move |this: WeakEntity<Self>, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(2)).await;
                let keep = this.update(cx, |app, cx| {
                    if app.screen != Screen::DrivePicker {
                        app.picker_refreshing = false;
                        return false;
                    }
                    app.load_disks(cx);
                    true
                });
                match keep {
                    Ok(true) => continue,
                    _ => break,
                }
            }
        })
        .detach();
    }

    pub fn open_picker(&mut self, cx: &mut Context<Self>) {
        if self.image.is_some() && !self.is_flashing() && !self.check_running() {
            self.screen = Screen::DrivePicker;
            self.load_disks(cx);
            self.keep_picker_fresh(cx);
        }
    }

    /// Selects a drive. A drive that cannot take the image is not selectable.
    pub fn select_disk(&mut self, index: usize) {
        if self.conflict_at(index).is_none() {
            self.selected = Some(index);
        }
    }

    /// Flash!: a large drive asks first (tryFlash in Flash.tsx), any other drive starts at once.
    /// Whether the chosen drive is over the large-drive threshold, so it needs the warning first.
    pub fn large_drive_selected(&self) -> bool {
        self.selected
            .and_then(|i| self.disks.get(i))
            .is_some_and(|d| d.size > LARGE_DRIVE_BYTES)
    }

    pub fn flash(&mut self, cx: &mut Context<Self>) {
        if self.large_drive_selected() {
            self.dialog = Some(Dialog::LargeDrive);
        } else {
            self.start_flash(cx);
        }
    }

    pub fn start_flash(&mut self, cx: &mut Context<Self>) {
        if self.check_running() {
            return;
        }
        if let (Some(image), Some(i)) = (self.image.clone(), self.selected) {
            if let Some(disk) = self.disks.get(i).cloned() {
                let job = Job::new();
                etcherust_engine::job::start(job.clone(), image, disk, etcherust_engine::log::default_path());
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

    /// OK on the URL box: downloads the image, then checks it and shows it like a picked file. Only https
    /// links are used, and the name must be an image type the app writes.
    pub fn url_ok(&mut self, cx: &mut Context<Self>) {
        let url = self.url.trim().to_string();
        self.dialog = None;
        if !download::is_https(&url) {
            self.notice = Some("Only https:// links can be downloaded.".into());
            return;
        }
        let supported = download::file_name_of(&url)
            .is_some_and(|name| etcherust_engine::source::is_supported(std::path::Path::new(&name)));
        if !supported {
            self.notice = Some("That link does not name a supported image type.".into());
            return;
        }
        self.start_download(url, cx);
    }

    /// Clone drive: not built yet.
    pub fn clone_not_built(&mut self) {
        self.notice = Some("Clone drive is not built yet.".into());
    }

    /// Keys for the URL box: letters, backspace, Enter (OK), Escape (Cancel).
    pub fn url_key(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) {
        match keystroke.key.as_str() {
            "backspace" => {
                self.url.pop();
            }
            "escape" => self.dialog = None,
            "enter" => {
                if !self.url.trim().is_empty() {
                    self.url_ok(cx);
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
        let Ok(mode) = env::var("ETCHERUST_PREVIEW") else { return false };
        if let Ok(image) = env::var("ETCHERUST_PREVIEW_IMAGE") {
            self.image = Some(PathBuf::from(image));
        }
        if env::var("ETCHERUST_PREVIEW_LIGHT").is_ok() {
            self.light_mode = true;
        }
        if env::var("ETCHERUST_PREVIEW_WINDOWS").is_ok() {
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
