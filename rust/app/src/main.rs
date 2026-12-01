//! Etcherust, for Windows (a Rust rewrite of balena Etcher). The window is the GPUI app (ui, app, theme); the command line
//! uses the same engine (rust/engine). See rust/GPUI_PLAN.md and rust/MAP.md.
//!
//!   etcherust                                open the app
//!   etcherust list                           list disks
//!   etcherust write <image> <disk> --erase   write and verify from the command line

mod app;
mod assets;
mod cli;
#[cfg(test)]
mod app_tests;
mod format;
mod theme;
mod ui;

use std::borrow::Cow;
use std::process::ExitCode;

use etcherust_engine::settings;
use gpui::{
    App, AppContext, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowOptions, px, size,
};
use gpui_platform::application;

const SOURCE_SANS_REGULAR: &[u8] = include_bytes!("../assets/fonts/SourceSansPro-Regular.ttf");
const SOURCE_SANS_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/SourceSansPro-SemiBold.ttf");

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::run(&args) {
        Some(code) => code,
        None => {
            // Writing to a drive needs administrator rights: ask for them (UAC) and let the elevated copy run.
            // The command line does not do this; see etcherust_engine::elevation.
            if !etcherust_engine::elevation::is_elevated() {
                return match etcherust_engine::elevation::relaunch_elevated() {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("Etcherust needs administrator rights to write to drives: {e}");
                        ExitCode::from(cli::exit::PERMISSION)
                    }
                };
            }
            run_window();
            ExitCode::SUCCESS
        }
    }
}

/// Screenshot preview only: ETCHERUST_PREVIEW_WINDOWS starts with the Windows theme.
#[cfg(feature = "preview")]
fn preview_windows() -> bool {
    std::env::var_os("ETCHERUST_PREVIEW_WINDOWS").is_some()
}

#[cfg(not(feature = "preview"))]
fn preview_windows() -> bool {
    false
}

/// Opens the 800x480 window (not resizable, as the original's).
fn run_window() {
    application().with_assets(assets::Assets).run(|cx: &mut App| {
        cx.text_system()
            .add_fonts(vec![
                Cow::Borrowed(SOURCE_SANS_REGULAR),
                Cow::Borrowed(SOURCE_SANS_SEMIBOLD),
            ])
            .expect("the Source Sans Pro fonts load");

        let windows_theme = settings::get_bool(settings::WINDOWS_THEME, false) || preview_windows();
        let background = if windows_theme {
            WindowBackgroundAppearance::MicaBackdrop
        } else {
            WindowBackgroundAppearance::Opaque
        };
        let bounds = Bounds::centered(None, size(px(800.), px(480.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                is_resizable: false,
                window_background: background,
                titlebar: Some(TitlebarOptions {
                    title: Some("Etcherust".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |_, cx| cx.new(|cx| app::EtcherApp::new(cx)),
        )
        .expect("the window opens");
        cx.activate(true);
    });
}
