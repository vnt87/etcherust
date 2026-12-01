//! The dialogs: the Attention alert, the large-drive warning, Use Image URL, the drive table, and the
//! Settings card. Each is the original's rendition Modal: a white card over a dimmed page.

use gpui::{
    Context, Div, Hsla, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Rgba, Styled,
    Window, div, prelude::*, px,
};

use super::{click, dim, fill_absolute, hex, outline_pill, pill, weight_semibold};
use crate::app::{Dialog, EtcherApp, Screen};
use crate::assets::svg_path;
use crate::format::{human_bytes, name_text};
use crate::theme::{self, DARK_TEXT, MODAL_BORDER, PRIMARY, Palette, SUB_BLUE, WARNING, WARNING_BG};
use etcherust_engine::badblocks::CheckStage;

/// The dialog to show on top of the main screen, if any.
pub fn layer(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Option<Div> {
    let card = match (&app.dialog, app.screen) {
        (Some(Dialog::Attention(message)), _) => attention_card(message, p, cx),
        (Some(Dialog::LargeDrive), _) => large_drive_card(app, p, cx),
        (Some(Dialog::Url), _) => url_card(app, p, cx),
        (Some(Dialog::Notice { title, message }), _) => notice_card(title, message, p, cx),
        (Some(Dialog::Checksums), _) => checksums_card(app, p, cx),
        (Some(Dialog::BadBlocks), _) => badblocks_card(app, p, cx),
        (None, Screen::DrivePicker) => picker_card(app, p, cx),
        (None, Screen::Settings) => settings_card(app, p, cx),
        _ => return None,
    };
    Some(fill_absolute().flex().items_center().justify_center().bg(dim()).child(card))
}

/// The white card: a title, a body, and a footer of buttons.
fn card(width: f32, title: impl IntoElement, body: impl IntoElement, footer: impl IntoElement) -> Div {
    div()
        .w(px(width))
        .bg(theme::WHITE)
        .rounded(px(7.))
        .text_color(DARK_TEXT)
        .flex()
        .flex_col()
        .child(div().px(px(30.)).pt(px(24.)).child(title))
        .child(div().px(px(30.)).pb(px(0.)).child(body))
        .child(
            div()
                .h(px(80.))
                .px(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(20.))
                .child(footer),
        )
}

fn attention_card(message: &str, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    card(
        400.0,
        div().text_size(px(24.)).child("Attention"),
        div().py(px(6.)).text_size(px(16.)).child(message.to_string()),
        div()
            .flex()
            .gap(px(20.))
            .child(outline_pill(
                "attention-cancel",
                "Cancel",
                MODAL_BORDER,
                true,
                p,
                Some(click(cx.listener(|app, _, _, cx| {
                    app.cancel_attention();
                    cx.notify();
                }))),
            ))
            .child(pill(
                "attention-retry",
                "Retry",
                PRIMARY,
                true,
                p,
                Some(click(cx.listener(|app, _, _, cx| {
                    app.retry_flash();
                    cx.notify();
                }))),
            )),
    )
}

/// The large-drive warning (drive-status-warning-modal.tsx): the action on the left, Change target
/// on the right.
fn large_drive_card(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let (name, size) = app
        .selected
        .and_then(|i| app.disks.get(i))
        .map(|d| {
            let name = if d.model.is_empty() { "Untitled Device".to_string() } else { d.model.clone() };
            (name, human_bytes(d.size))
        })
        .unwrap_or_default();
    let title = div()
        .flex()
        .flex_col()
        .items_center()
        .child(
            gpui::svg()
                .path(svg_path("triangle-alert", &hex(WARNING)))
                .w(px(32.))
                .h(px(32.))
                .text_color(WARNING),
        )
        .child(div().text_size(px(24.)).text_color(WARNING).child("WARNING! "));
    let entry = div()
        .w(px(420.))
        .px(px(16.))
        .py(px(12.))
        .bg(WARNING_BG)
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .font_weight(weight_semibold())
                .text_size(px(16.))
                .max_w(px(260.))
                .line_clamp(2)
                .child(name_text(&name)),
        )
        .child(div().text_size(px(16.)).child(size))
        .child(
            div()
                .px(px(8.))
                .py(px(2.))
                .rounded(px(4.))
                .bg(Rgba { r: 0.9, g: 0.9, b: 0.9, a: 1.0 })
                .text_size(px(13.))
                .child("Large drive"),
        );
    let body = div()
        .flex()
        .flex_col()
        .items_center()
        .child(div().text_size(px(24.)).child("You are about to erase an unusually large drive"))
        .child(div().h(px(16.)))
        .child(entry)
        .child(div().h(px(16.)))
        .child(
            div()
                .font_weight(weight_semibold())
                .text_size(px(16.))
                .child("Are you sure the selected drive is not a storage drive?"),
        );
    card(
        776.0,
        title,
        body,
        div()
            .flex()
            .gap(px(20.))
            .child(pill(
                "large-yes",
                "Yes, I'm sure",
                PRIMARY,
                true,
                p,
                Some(click(cx.listener(|app, _, _, cx| {
                    app.confirm_large_drive(cx);
                    cx.notify();
                }))),
            ))
            .child(outline_pill(
                "large-change",
                "Change target",
                WARNING,
                true,
                p,
                Some(click(cx.listener(|app, _, _, cx| {
                    app.change_target(cx);
                    cx.notify();
                }))),
            )),
    )
}

/// Use Image URL: the box takes the keys (letters, backspace, Enter, Escape). Downloading is not
/// built yet, so OK says so.
fn url_card(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let ok_enabled = !app.url.trim().is_empty();
    let shown = if app.url.is_empty() {
        div().text_color(Rgba { r: 0.56, g: 0.57, b: 0.59, a: 1.0 }).child("Enter a valid URL")
    } else {
        div().child(app.url.clone())
    };
    let input = div()
        .id("url-input")
        .track_focus(&app.url_focus)
        .on_key_down(cx.listener(|app, ev: &KeyDownEvent, _, cx| {
            app.url_key(&ev.keystroke, cx);
            cx.notify();
        }))
        .w_full()
        .h(px(40.))
        .px(px(10.))
        .flex()
        .items_center()
        .text_size(px(16.))
        .border_1()
        .border_color(Rgba { r: 0.78, g: 0.80, b: 0.81, a: 1.0 })
        .rounded(px(4.))
        .child(shown);
    card(
        776.0,
        div().text_size(px(24.)).child("Use Image URL"),
        div().py(px(10.)).child(input),
        div()
            .flex()
            .gap(px(20.))
            .child(outline_pill(
                "url-cancel",
                "Cancel",
                MODAL_BORDER,
                true,
                p,
                Some(click(cx.listener(|app, _, _, cx| {
                    app.close_dialog();
                    cx.notify();
                }))),
            ))
            .child(pill(
                "url-ok",
                "OK",
                PRIMARY,
                ok_enabled,
                p,
                ok_enabled.then(|| {
                    click(cx.listener(|app, _, _, cx| {
                        app.url_ok(cx);
                        cx.notify();
                    }))
                }),
            )),
    )
}

/// A warning from the image checks: its title, its message, and OK (SmallModal, 400px).
fn notice_card(title: &str, message: &str, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let mut body = div().flex().flex_col().gap(px(8.)).text_size(px(16.));
    for line in message.split('\n') {
        body = body.child(if line.is_empty() { div().h(px(8.)) } else { div().child(line.to_string()) });
    }
    card(
        400.0,
        div().text_size(px(24.)).child(title.to_string()),
        body,
        pill(
            "notice-ok",
            "OK",
            PRIMARY,
            true,
            p,
            Some(click(cx.listener(|app, _, _, cx| {
                app.close_dialog();
                cx.notify();
            }))),
        ),
    )
}

/// The checksums of the image (MD5, SHA-1, SHA-256, SHA-512), computed when the dialog opened.
fn checksums_card(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let rows: Vec<(&str, String)> = match &app.checksums {
        None => vec![("", "Computing...".into())],
        Some(Err(e)) => vec![("", format!("Could not read the image: {e}"))],
        Some(Ok(d)) => vec![
            ("MD5", d.md5.clone()),
            ("SHA-1", d.sha1.clone()),
            ("SHA-256", d.sha256.clone()),
            ("SHA-512", d.sha512.clone()),
        ],
    };
    let mut body = div().w_full().flex().flex_col().gap(px(10.));
    for (label, value) in rows {
        let mut row = div().w_full().flex().flex_col();
        if !label.is_empty() {
            row = row.child(div().font_weight(weight_semibold()).text_size(px(14.)).child(label));
        }
        row = row.child(div().text_size(px(13.)).child(value));
        body = body.child(row);
    }
    card(
        776.0,
        div().text_size(px(24.)).child("Checksums"),
        body,
        pill(
            "checksums-ok",
            "OK",
            PRIMARY,
            true,
            p,
            Some(click(cx.listener(|app, _, _, cx| {
                app.close_dialog();
                cx.notify();
            }))),
        ),
    )
}

/// Body text: one paragraph per line.
fn text_lines(lines: &[String]) -> Div {
    let mut col = div().py(px(6.)).flex().flex_col().gap(px(6.)).text_size(px(16.));
    for line in lines {
        col = col.child(div().child(line.clone()));
    }
    col
}

/// The OK of the check's result: closes the dialog and forgets the finished check.
fn done_button(p: &Palette, cx: &mut Context<EtcherApp>) -> impl IntoElement {
    pill(
        "check-ok",
        "OK",
        PRIMARY,
        true,
        p,
        Some(click(cx.listener(|app, _, _, cx| {
            app.close_check();
            cx.notify();
        }))),
    )
}

/// The bad-block check: a confirmation (it erases the drive), then the progress, then the result.
fn badblocks_card(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let disk = app.selected.and_then(|i| app.disks.get(i));
    let name = disk
        .map(|d| if d.model.is_empty() { "Untitled Device".to_string() } else { d.model.clone() })
        .unwrap_or_default();
    let size = disk.map(|d| human_bytes(d.size)).unwrap_or_default();
    match app.check.as_ref().map(|job| job.stage()) {
        Some(CheckStage::Writing | CheckStage::Reading) => {
            let job = app.check.clone().expect("a running check");
            let phase = if job.stage() == CheckStage::Writing {
                "Writing test data"
            } else {
                "Reading it back"
            };
            let percent = (job.fraction() * 100.0).round();
            let mut lines = vec![format!("{phase}: {percent:.0}%")];
            if let Some(speed) = job.speed_mb_s() {
                lines.push(format!("{speed:.1} MB/s"));
            }
            card(
                400.0,
                div().text_size(px(24.)).child(format!("Checking {name}")),
                text_lines(&lines),
                outline_pill(
                    "check-stop",
                    "Stop",
                    MODAL_BORDER,
                    true,
                    p,
                    Some(click(cx.listener(|app, _, _, cx| {
                        app.stop_check();
                        cx.notify();
                    }))),
                ),
            )
        }
        Some(CheckStage::Done) => {
            let report = app.check.as_ref().and_then(|job| job.report());
            let (title, lines) = match report {
                Some(r) if r.passed() => (
                    "No bad blocks".to_string(),
                    vec![format!("{name} passed: all {} were read back as written.", human_bytes(r.tested_bytes))],
                ),
                Some(r) => {
                    let mut lines = vec![format!(
                        "{} bad blocks{}.",
                        r.bad_blocks,
                        if r.read_errors > 0 { format!(", {} of them read errors", r.read_errors) } else { String::new() }
                    )];
                    if let Some(real) = r.fake_capacity_bytes {
                        lines.push(format!(
                            "The drive holds about {}, not the {} it reports: it is a fake.",
                            human_bytes(real),
                            size
                        ));
                    }
                    for (offset, length) in r.bad_ranges.iter().take(4) {
                        lines.push(format!("Bad: {} at {}", human_bytes(*length), human_bytes(*offset)));
                    }
                    if r.bad_ranges.len() > 4 {
                        lines.push(format!("and {} more runs", r.bad_ranges.len() - 4));
                    }
                    ("Bad blocks found".to_string(), lines)
                }
                None => ("Check finished".to_string(), vec!["No result was recorded.".to_string()]),
            };
            card(
                420.0,
                div().text_size(px(24.)).child(title),
                text_lines(&lines),
                done_button(p, cx),
            )
        }
        Some(CheckStage::Failed) => {
            let message = app.check.as_ref().and_then(|job| job.error()).unwrap_or_else(|| "The check failed.".into());
            card(
                400.0,
                div().text_size(px(24.)).child("Check failed"),
                text_lines(&[message]),
                done_button(p, cx),
            )
        }
        Some(CheckStage::Cancelled) => card(
            400.0,
            div().text_size(px(24.)).child("Check stopped"),
            text_lines(&[
                "The drive was partly written, so its data is not usable until it is written again.".to_string(),
            ]),
            done_button(p, cx),
        ),
        _ => {
            let lines = vec![
                format!("This writes test data to every block of {name} ({size}), then reads it all back."),
                "All data on the drive is erased.".to_string(),
                "It also finds fake drives that report more space than they have.".to_string(),
            ];
            card(
                420.0,
                div().text_size(px(24.)).child("Check for bad blocks"),
                text_lines(&lines),
                div()
                    .flex()
                    .gap(px(20.))
                    .child(outline_pill(
                        "check-cancel",
                        "Cancel",
                        MODAL_BORDER,
                        true,
                        p,
                        Some(click(cx.listener(|app, _, _, cx| {
                            app.close_dialog();
                            cx.notify();
                        }))),
                    ))
                    .child(pill(
                        "check-start",
                        "Check and erase",
                        PRIMARY,
                        true,
                        p,
                        Some(click(cx.listener(|app, _, _, cx| {
                            app.start_check(cx);
                            cx.notify();
                        }))),
                    )),
            )
        }
    }
}

/// The drive table (drive-selector.tsx): Name, Size and Location columns, a checkbox per row, and
/// Cancel and "Select N" in the footer.
fn picker_card(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let selected = usize::from(app.selected.is_some());
    let title = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(div().text_size(px(24.)).child("Select target"))
        .child(
            div()
                .font_weight(weight_semibold())
                .text_size(px(11.))
                .text_color(SUB_BLUE)
                .child(format!("{} found", app.disks.len())),
        );
    let body = if app.disks.is_empty() {
        div()
            .w_full()
            .h(px(260.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(12.))
            .child(
                gpui::svg()
                    .path(svg_path("tgt", &hex(DARK_TEXT)))
                    .w(px(40.))
                    .h(px(40.))
                    .text_color(DARK_TEXT),
            )
            .child(
                div()
                    .font_weight(weight_semibold())
                    .text_size(px(16.))
                    .child("Plug a target drive"),
            )
    } else {
        let head = div()
            .flex()
            .items_center()
            .px(px(6.))
            .gap(px(10.))
            .font_weight(weight_semibold())
            .text_size(px(13.))
            .child(div().w(px(16.)))
            .child(div().w(px(260.)).child("Name"))
            .child(div().w(px(100.)).child("Size"))
            .child(div().w(px(220.)).child("Location"));
        let mut list = div().flex().flex_col().w_full();
        for (i, disk) in app.disks.iter().enumerate() {
            let picked = app.selected == Some(i);
            let conflict = app.conflict_at(i);
            let name = if disk.model.is_empty() { "Untitled Device".to_string() } else { disk.model.clone() };
            let checkbox = {
                let mut b = div()
                    .w(px(16.))
                    .h(px(16.))
                    .rounded(px(3.))
                    .border_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_color(if picked { PRIMARY } else { Rgba { r: 0.56, g: 0.57, b: 0.59, a: 1.0 } });
                if picked {
                    b = b.bg(PRIMARY).child(
                        gpui::svg()
                            .path(svg_path("check", "ffffff"))
                            .w(px(12.))
                            .h(px(12.))
                            .text_color(theme::WHITE),
                    );
                }
                b
            };
            list = list.child(
                div()
                    .id(("disk", i))
                    .w_full()
                    .px(px(6.))
                    .py(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .border_b_1()
                    .border_color(Rgba { r: 0.93, g: 0.93, b: 0.93, a: 1.0 })
                    .text_size(px(14.))
                    .child(checkbox)
                    .child(div().w(px(260.)).line_clamp(2).child(name_text(&name)))
                    .child(div().w(px(100.)).child(human_bytes(disk.size)))
                    .child(match conflict {
                        Some(c) => div().w(px(220.)).text_color(theme::DANGER).child(c.message()),
                        None => div().w(px(220.)).child(format!(r"\\.\PHYSICALDRIVE{}", disk.number)),
                    })
                    // Only a drive that can take the image is clickable (the others show why not).
                    .when(conflict.is_none(), |d| {
                        d.cursor_pointer()
                            .hover(|s| s.bg(Rgba { r: 0.95, g: 0.95, b: 0.96, a: 1.0 }))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.select_disk(i);
                                cx.notify();
                            }))
                    }),
            );
        }
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(head)
            .child(div().w_full().h(px(260.)).overflow_hidden().child(list))
    };
    card(
        776.0,
        title,
        body,
        div()
            .flex()
            .gap(px(20.))
            .child(outline_pill(
                "picker-cancel",
                "Cancel",
                MODAL_BORDER,
                true,
                p,
                Some(click(cx.listener(|app, _, _, cx| {
                    app.close_dialog();
                    app.screen = Screen::Main;
                    cx.notify();
                }))),
            ))
            .child(pill(
                "picker-select",
                format!("Select {selected}"),
                PRIMARY,
                selected > 0,
                p,
                Some(click(cx.listener(|app, _, _, cx| {
                    app.screen = Screen::Main;
                    cx.notify();
                }))),
            )),
    )
}

/// Settings (settings.tsx): the trim option and the Light mode switch, the theme choice, and OK.
fn settings_card(app: &EtcherApp, p: &Palette, cx: &mut Context<EtcherApp>) -> Div {
    let trim = setting_row(
        "trim",
        "Trim unallocated space on raw images (in ext-type partitions)",
        app.auto_blockmapping,
        true,
        cx.listener(|app, on: &bool, _, cx| {
            app.set_auto_blockmapping(*on);
            cx.notify();
        }),
    );
    // Light mode has no effect under the Windows theme, which follows the system's app mode.
    let light = setting_row(
        "light",
        "Light mode",
        app.light_mode,
        !app.windows_theme,
        cx.listener(|app, on: &bool, _, cx| {
            app.set_light_mode(*on);
            cx.notify();
        }),
    );
    let theme_choice = |id: &'static str, label: &'static str, selected: bool, value: bool| {
        let fill: Hsla = if selected { PRIMARY.into() } else { theme::WHITE.into() };
        div()
            .id(id)
            .w(px(110.))
            .h(px(36.))
            .rounded(px(18.))
            .border_1()
            .border_color(if selected { PRIMARY } else { MODAL_BORDER })
            .bg(fill)
            .text_color(if selected { theme::WHITE } else { MODAL_BORDER })
            .text_size(px(14.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .child(label)
            .on_click(cx.listener(move |app, _, window, cx| {
                app.set_windows_theme(value, window);
                cx.notify();
            }))
    };
    let theme_row = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(div().flex_1().text_size(px(16.)).child("Theme"))
        .child(theme_choice("theme-etcher", "Etcher", !app.windows_theme, false))
        .child(theme_choice("theme-windows", "Windows", app.windows_theme, true));
    card(
        776.0,
        div().text_size(px(24.)).child("Settings"),
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(trim)
            .child(light)
            .child(theme_row),
        pill(
            "settings-ok",
            "OK",
            PRIMARY,
            true,
            p,
            Some(click(cx.listener(|app, _, _, cx| {
                app.screen = Screen::Main;
                cx.notify();
            }))),
        ),
    )
}

/// One setting: its label, and a switch that calls `on_toggle` with the new value.
fn setting_row(
    id: &'static str,
    label: &'static str,
    on: bool,
    enabled: bool,
    on_toggle: impl Fn(&bool, &mut Window, &mut gpui::App) + 'static,
) -> Div {
    let track = if enabled {
        if on { PRIMARY } else { Rgba { r: 0.47, g: 0.49, b: 0.51, a: 1.0 } }
    } else {
        Rgba { r: 0.78, g: 0.80, b: 0.81, a: 1.0 }
    };
    let knob = div().w(px(18.)).h(px(18.)).rounded(px(9.)).bg(theme::WHITE);
    let switch = div()
        .id(id)
        .w(px(40.))
        .h(px(22.))
        .rounded(px(11.))
        .bg(track)
        .p(px(2.))
        .flex()
        .items_center()
        .when(on, |d| d.justify_end())
        .when(!on, |d| d.justify_start())
        .when(enabled, |d| d.cursor_pointer())
        .child(knob)
        .when(enabled, |d| {
            d.on_click(move |_, window, cx| on_toggle(&!on, window, cx))
        });
    div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(div().flex_1().text_size(px(16.)).child(label))
        .child(switch)
}
