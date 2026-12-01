//! Etcher for Windows, GPUI version (rust/GPUI_PLAN.md, Phase 1 and 2). The engine is shared with the
//! iced app (rust/engine). The window is 800x480, not resizable, as the original's.

mod app;
mod assets;
mod format;
mod theme;
mod ui;

use std::borrow::Cow;

use etcher_engine::settings;
use gpui::{
    App, AppContext, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowOptions, px,
    size,
};
use gpui_platform::application;

const SOURCE_SANS_REGULAR: &[u8] = include_bytes!("../../app/assets/fonts/SourceSansPro-Regular.ttf");
const SOURCE_SANS_SEMIBOLD: &[u8] = include_bytes!("../../app/assets/fonts/SourceSansPro-SemiBold.ttf");

/// Screenshot preview only: ETCHER_PREVIEW_WINDOWS starts with the Windows theme.
#[cfg(feature = "preview")]
fn preview_windows() -> bool {
    std::env::var_os("ETCHER_PREVIEW_WINDOWS").is_some()
}

#[cfg(not(feature = "preview"))]
fn preview_windows() -> bool {
    false
}

fn main() {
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
                    title: Some("balenaEtcher".into()),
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
