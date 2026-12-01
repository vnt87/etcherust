//! State tests for the GPUI app: the rules in app.rs, run on the real entity with GPUI's test
//! harness. Tests that set a write's state use the engine's preview jobs, so they run with
//! `cargo test --features preview`.

use etcherust_engine::win;
use gpui::{AppContext, Keystroke, TestAppContext};

#[cfg(feature = "preview")]
use etcherust_engine::{job::Job, job::Stage};
#[cfg(feature = "preview")]
use std::path::PathBuf;

use crate::app::{Dialog, EtcherApp};
use crate::theme::palette;

fn disk(number: u32, size: u64) -> win::Disk {
    win::Disk {
        number,
        size,
        removable: true,
        holds_system: false,
        volumes: vec!['F'],
        model: format!("disk {number}"),
    }
}

fn new_app(cx: &mut TestAppContext) -> gpui::Entity<EtcherApp> {
    cx.new(|cx| EtcherApp::new(cx))
}

fn key(name: &str, text: Option<&str>) -> Keystroke {
    Keystroke {
        modifiers: Default::default(),
        key: name.into(),
        key_char: text.map(str::to_string),
    }
}

#[gpui::test]
fn a_large_drive_is_flagged_before_any_write(cx: &mut TestAppContext) {
    let app = new_app(cx);
    app.update(cx, |app, _| {
        app.disks = vec![disk(4, 200_000_000_000)];
        app.selected = Some(0);
        assert!(app.large_drive_selected());
    });
}

#[gpui::test]
fn a_normal_drive_is_not_flagged(cx: &mut TestAppContext) {
    let app = new_app(cx);
    app.update(cx, |app, _| {
        app.disks = vec![disk(4, 4_027_580_416)];
        app.selected = Some(0);
        assert!(!app.large_drive_selected());
        app.selected = None;
        assert!(!app.large_drive_selected());
    });
}

#[gpui::test]
fn the_url_box_takes_letters_and_backspace(cx: &mut TestAppContext) {
    let app = new_app(cx);
    app.update(cx, |app, cx| {
        app.url_key(&key("h", Some("h")), cx);
        app.url_key(&key("i", Some("i")), cx);
        assert_eq!(app.url, "hi");
        app.url_key(&key("backspace", None), cx);
        assert_eq!(app.url, "h");
    });
}

#[gpui::test]
fn escape_closes_the_url_box_and_enter_refuses_a_link_that_is_not_https(cx: &mut TestAppContext) {
    let app = new_app(cx);
    app.update(cx, |app, cx| {
        app.dialog = Some(Dialog::Url);
        app.url_key(&key("escape", None), cx);
        assert!(app.dialog.is_none());
        app.dialog = Some(Dialog::Url);
        app.url_key(&key("h", Some("h")), cx);
        app.url_key(&key("enter", None), cx);
        assert!(app.dialog.is_none());
        assert!(app.download.is_none());
        assert_eq!(app.notice.as_deref(), Some("Only https:// links can be downloaded."));
    });
}

#[cfg(feature = "preview")]
#[gpui::test]
fn a_failed_write_opens_attention_once_with_its_message(cx: &mut TestAppContext) {
    let app = new_app(cx);
    app.update(cx, |app, _| {
        app.job = Some(Job::preview(Stage::Failed, 0.3, Some("boom"), false));
        app.tick();
        app.tick();
        match &app.dialog {
            Some(Dialog::Attention(message)) => assert_eq!(message, "boom"),
            _ => panic!("expected the Attention dialog"),
        }
    });
}

#[cfg(feature = "preview")]
#[gpui::test]
fn retry_keeps_the_targets_and_cancel_clears_them(cx: &mut TestAppContext) {
    let app = new_app(cx);
    app.update(cx, |app, _| {
        app.disks = vec![disk(4, 4_027_580_416)];
        app.selected = Some(0);
        app.job = Some(Job::preview(Stage::Failed, 0.3, Some("boom"), false));
        app.dialog = Some(Dialog::Attention("boom".into()));
        app.retry_flash();
        assert!(app.job.is_none() && app.dialog.is_none());
        assert_eq!(app.selected, Some(0));

        app.job = Some(Job::preview(Stage::Failed, 0.3, Some("boom"), false));
        app.dialog = Some(Dialog::Attention("boom".into()));
        app.cancel_attention();
        assert!(app.job.is_none() && app.dialog.is_none());
        assert_eq!(app.selected, None);
    });
}

#[cfg(feature = "preview")]
#[gpui::test]
fn a_cancelled_write_clears_its_job_on_the_next_tick(cx: &mut TestAppContext) {
    let app = new_app(cx);
    app.update(cx, |app, _| {
        app.job = Some(Job::preview(Stage::Cancelled, 0.2, None, false));
        app.tick();
        assert!(app.job.is_none());
        assert!(app.dialog.is_none());
    });
}

#[cfg(feature = "preview")]
#[gpui::test]
fn flash_another_keeps_the_image_and_clears_the_target(cx: &mut TestAppContext) {
    let app = new_app(cx);
    app.update(cx, |app, _| {
        app.image = Some(PathBuf::from("a.img"));
        app.selected = Some(0);
        app.job = Some(Job::preview(Stage::Done, 1.0, None, false));
        app.flash_another();
        assert!(app.job.is_none());
        assert_eq!(app.selected, None);
        assert!(app.image.is_some());
    });
}

#[cfg(feature = "preview")]
#[gpui::test]
fn the_image_cannot_be_cleared_during_a_write(cx: &mut TestAppContext) {
    let app = new_app(cx);
    app.update(cx, |app, _| {
        app.image = Some(PathBuf::from("a.img"));
        app.job = Some(Job::preview(Stage::Writing, 0.5, None, false));
        app.clear_image();
        assert!(app.image.is_some());
    });
}

#[test]
fn the_windows_theme_is_transparent_and_follows_the_system() {
    let dark = palette(true, false, true);
    assert_eq!(dark.window_bg.a, 0.0, "the Mica background must be transparent");
    assert!(dark.ink.l > 0.9, "dark system: white text");
    let light = palette(true, true, false);
    assert!(light.ink.l < 0.5, "light system: dark text, whatever Light mode says");
}

#[test]
fn the_etcher_theme_is_opaque_and_follows_light_mode() {
    let dark = palette(false, false, true);
    assert_eq!(dark.window_bg.a, 1.0);
    let light = palette(false, true, true);
    assert!(light.window_bg.l > 0.9, "Light mode: white background");
}
