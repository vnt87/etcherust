//! The window. The root paints the palette's background, the header and the main screen (or the
//! finish page), and a dialog layer on top. Layout follows the original's MainPage.tsx and Flash.tsx;
//! the geometry is the one the iced app matched to the original's screenshots.

mod dialogs;
mod steps;

use gpui::{
    ClickEvent, Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    Render, Rgba, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, hsla,
    px, svg,
};

use std::sync::Arc;

use gpui::{Image, ImageFormat, img};

use crate::app::EtcherApp;
use crate::assets::svg_path;
use crate::theme::{self, PRIMARY, Palette};

pub const FONT: &str = "Source Sans Pro";

/// A click handler for the widgets below.
pub type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut gpui::App)>;

pub fn click<F>(f: F) -> Click
where
    F: Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
{
    Box::new(f)
}

/// A hex colour for the SVG colour tokens.
pub fn hex(c: Rgba) -> String {
    let r = (c.r * 255.0).round() as u32;
    let g = (c.g * 255.0).round() as u32;
    let b = (c.b * 255.0).round() as u32;
    format!("{:02x}{:02x}{:02x}", r, g, b)
}

/// A 200x48 pill, the original's StepButton. Enabled buttons take `fill` with white text.
pub fn pill(
    id: &'static str,
    label: impl Into<SharedString>,
    fill: Rgba,
    enabled: bool,
    p: &Palette,
    on_click: Option<Click>,
) -> Stateful<Div> {
    let (bg, fg) = if enabled {
        (fill.into(), theme::WHITE.into())
    } else {
        (p.disabled_bg, p.disabled_text)
    };
    let mut el = div()
        .id(id)
        .w(px(200.))
        .h(px(48.))
        .rounded(px(24.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .child(label.into());
    if enabled {
        el = el.cursor_pointer();
        if let Some(handler) = on_click {
            el = el.on_click(move |ev, window, cx| handler(ev, window, cx));
        }
    }
    el
}

/// A modal's outlined button (rendition's Cancel and the warnings' "Change target").
pub fn outline_pill(
    id: &'static str,
    label: impl Into<SharedString>,
    accent: Rgba,
    enabled: bool,
    p: &Palette,
    on_click: Option<Click>,
) -> Stateful<Div> {
    let color: Hsla = if enabled { accent.into() } else { p.disabled_text };
    let mut el = div()
        .id(id)
        .w(px(200.))
        .h(px(48.))
        .rounded(px(24.))
        .border_1()
        .border_color(color)
        .bg(theme::WHITE)
        .text_color(color)
        .text_size(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .child(label.into());
    if enabled {
        el = el.cursor_pointer();
        if let Some(handler) = on_click {
            el = el.on_click(move |ev, window, cx| handler(ev, window, cx));
        }
    }
    el
}

/// A text link in the primary colour (ChangeButton plain: 14px, no fill).
pub fn link(
    id: &'static str,
    label: impl Into<SharedString>,
    on_click: Click,
) -> Stateful<Div> {
    div()
        .id(id)
        .text_size(px(14.))
        .text_color(PRIMARY)
        .cursor_pointer()
        .hover(|s| s.text_color(theme::STATS))
        .child(label.into())
        .on_click(move |ev, window, cx| on_click(ev, window, cx))
}

/// A small square icon button for the header (settings and help), in the palette's soft colour.
fn icon_button(
    id: &'static str,
    name: &'static str,
    p: &Palette,
    on_click: Click,
) -> Stateful<Div> {
    let colour: Rgba = p.soft.into();
    div()
        .id(id)
        .p(px(4.))
        .cursor_pointer()
        .child(svg().path(svg_path(name, &hex(colour))).size(px(16.)).text_color(colour))
        .on_click(move |ev, window, cx| on_click(ev, window, cx))
}

/// The header (MainPage.tsx): the wordmark centred, settings and help at the right.
fn header(p: &Palette, light: bool, cx: &mut Context<EtcherApp>) -> Div {
    div()
        .flex()
        .items_center()
        .px(px(16.))
        .pt(px(14.))
        .pb(px(0.))
        .child(div().flex_1())
        .child(
            img(Arc::new(Image::from_bytes(
                ImageFormat::Svg,
                crate::assets::wordmark(light),
            )))
            .w(px(123.))
            .h(px(22.)),
        )
        .child(
            div()
                .flex_1()
                .flex()
                .justify_end()
                .items_center()
                .gap(px(12.))
                .child(icon_button(
                    "settings",
                    "settings",
                    p,
                    click(cx.listener(|app, _, _, cx| {
                        app.screen = crate::app::Screen::Settings;
                        cx.notify();
                    })),
                ))
                .child(icon_button(
                    "help",
                    "circle-help",
                    p,
                    click(cx.listener(|_, _, _, cx| {
                        // The user guide for this app, on the default branch (master).
                        cx.open_url("https://github.com/vnt87/etcherust/blob/master/docs/RUST-APP.md");
                    })),
                )),
        )
}

impl Render for EtcherApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let system_dark = EtcherApp::system_dark(window);
        let p = theme::palette(self.windows_theme, self.light_mode, system_dark);
        let light = if self.windows_theme { !system_dark } else { self.light_mode };
        let finished = self.job.as_ref().is_some_and(|j| j.stage() == etcher_engine::job::Stage::Done);

        let body = if finished {
            steps::finish_body(self, &p, cx)
        } else {
            steps::main_body(self, &p, cx)
        };

        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(FONT)
            .bg(p.window_bg)
            .text_color(p.ink)
            .child(header(&p, light, cx))
            .child(body);

        if let Some(layer) = dialogs::layer(self, &p, cx) {
            root = root.child(layer);
        }
        root
    }
}

/// Used by the steps and dialogs: an absolutely placed element covering the window.
pub fn fill_absolute() -> Div {
    div().absolute().top(px(0.)).left(px(0.)).size_full()
}

/// A dim layer behind a dialog card.
pub fn dim() -> Hsla {
    hsla(0.0, 0.0, 0.0, 0.5)
}

pub fn weight_semibold() -> FontWeight {
    FontWeight::SEMIBOLD
}
