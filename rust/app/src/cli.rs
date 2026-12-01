//! The command line, for people and for agents. Every action the window takes is also here, with
//! non-interactive commands, machine-readable JSON (`--json`), and stable exit codes. The reference is
//! rust/app/CLI.md. The window and the command line share one engine (rust/engine).
//!
//! No arguments, or `gui`, opens the window. Everything else runs here and exits.

use std::io::{self, BufRead};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use etcher_engine::job::{self, Job, Stage};
use etcher_engine::{settings, source, win};
use serde_json::{Value, json};

/// Exit codes. They are part of the CLI's contract (see CLI.md): do not renumber.
pub mod exit {
    pub const OK: u8 = 0;
    /// The write or the verification failed.
    pub const FAILED: u8 = 1;
    /// A bad command line.
    pub const USAGE: u8 = 2;
    /// Cancelled by `cancel` on stdin, or Ctrl+C.
    pub const CANCELLED: u8 = 3;
    /// Refused before any write: no `--erase`, the target is missing or not eligible.
    pub const REFUSED: u8 = 4;
    /// The image is missing or is not a supported type.
    pub const IMAGE: u8 = 5;
    /// Access denied to the drive: run from an administrator prompt.
    pub const PERMISSION: u8 = 6;
}

/// Runs a command line. Returns None when the window should open instead.
pub fn run(args: &[String]) -> Option<ExitCode> {
    let json = args.iter().any(|a| a == "--json");
    let args: Vec<String> = args.iter().filter(|a| *a != "--json").cloned().collect();
    let out = Out { json };
    let code = match args.first().map(String::as_str) {
        None | Some("gui") => return None,
        Some("help") | Some("--help") | Some("-h") => {
            print_help();
            exit::OK
        }
        Some("version") => version(&out),
        Some("drives") | Some("list") => drives(&out),
        Some("image") => match args.get(1).map(String::as_str) {
            Some("inspect") => match args.get(2) {
                Some(path) => inspect(&out, Path::new(path)),
                None => usage(&out, "usage: etcher-win image inspect <path>"),
            },
            _ => usage(&out, "usage: etcher-win image inspect <path>"),
        },
        Some("write") => write(&out, &args[1..]),
        Some("settings") => match args.get(1).map(String::as_str) {
            Some("get") => settings_get(&out, args.get(2).map(String::as_str)),
            Some("set") => match (args.get(2), args.get(3)) {
                (Some(key), Some(value)) => settings_set(&out, key, value),
                _ => usage(&out, "usage: etcher-win settings set <key> <true|false>"),
            },
            _ => usage(&out, "usage: etcher-win settings get [key] | settings set <key> <true|false>"),
        },
        Some(other) => usage(&out, &format!("unknown command: {other} (try `etcher-win help`)")),
    };
    Some(ExitCode::from(code))
}

/// The output channel: one JSON object per line with `--json`, plain text otherwise. Errors go to
/// stdout as JSON events in JSON mode (so an agent reads one stream), and to stderr otherwise.
struct Out {
    json: bool,
}

impl Out {
    fn event(&self, value: Value, human: impl FnOnce() -> String) {
        if self.json {
            println!("{value}");
        } else {
            println!("{}", human());
        }
    }

    fn error(&self, code: &str, message: &str, exit_code: u8) -> u8 {
        if self.json {
            println!("{}", json!({"event": "error", "code": code, "message": message}));
        } else {
            eprintln!("{message}");
        }
        exit_code
    }
}

fn usage(out: &Out, message: &str) -> u8 {
    out.error("usage", message, exit::USAGE)
}

fn print_help() {
    println!(
        "etcher-win: flash an image to a drive (the window and the command line share one engine).

usage:
  etcher-win                                        open the window
  etcher-win drives                                 list the disks (aliases: list)
  etcher-win image inspect <path>                   check an image file
  etcher-win write <image> <disk> --erase [--skip-validation]
                                                    write and verify; reads `cancel` and `skip` lines on stdin
  etcher-win settings get [key]                     read the settings
  etcher-win settings set <key> <true|false>        change a setting
  etcher-win version                                version and build
  etcher-win help

add --json to any command for machine-readable output. CLI.md has the event formats and exit codes."
    );
}

fn version(out: &Out) -> u8 {
    let version = env!("CARGO_PKG_VERSION");
    out.event(json!({"version": version}), || format!("etcher-win {version}"));
    exit::OK
}

/// The first reason a disk cannot be a target, or None when it can.
fn ineligible_reason(disk: &win::Disk) -> Option<&'static str> {
    if disk.holds_system {
        Some("system drive")
    } else if !disk.removable {
        Some("not removable")
    } else {
        None
    }
}

/// The disk as JSON: the same facts the window's drive table shows.
fn disk_json(disk: &win::Disk) -> Value {
    json!({
        "number": disk.number,
        "path": format!(r"\\.\PHYSICALDRIVE{}", disk.number),
        "name": disk.model,
        "size_bytes": disk.size,
        "removable": disk.removable,
        "system": disk.holds_system,
        "eligible": disk.is_target(),
        "reason": ineligible_reason(disk),
        "volumes": disk.volumes.iter().map(|c| format!("{c}:")).collect::<Vec<_>>(),
    })
}

fn drives(out: &Out) -> u8 {
    match win::list_disks() {
        Ok(disks) => {
            if out.json {
                for disk in &disks {
                    println!("{}", disk_json(disk));
                }
            } else {
                for disk in &disks {
                    let reason = ineligible_reason(disk).map(|r| format!("  ({r})")).unwrap_or_default();
                    println!(
                        "disk {}  {}  {} bytes  eligible {}{}  name {:?}",
                        disk.number,
                        format!("{:?}", disk.volumes),
                        disk.size,
                        disk.is_target(),
                        reason,
                        disk.model
                    );
                }
            }
            exit::OK
        }
        Err(e) => out.error("list_failed", &format!("list failed: {e}"), exit::FAILED),
    }
}

fn inspect(out: &Out, path: &Path) -> u8 {
    let exists = path.is_file();
    let supported = source::is_supported(path);
    let size = source::file_size(path).ok();
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let value = json!({
        "path": path.display().to_string(),
        "exists": exists,
        "supported": supported,
        "extension": extension,
        "size_bytes": size,
    });
    out.event(value, || {
        format!(
            "{}: exists {}, supported {}, size {} bytes",
            path.display(),
            exists,
            supported,
            size.map(|s| s.to_string()).unwrap_or_else(|| "unknown".into())
        )
    });
    if !exists {
        exit::IMAGE
    } else if !supported {
        exit::IMAGE
    } else {
        exit::OK
    }
}

/// The exit code and the error code for a failure message from the engine.
fn failure_codes(message: &str) -> (&'static str, u8) {
    if message.contains("Access is denied") || message.contains("os error 5") {
        ("permission_denied", exit::PERMISSION)
    } else if message.contains("verification failed") {
        ("verification_failed", exit::FAILED)
    } else {
        ("write_failed", exit::FAILED)
    }
}

/// `write <image> <disk> --erase [--skip-validation]`. Streams events; reads `cancel` and `skip` from
/// stdin while it runs.
fn write(out: &Out, args: &[String]) -> u8 {
    let mut positional = Vec::new();
    let mut erase = false;
    let mut skip_validation = false;
    for arg in args {
        match arg.as_str() {
            "--erase" => erase = true,
            "--skip-validation" => skip_validation = true,
            other if other.starts_with("--") => {
                return usage(out, &format!("unknown option: {other}"));
            }
            other => positional.push(other),
        }
    }
    let (Some(image), Some(disk_arg)) = (positional.first(), positional.get(1)) else {
        return usage(out, "usage: etcher-win write <image> <disk> --erase [--skip-validation]");
    };
    if !erase {
        return out.error(
            "erase_required",
            "refusing to write without --erase: all data on the disk is replaced",
            exit::REFUSED,
        );
    }
    let number: u32 = match disk_arg.parse() {
        Ok(n) => n,
        Err(_) => return usage(out, "disk must be a disk number (see `etcher-win drives`)"),
    };
    let image_path = PathBuf::from(image);
    if !image_path.is_file() {
        return out.error("image_not_found", &format!("no image at {image}"), exit::IMAGE);
    }
    if !source::is_supported(&image_path) {
        return out.error("image_unsupported", &format!("unsupported image type: {image}"), exit::IMAGE);
    }
    let disks = match win::list_disks() {
        Ok(disks) => disks,
        Err(e) => return out.error("list_failed", &format!("list failed: {e}"), exit::FAILED),
    };
    let Some(disk) = disks.into_iter().find(|d| d.number == number) else {
        return out.error("target_not_found", &format!("no disk {number}"), exit::REFUSED);
    };
    if let Some(reason) = ineligible_reason(&disk) {
        return out.error(
            "target_not_eligible",
            &format!("disk {number} is not a target: {reason}"),
            exit::REFUSED,
        );
    }
    let image_size = source::file_size(&image_path).ok();
    out.event(
        json!({"event": "started", "image": image, "image_size_bytes": image_size,
               "disk": number, "name": disk.model, "size_bytes": disk.size}),
        || format!("writing {image} to disk {number} ({})", disk.model),
    );

    let job = Job::new();
    if skip_validation {
        job.skip.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let cancel = job.cancel.clone();
    let skip = job.skip.clone();
    job::start(job.clone(), image_path, disk);
    spawn_controls(out.json, cancel, skip);

    let mut last = Stage::Idle;
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let stage = job.stage();
        if stage != last {
            last = stage;
            if let Some(name) = stage_name(stage) {
                out.event(json!({"event": "stage", "stage": name}), || format!("stage: {name}"));
            }
        }
        match stage {
            Stage::Writing | Stage::Verifying => {
                let percent = (job.fraction() as f64 * 1000.0).round() / 10.0;
                let speed = job.speed_mb_s();
                let eta = job.eta_secs();
                let name = stage_name(stage).unwrap_or("");
                out.event(
                    json!({"event": "progress", "stage": name, "percent": percent,
                           "speed_mb_s": speed, "eta_s": eta}),
                    || match (speed, eta) {
                        (Some(s), Some(e)) => format!("{name} {percent:.1}%  {s:.2} MB/s  ETA {e:.0}s"),
                        _ => format!("{name} {percent:.1}%"),
                    },
                );
            }
            Stage::Done => {
                let skipped = job.was_skipped();
                let average = job.average_mb_s();
                out.event(
                    json!({"event": "done", "verified": !skipped, "skipped_validation": skipped,
                           "average_mb_s": average}),
                    || {
                        if skipped {
                            "done: written, validation skipped".into()
                        } else {
                            "done: written and verified".into()
                        }
                    },
                );
                return exit::OK;
            }
            Stage::Cancelled => {
                out.event(json!({"event": "cancelled"}), || "cancelled".into());
                return exit::CANCELLED;
            }
            Stage::Failed => {
                let message = job.error().unwrap_or_else(|| "write failed".into());
                let (code, exit_code) = failure_codes(&message);
                return out.error(code, &message, exit_code);
            }
            Stage::Idle => {}
        }
    }
}

fn stage_name(stage: Stage) -> Option<&'static str> {
    match stage {
        Stage::Idle => Some("starting"),
        Stage::Writing => Some("writing"),
        Stage::Verifying => Some("verifying"),
        Stage::Done | Stage::Failed | Stage::Cancelled => None,
    }
}

/// Reads control lines from stdin while a write runs: `cancel` stops it, `skip` skips validation.
/// The thread ends with stdin; the write itself decides when the command ends.
fn spawn_controls(json: bool, cancel: Arc<std::sync::atomic::AtomicBool>, skip: Arc<std::sync::atomic::AtomicBool>) {
    std::thread::spawn(move || {
        for line in io::stdin().lock().lines() {
            let Ok(line) = line else { break };
            match line.trim() {
                "" => {}
                "cancel" => cancel.store(true, std::sync::atomic::Ordering::Relaxed),
                "skip" => skip.store(true, std::sync::atomic::Ordering::Relaxed),
                other => {
                    if json {
                        println!("{}", json!({"event": "control_error", "message": format!("unknown control: {other}")}));
                    } else {
                        eprintln!("unknown control: {other} (use cancel or skip)");
                    }
                }
            }
        }
    });
}

/// The settings a command line can read and change: the same keys as the window's Settings
/// (ADR-005 and the settings file in rust/engine).
const SETTINGS: [(&str, bool); 3] = [
    (settings::AUTO_BLOCKMAPPING, true),
    (settings::LIGHT_MODE, false),
    (settings::WINDOWS_THEME, false),
];

fn settings_get(out: &Out, key: Option<&str>) -> u8 {
    let keys: Vec<(&str, bool)> = match key {
        Some(key) => match SETTINGS.iter().find(|(k, _)| *k == key) {
            Some(&(k, default)) => vec![(k, default)],
            None => return out.error("unknown_setting", &format!("unknown setting: {key}"), exit::USAGE),
        },
        None => SETTINGS.to_vec(),
    };
    for (k, default) in keys {
        let value = settings::get_bool(k, default);
        out.event(json!({"setting": k, "value": value}), || format!("{k} = {value}"));
    }
    exit::OK
}

fn settings_set(out: &Out, key: &str, value: &str) -> u8 {
    if !SETTINGS.iter().any(|(k, _)| *k == key) {
        return out.error("unknown_setting", &format!("unknown setting: {key}"), exit::USAGE);
    }
    let parsed = match value {
        "true" => true,
        "false" => false,
        _ => return out.error("bad_value", "the value must be true or false", exit::USAGE),
    };
    match settings::set_bool(key, parsed) {
        Ok(()) => {
            out.event(json!({"setting": key, "value": parsed}), || format!("{key} = {parsed}"));
            exit::OK
        }
        Err(e) => out.error("settings_write_failed", &format!("could not save settings: {e}"), exit::FAILED),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(holds_system: bool, removable: bool) -> win::Disk {
        win::Disk {
            number: 4,
            size: 4_027_580_416,
            removable,
            holds_system,
            volumes: vec!['F'],
            model: "UFD 2.0".into(),
        }
    }

    #[test]
    fn a_system_drive_is_never_eligible_and_says_why() {
        assert_eq!(ineligible_reason(&disk(true, true)), Some("system drive"));
        assert_eq!(ineligible_reason(&disk(false, false)), Some("not removable"));
        assert_eq!(ineligible_reason(&disk(false, true)), None);
    }

    #[test]
    fn the_disk_json_carries_the_eligibility_and_path() {
        let value = disk_json(&disk(false, true));
        assert_eq!(value["path"], r"\\.\PHYSICALDRIVE4");
        assert_eq!(value["eligible"], true);
        assert_eq!(value["reason"], Value::Null);
        assert_eq!(value["volumes"][0], "F:");
    }

    #[test]
    fn engine_failures_map_to_their_codes() {
        assert_eq!(failure_codes("Access is denied. (os error 5)").1, exit::PERMISSION);
        assert_eq!(failure_codes("verification failed: the drive does not match the image").0, "verification_failed");
        assert_eq!(failure_codes("something else").0, "write_failed");
    }

    #[test]
    fn unknown_commands_are_usage_errors() {
        let args = vec!["bogus".to_string()];
        let code = run(&args).expect("handled, not the window");
        assert_eq!(code, ExitCode::from(exit::USAGE));
    }

    #[test]
    fn no_arguments_and_gui_open_the_window() {
        assert!(run(&[]).is_none());
        assert!(run(&["gui".to_string()]).is_none());
    }
}
