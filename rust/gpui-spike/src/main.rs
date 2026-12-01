//! Phase 0 spike (rust/GPUI_PLAN.md): one 800x480 window with a chosen background material.
//!
//! ETCHER_SPIKE_APPEARANCE picks the material: mica (default), mica-alt, blurred, transparent,
//! opaque. The root paints no background, so the material shows through the client area.

use std::borrow::Cow;

use gpui::{
    App, AssetSource, Bounds, Context, Render, SharedString, Window, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, div, prelude::*, px, rgb, size, svg,
};
use gpui_platform::application;

/// Serves the icons the spike uses, from the iced app's assets.
struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(match path {
            "icons/image.svg" => Some(Cow::Borrowed(
                include_bytes!("../../app/assets/brand/image.svg").as_slice(),
            )),
            _ => None,
        })
    }

    fn list(&self, _path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

const SOURCE_SANS_REGULAR: &[u8] = include_bytes!("../../app/assets/fonts/SourceSansPro-Regular.ttf");
const SOURCE_SANS_SEMIBOLD: &[u8] = include_bytes!("../../app/assets/fonts/SourceSansPro-SemiBold.ttf");

struct Spike;

impl Render for Spike {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .p_6()
            .flex()
            .flex_col()
            .gap_3()
            .text_color(rgb(0xffffff))
            .child(div().text_2xl().child("Select a drive"))
            .child(
                svg()
                    .path("icons/image.svg")
                    .size_10()
                    .text_color(rgb(0xffffff)),
            )
            .child(
                div()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0x00aeef))
                    .child("SanDisk Ultra · 16 GB · /dev/disk2"),
            )
            .child(
                div()
                    .p_3()
                    .rounded_md()
                    .bg(rgb(0x4d5057))
                    .child("闪迪 U盘 (USB 3.0) · 32 GB"),
            )
            .child(div().p_3().child("Tháng Mười USB · 16 GB"))
            .child(div().p_3().child("ドラゴンクエスト SD · 64 GB"))
    }
}

fn appearance() -> WindowBackgroundAppearance {
    match std::env::var("ETCHER_SPIKE_APPEARANCE").as_deref() {
        Ok("mica-alt") => WindowBackgroundAppearance::MicaAltBackdrop,
        Ok("blurred") => WindowBackgroundAppearance::Blurred,
        Ok("transparent") => WindowBackgroundAppearance::Transparent,
        Ok("opaque") => WindowBackgroundAppearance::Opaque,
        _ => WindowBackgroundAppearance::MicaBackdrop,
    }
}

fn main() {
    application().with_assets(Assets).run(|cx: &mut App| {
        cx.text_system()
            .add_fonts(vec![
                Cow::Borrowed(SOURCE_SANS_REGULAR),
                Cow::Borrowed(SOURCE_SANS_SEMIBOLD),
            ])
            .expect("the Source Sans Pro fonts load");
        let bounds = Bounds::centered(None, size(px(800.), px(480.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_background: appearance(),
                ..Default::default()
            },
            |_, cx| cx.new(|_| Spike),
        )
        .expect("the window opens");
        cx.activate(true);
    });
}
