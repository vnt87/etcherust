//! The main screen's three steps (source, target, Flash!), the progress block that replaces Flash!,
//! the speed line, the finish page, and the notice at the bottom.

use etcherust_engine::job::{Job, Stage};
use gpui::{
    Context, Div, Hsla, IntoElement, ParentElement, Rgba, Styled, div, prelude::*, px, relative,
    svg,
};

use super::{click, hex, link, pill, weight_semibold};
use crate::app::EtcherApp;
use crate::assets::svg_path;
use crate::format::{format_eta, human_bytes, name_text};
use crate::theme::{self, FLASHING, PRIMARY, Palette, STATS, SUCCESS, VERIFYING};
use etcherust_engine::download;

/// The icon of a step, 40px, in the step's colour.
fn step_icon(name: &'static str, colour: Hsla) -> impl IntoElement {
    svg()
        .path(svg_path(name, &hex_hsla(colour)))
        .w(px(40.))
        .h(px(40.))
        .text_color(colour)
}

fn hex_hsla(c: Hsla) -> String {
    let rgba: Rgba = c.into();
    hex(rgba)
}

/// A name in its 52px box, centred, as the original's StepNameButton.
fn name_box(name: &str, p: &Palette) -> Div {
    div()
        .w(px(200.))
        .h(px(52.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(16.))
        .text_color(p.ink)
        .child(div().w(px(200.)).text_center().line_clamp(2).child(name_text(name)))
}

/// The grey size under a name (DetailsText).
fn details(text: String, p: &Palette) -> Div {
    div()
        .text_size(px(16.))
        .text_color(p.disabled_text)
        .child(text)
}

/// The source step: the image icon, then the flows (nothing chosen) or the name, Cancel, and size.
/// The source step while a link downloads: the file name, the progress, and Cancel.
fn downloading_body(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let name = app.download_name.clone().unwrap_or_else(|| "download".into());
    let line = match app.download.as_ref() {
        Some(job) if job.stage() == download::Stage::Verifying => "Checking the download...".to_string(),
        Some(job) => match job.fraction() {
            Some(fraction) => format!("Downloading {:.0}%", fraction * 100.0),
            None => format!("Downloading {}", human_bytes(job.done())),
        },
        None => String::new(),
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .child(name_box(&name, p))
        .child(link(
            "cancel-download",
            "Cancel",
            click(cx.listener(|app, _, _, cx| {
                app.cancel_download();
                cx.notify();
            })),
        ))
        .child(div().h(px(13.)))
        .child(details(line, p))
}

fn source_step(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let flashing = app.is_flashing();
    if app.download_running() {
        return column_step(step_icon("image", p.ink), downloading_body(app, p, cx));
    }
    let picked = app.image.is_some();
    let icon = step_icon("image", if picked { p.ink } else { p.soft });
    let body = match &app.image {
        Some(path) => {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("image");
            let size = etcherust_engine::source::file_size(path).map(human_bytes).unwrap_or_default();
            let mut col = div()
                .flex()
                .flex_col()
                .items_center()
                .child(name_box(name, p));
            if !flashing {
                col = col.child(link(
                    "cancel-image",
                    "Cancel",
                    click(cx.listener(|app, _, _, cx| {
                        app.clear_image();
                        cx.notify();
                    })),
                ));
                col = col.child(div().h(px(13.)));
            }
            col = col.child(details(size, p));
            if app.download_verified == Some(false) {
                col = col.child(details("Not verified: no checksum".to_string(), p));
            }
            if !flashing {
                col = col.child(div().h(px(8.))).child(link(
                    "checksums",
                    "Checksums",
                    click(cx.listener(|app, _, _, cx| {
                        app.open_checksums(cx);
                        cx.notify();
                    })),
                ));
            }
            col
        }
        None => {
            // The three flows (FlowSelector): the first is the default and is cyan until the pointer
            // is over one of them; then the hovered one is cyan.
            let hovered = app.flow_hover;
            let primary = |i: usize| match hovered {
                None => i == 0,
                Some(j) => j == i,
            };
            let flow = |i: usize, id: &'static str, label: &'static str, icon_name: &'static str, on: Option<super::Click>| {
                let fill = if primary(i) { PRIMARY } else { Rgba::from(theme::WHITE) };
                let fg = if primary(i) { theme::WHITE } else { Rgba { r: 1.0, g: 1.0, b: 1.0, a: 0.7 } };
                div()
                    .id(id)
                    .w(px(200.))
                    .h(px(48.))
                    .rounded(px(24.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .cursor_pointer()
                    .text_size(px(16.))
                    .text_color(fg)
                    .when(primary(i), |d| d.bg(fill))
                    .child(svg().path(svg_path(icon_name, &hex(fg))).w(px(16.)).h(px(16.)).text_color(fg))
                    .child(label)
                    .on_hover(cx.listener(move |app, hovered: &bool, _, cx| {
                        app.flow_hover = if *hovered { Some(i) } else { None };
                        cx.notify();
                    }))
                    .when_some(on, |d, handler| d.on_click(move |ev, w, c| handler(ev, w, c)))
            };
            div()
                .flex()
                .flex_col()
                .child(flow(
                    0,
                    "flow-file",
                    "Flash from file",
                    "file",
                    Some(click(cx.listener(|app, _, _, cx| {
                        app.pick_image(cx);
                    }))),
                ))
                .child(flow(
                    1,
                    "flow-url",
                    "Flash from URL",
                    "link",
                    Some(click(cx.listener(|app, _, window, cx| {
                        app.open_url();
                        window.focus(&app.url_focus, cx);
                        cx.notify();
                    }))),
                ))
                .child(flow(
                    2,
                    "flow-clone",
                    "Clone drive",
                    "copy",
                    Some(click(cx.listener(|app, _, _, cx| {
                        app.clone_not_built();
                        cx.notify();
                    }))),
                ))
        }
    };
    column_step(icon, body)
}

/// The target step: the drive icon, then Select target, or the device name, Change and size.
fn target_step(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let flashing = app.is_flashing();
    let has_image = app.image.is_some();
    let chosen = app.selected.and_then(|i| app.disks.get(i));
    let icon = step_icon("drive", if chosen.is_some() { p.ink } else { p.soft });
    let body = match chosen {
        Some(disk) => {
            let name = if disk.model.is_empty() { "Untitled Device" } else { disk.model.as_str() };
            let mut col = div()
                .flex()
                .flex_col()
                .items_center()
                .child(name_box(name, p));
            if !flashing {
                col = col.child(link(
                    "change-target",
                    "Change",
                    click(cx.listener(|app, _, _, cx| {
                        app.open_picker(cx);
                        cx.notify();
                    })),
                ));
                col = col.child(div().h(px(13.)));
            }
            let col = col.child(details(human_bytes(disk.size), p));
            if flashing || app.check_running() {
                col
            } else {
                col.child(div().h(px(8.))).child(link(
                    "check-drive",
                    "Check drive",
                    click(cx.listener(|app, _, _, cx| {
                        app.open_check();
                        cx.notify();
                    })),
                ))
            }
        }
        None => {
            let enabled = has_image && !flashing;
            div().child(pill(
                "select-target",
                "Select target",
                PRIMARY,
                enabled,
                p,
                enabled.then(|| {
                    click(cx.listener(|app, _, _, cx| {
                        app.open_picker(cx);
                        cx.notify();
                    }))
                }),
            ))
        }
    };
    column_step(icon, body)
}

/// The third step: the flash icon, then Flash! or the progress block, then the speed line.
fn flash_step(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let ready = app.image.is_some() && app.selected.is_some();
    let icon_colour = if ready || app.job.is_some() { p.ink } else { p.soft };
    let icon = svg()
        .path(svg_path("flash", &hex_hsla(icon_colour)))
        .w(px(27.))
        .h(px(40.))
        .text_color(icon_colour);
    let (body, stats) = match app.job.as_ref() {
        None => (
            div().child(pill(
                "flash",
                "Flash!",
                PRIMARY,
                ready,
                p,
                ready.then(|| {
                    click(cx.listener(|app, _, _, cx| {
                        app.flash(cx);
                        cx.notify();
                    }))
                }),
            )),
            None,
        ),
        Some(job) => (progress(job, p, cx), speed_line(job, p)),
    };
    let mut col = div()
        .w(px(200.))
        .flex()
        .flex_col()
        .items_center()
        .child(icon)
        .child(div().h(px(30.)))
        .child(body);
    if let Some(stats) = stats {
        col = col.child(stats);
    }
    col
}

/// An icon above its body, 30px apart, 200px wide (step_column in the iced app).
fn column_step(icon: impl IntoElement, body: impl IntoElement) -> Div {
    div()
        .w(px(200.))
        .flex()
        .flex_col()
        .items_center()
        .child(icon)
        .child(div().h(px(30.)))
        .child(body)
}

/// The progress block (ProgressButton, progress-button.tsx): the status and position, the Cancel or
/// Skip link, and a 12px bar. It starts 12px lower than the Flash! button (marginTop 42).
fn progress(job: &Job, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let pct = (job.fraction() * 100.0).round() as u32;
    let (status, position, link_info, fraction, colour): (
        String,
        Option<(String, Rgba)>,
        Option<(&'static str, bool)>,
        f32,
        Rgba,
    ) = match job.stage() {
        Stage::Idle => ("Starting...".into(), None, None, 0.0, FLASHING),
        Stage::Writing if pct >= 100 => ("Finishing...".into(), None, None, 1.0, FLASHING),
        Stage::Writing => (
            "Flashing...".into(),
            Some((format!("{pct}%"), FLASHING)),
            Some(("Cancel", false)),
            pct as f32 / 100.0,
            FLASHING,
        ),
        Stage::Verifying if pct >= 100 => ("Finishing...".into(), None, None, 1.0, VERIFYING),
        Stage::Verifying => (
            "Validating...".into(),
            Some((format!("{pct}%"), VERIFYING)),
            Some(("Skip", true)),
            pct as f32 / 100.0,
            VERIFYING,
        ),
        _ => ("".into(), None, None, 0.0, FLASHING),
    };

    let mut head = div()
        .w_full()
        .flex()
        .items_center()
        .child(
            div()
                .font_weight(weight_semibold())
                .text_size(px(16.))
                .text_color(p.ink)
                .child(format!("{status} ")),
        );
    if let Some((text, colour)) = position {
        head = head.child(
            div()
                .font_weight(weight_semibold())
                .text_size(px(16.))
                .text_color(colour)
                .child(text),
        );
    }
    head = head.child(div().flex_1());
    if let Some((label, is_skip)) = link_info {
        let on = if is_skip {
            click(cx.listener(|app, _, _, cx| {
                app.skip_validation();
                cx.notify();
            }))
        } else {
            click(cx.listener(|app, _, _, cx| {
                app.cancel_flash();
                cx.notify();
            }))
        };
        head = head.child(
            div()
                .id(label)
                .font_weight(weight_semibold())
                .text_size(px(14.))
                .text_color(PRIMARY)
                .cursor_pointer()
                .child(label)
                .on_click(move |ev, w, c| on(ev, w, c)),
        );
    }

    let track = div()
        .w_full()
        .h(px(12.))
        .rounded(px(14.))
        .bg(p.track)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(relative(fraction))
                .rounded(px(14.))
                .bg(colour),
        );

    div()
        .w(px(200.))
        .mt(px(12.))
        .flex()
        .flex_col()
        .child(head)
        .child(div().h(px(6.)))
        .child(track)
}

/// Speed and ETA under the progress (Flash.tsx): shown while writing, when a speed is known.
fn speed_line(job: &Job, _p: &Palette) -> Option<Div> {
    if job.stage() != Stage::Writing {
        return None;
    }
    let speed = job.speed_mb_s()?;
    let eta = job.eta_secs().map(format_eta).unwrap_or_default();
    Some(
        div()
            .w(px(200.))
            .mt(px(6.))
            .flex()
            .justify_between()
            .text_size(px(14.))
            .text_color(STATS)
            .child(format!("{speed:.2} MB/s"))
            .child(format!("ETA: {eta}")),
    )
}

/// The main screen: the steps centred in the space under the header, and the notice at the bottom.
pub fn main_body(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let steps = div()
        .relative()
        .w_full()
        .child(
            div()
                .px(px(55.))
                .flex()
                .items_start()
                .child(source_step(app, p, cx))
                .child(div().w(px(43.)))
                .child(target_step(app, p, cx))
                .child(div().w(px(34.)))
                .child(flash_step(app, p, cx)),
        )
        // The lines between the steps, at icon height (StepBorder: 120px, 2px).
        .child(line_at(210.0, p))
        .child(line_at(465.0, p));

    div()
        .flex_1()
        .flex()
        .flex_col()
        .child(div().flex_1().flex_grow(4.0))
        .child(steps)
        .child(div().flex_1().flex_grow(5.0))
        .child(notice(app))
}

fn line_at(x: f32, p: &Palette) -> Div {
    div()
        .absolute()
        .top(px(19.))
        .left(px(x))
        .w(px(120.))
        .h(px(2.))
        .bg(p.line)
}

fn notice(app: &EtcherApp) -> Div {
    let text = app.notice.clone().unwrap_or_default();
    div()
        .px(px(55.))
        .pb(px(18.))
        .text_size(px(14.))
        .text_color(theme::DANGER)
        .child(text)
}

/// The finish page (finish.tsx, flash-results.tsx): the result, the counts and the speed, with Flash
/// another. It replaces the main screen under the header.
pub fn finish_body(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let Some(job) = app.job.as_ref() else {
        return div();
    };
    let name = app
        .image
        .as_ref()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("image")
        .to_string();
    let speed = job.average_mb_s().unwrap_or(0.0);
    let grey: Rgba = STATS;

    let mut col = div()
        .flex()
        .flex_col()
        .items_center()
        .child(
            svg()
                .path(svg_path("flash", &hex(grey)))
                .w(px(40.))
                .h(px(40.))
                .text_color(grey),
        )
        .child(div().h(px(6.)))
        .child(
            svg()
                .path(svg_path("circle-check", &hex(SUCCESS)))
                .w(px(28.))
                .h(px(28.))
                .text_color(SUCCESS),
        )
        .child(div().h(px(6.)))
        .child(
            div()
                .text_size(px(16.))
                .text_color(grey)
                .w(px(240.))
                .text_center()
                .line_clamp(2)
                .child(name_text(&name)),
        )
        .child(div().h(px(9.)))
        .child(
            div()
                .text_size(px(24.))
                .text_color(p.ink)
                .child("Flash Completed!"),
        );
    if job.was_skipped() {
        col = col.child(div().h(px(8.))).child(
            div()
                .text_size(px(14.))
                .text_color(grey)
                .child("Validation has been skipped"),
        );
    }
    col = col
        .child(div().h(px(27.)))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(div().w(px(14.)).h(px(14.)).rounded(px(7.)).bg(SUCCESS))
                .child(div().text_size(px(16.)).text_color(p.ink).child("1"))
                .child(
                    div()
                        .text_size(px(16.))
                        .text_color(grey)
                        .child("Successful target"),
                ),
        )
        .child(div().h(px(3.)))
        .child(
            div()
                .font_weight(weight_semibold())
                .text_size(px(10.))
                .text_color(grey)
                .child(format!("Effective speed: {speed:.1} MB/s")),
        )
        .child(div().h(px(32.)))
        .child(pill(
            "flash-another",
            "Flash another",
            PRIMARY,
            true,
            p,
            Some(click(cx.listener(|app, _, _, cx| {
                app.flash_another();
                cx.notify();
            }))),
        ));

    div()
        .flex_1()
        .flex()
        .flex_col()
        .justify_center()
        .items_center()
        .child(col)
}

