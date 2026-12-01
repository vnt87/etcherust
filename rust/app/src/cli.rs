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

use etcherust_engine::badblocks::{self, CheckStage};
use etcherust_engine::job::{self, Job, Stage};
use etcherust_engine::{check, download, probe, settings, source, win};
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
    /// The bad-block check finished and found bad blocks or fake capacity (`badblocks`).
    pub const CHECK_FAILED: u8 = 7;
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
                None => usage(&out, "usage: etcherust image inspect <path>"),
            },
            Some("checksum") => match args.get(2) {
                Some(path) => checksum(&out, Path::new(path)),
                None => usage(&out, "usage: etcherust image checksum <path>"),
            },
            _ => usage(&out, "usage: etcherust image inspect|checksum <path>"),
        },
        Some("write") => write(&out, &args[1..]),
        Some("badblocks") => badblocks(&out, &args[1..]),
        Some("settings") => match args.get(1).map(String::as_str) {
            Some("get") => settings_get(&out, args.get(2).map(String::as_str)),
            Some("set") => match (args.get(2), args.get(3)) {
                (Some(key), Some(value)) => settings_set(&out, key, value),
                _ => usage(&out, "usage: etcherust settings set <key> <true|false>"),
            },
            _ => usage(&out, "usage: etcherust settings get [key] | settings set <key> <true|false>"),
        },
        Some(other) => usage(&out, &format!("unknown command: {other} (try `etcherust help`)")),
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
        "etcherust: flash an image to a drive (the window and the command line share one engine).

usage:
  etcherust                                        open the window
  etcherust drives                                 list the disks (aliases: list)
  etcherust image inspect <path>                   check an image file (warnings too)
  etcherust image checksum <path>                  MD5, SHA-1, SHA-256 and SHA-512 of an image
  etcherust badblocks <disk> --erase [--limit-mib N]  test a drive for bad blocks and fake capacity
  etcherust write <image|https-url> <disk> --erase [--skip-validation] [--sha256 <hex>] [--log <file>]
                                                    write and verify; reads `cancel` and `skip` lines on stdin
  etcherust settings get [key]                     read the settings
  etcherust settings set <key> <true|false>        change a setting
  etcherust version                                version and build
  etcherust help

add --json to any command for machine-readable output. CLI.md has the event formats and exit codes."
    );
}

fn version(out: &Out) -> u8 {
    let version = env!("CARGO_PKG_VERSION");
    out.event(json!({"version": version}), || format!("etcherust {version}"));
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
    if !exists || !supported {
        let value = json!({"path": path.display().to_string(), "exists": exists,
                           "supported": supported, "extension": extension_of(path)});
        out.event(value, || format!("{}: exists {exists}, supported {supported}", path.display()));
        return exit::IMAGE;
    }
    let probe = match probe::probe(path) {
        Ok(p) => p,
        Err(e) => return out.error("image_unreadable", &format!("cannot read the image: {e}"), exit::IMAGE),
    };
    let warnings = image_warnings(&probe);
    let value = json!({
        "path": path.display().to_string(),
        "exists": true,
        "supported": true,
        "extension": extension_of(path),
        "size_bytes": probe.file_size,
        "has_partition_table": probe.has_partition_table,
        "looks_like_windows": probe.looks_like_windows,
        "warnings": warnings,
    });
    out.event(value, || {
        let mut lines = vec![format!("{}: {} bytes", path.display(), probe.file_size)];
        for w in &warnings {
            lines.push(format!("warning: {w}"));
        }
        lines.join("\n")
    });
    exit::OK
}

fn extension_of(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// The warnings the window shows for an image, in the original's order: a Windows image, else a
/// missing partition table (source-selector.tsx). They do not stop a write.
fn image_warnings(probe: &probe::Probe) -> Vec<&'static str> {
    if probe.looks_like_windows {
        vec!["windows_image"]
    } else if !probe.has_partition_table {
        vec!["missing_partition_table"]
    } else {
        Vec::new()
    }
}

/// `image checksum <path>`: MD5, SHA-1, SHA-256 and SHA-512 of the file.
fn checksum(out: &Out, path: &Path) -> u8 {
    if !path.is_file() {
        return out.error("image_not_found", &format!("no image at {}", path.display()), exit::IMAGE);
    }
    match probe::digests(path) {
        Ok(d) => {
            out.event(
                json!({"path": path.display().to_string(), "md5": d.md5, "sha1": d.sha1,
                       "sha256": d.sha256, "sha512": d.sha512}),
                || format!("md5 {}\nsha1 {}\nsha256 {}\nsha512 {}", d.md5, d.sha1, d.sha256, d.sha512),
            );
            exit::OK
        }
        Err(e) => out.error("image_unreadable", &format!("cannot read the image: {e}"), exit::IMAGE),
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

/// `write <image|https-url> <disk> --erase [--skip-validation] [--sha256 <hex>]`. Streams events; reads `cancel` and `skip` from
/// stdin while it runs.
fn write(out: &Out, args: &[String]) -> u8 {
    let mut positional = Vec::new();
    let mut erase = false;
    let mut skip_validation = false;
    let mut sha256: Option<String> = None;
    let mut log_arg: Option<PathBuf> = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--erase" => erase = true,
            "--skip-validation" => skip_validation = true,
            "--sha256" => match rest.next().and_then(|v| download::normalise_sha256(v)) {
                Some(hash) => sha256 = Some(hash),
                None => return usage(out, "--sha256 needs 64 hex digits (the SHA-256 of the image)"),
            },
            "--log" => match rest.next() {
                Some(path) => log_arg = Some(PathBuf::from(path)),
                None => return usage(out, "--log needs a file path"),
            },
            other if other.starts_with("--") => {
                return usage(out, &format!("unknown option: {other}"));
            }
            other => positional.push(other),
        }
    }
    let log_path = log_arg.or_else(etcherust_engine::log::default_path);
    let (Some(image), Some(disk_arg)) = (positional.first(), positional.get(1)) else {
        return usage(out, "usage: etcherust write <image|https-url> <disk> --erase [--skip-validation] [--sha256 <hex>]");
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
        Err(_) => return usage(out, "disk must be a disk number (see `etcherust drives`)"),
    };
    let from_url = download::is_url(image);
    let image_path = PathBuf::from(image);
    if from_url {
        if !download::is_https(image) {
            return out.error("url_not_https", "only https:// links can be downloaded", exit::IMAGE);
        }
        match download::file_name_of(image) {
            Some(name) if source::is_supported(Path::new(&name)) => {}
            _ => {
                return out.error(
                    "image_unsupported",
                    &format!("the link does not name a supported image: {}", download::without_query(image)),
                    exit::IMAGE,
                )
            }
        }
    } else {
        if !image_path.is_file() {
            return out.error("image_not_found", &format!("no image at {image}"), exit::IMAGE);
        }
        if !source::is_supported(&image_path) {
            return out.error("image_unsupported", &format!("unsupported image type: {image}"), exit::IMAGE);
        }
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
    // A link is downloaded now, after the disk checks and before the checks that need the file's size.
    let (image_path, downloaded_verified) = if from_url {
        match download_first(out, image, sha256.clone(), log_path.clone()) {
            Ok(found) => found,
            Err(code) => return code,
        }
    } else {
        (image_path, false)
    };
    let image_size = source::file_size(&image_path).ok().unwrap_or(0);
    if let Some(conflict) = check::conflict(&disk, &image_path, image_size) {
        let code = match conflict {
            check::Conflict::TooSmall => "target_too_small",
            check::Conflict::ContainsImage => "target_contains_image",
        };
        return out.error(code, &format!("disk {number}: {}", conflict.message()), exit::REFUSED);
    }
    // A local image given --sha256 is checked before anything is erased.
    let checksum_verified = if from_url {
        downloaded_verified
    } else if let Some(expected) = &sha256 {
        let actual = match download::sha256_of(&image_path, &std::sync::atomic::AtomicBool::new(false)) {
            Ok(actual) => actual,
            Err(e) => return out.error("image_unreadable", &format!("cannot read the image: {e}"), exit::IMAGE),
        };
        if &actual != expected {
            return out.error(
                "checksum_mismatch",
                &format!("the image is {actual}, but the checksum is {expected}; nothing was written"),
                exit::FAILED,
            );
        }
        true
    } else {
        false
    };
    let shown_image: &str = if from_url { download::without_query(image) } else { *image };
    let mut warnings = match probe::probe(&image_path) {
        Ok(p) => image_warnings(&p),
        Err(_) => Vec::new(),
    };
    if !check::drive_has_partition_table(number).unwrap_or(true) {
        warnings.push("target_missing_partition_table");
    }
    out.event(
        json!({"event": "started", "image": shown_image, "image_size_bytes": image_size,
               "disk": number, "name": disk.model, "size_bytes": disk.size, "warnings": warnings,
               "checksum_verified": checksum_verified}),
        || format!("writing {image} to disk {number} ({})", disk.model),
    );

    let job = Job::new();
    if skip_validation {
        job.skip.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let cancel = job.cancel.clone();
    let skip = job.skip.clone();
    job::start(job.clone(), image_path, disk, log_path);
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

/// Downloads the image for `write <https-url>`, with its progress as events. Returns the file and whether
/// it was checked against a checksum. On failure, returns the exit code after the error event.
fn download_first(out: &Out, url: &str, sha256: Option<String>, log: Option<PathBuf>) -> Result<(PathBuf, bool), u8> {
    let job = download::Job::new();
    let cancel = job.cancel.clone();
    let dir = download::default_dir().unwrap_or_else(std::env::temp_dir);
    download::start(job.clone(), download::Request { url: url.to_string(), dir, sha256, log });
    spawn_controls(out.json, cancel, Arc::new(std::sync::atomic::AtomicBool::new(false)));

    let mut last = download::Stage::Idle;
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let stage = job.stage();
        if stage != last {
            last = stage;
            if let Some(name) = download_stage_name(stage) {
                out.event(json!({"event": "stage", "stage": name}), || format!("stage: {name}"));
            }
        }
        match stage {
            download::Stage::Downloading => {
                let percent = job.fraction().map(|f| (f as f64 * 1000.0).round() / 10.0);
                let speed = job.speed_mb_s();
                out.event(
                    json!({"event": "progress", "stage": "downloading", "percent": percent,
                           "speed_mb_s": speed, "bytes_done": job.done(), "bytes_total": job.total()}),
                    || match (percent, speed) {
                        (Some(p), Some(s)) => format!("downloading {p:.1}%  {s:.2} MB/s"),
                        _ => format!("downloading {} bytes", job.done()),
                    },
                );
            }
            download::Stage::Ready => {
                let Some(file) = job.file() else {
                    return Err(out.error("download_failed", "the download ended without a file", exit::FAILED));
                };
                let verified = job.verified();
                out.event(
                    json!({"event": "downloaded", "file": file.display().to_string(), "verified": verified}),
                    || format!("downloaded to {} ({})", file.display(), if verified { "verified" } else { "not verified: no checksum" }),
                );
                return Ok((file, verified));
            }
            download::Stage::Failed => {
                let message = job.error().unwrap_or_else(|| "the download failed".into());
                let code = if message.starts_with("checksum mismatch") { "checksum_mismatch" } else { "download_failed" };
                return Err(out.error(code, &message, exit::FAILED));
            }
            download::Stage::Cancelled => {
                out.event(json!({"event": "cancelled"}), || "cancelled".into());
                return Err(exit::CANCELLED);
            }
            download::Stage::Idle | download::Stage::Verifying => {}
        }
    }
}

fn download_stage_name(stage: download::Stage) -> Option<&'static str> {
    match stage {
        download::Stage::Idle => Some("starting"),
        download::Stage::Downloading => Some("downloading"),
        download::Stage::Verifying => Some("checking_download"),
        download::Stage::Ready | download::Stage::Failed | download::Stage::Cancelled => None,
    }
}

/// `badblocks <disk> --erase [--limit-mib N]`: writes a test pattern to the drive and reads it back.
/// Like a write, it replaces all the data on the drive. Exit 0 when the drive passes, 7 when it does not.
/// `skip` on stdin does nothing here; `cancel` stops the check.
fn badblocks(out: &Out, args: &[String]) -> u8 {
    let mut positional = Vec::new();
    let mut erase = false;
    let mut limit_mib: Option<u64> = None;
    let mut log_arg: Option<PathBuf> = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--erase" => erase = true,
            "--log" => match rest.next() {
                Some(path) => log_arg = Some(PathBuf::from(path)),
                None => return usage(out, "--log needs a file path"),
            },
            "--limit-mib" => match rest.next().and_then(|v| v.parse::<u64>().ok()) {
                Some(n) if n > 0 => limit_mib = Some(n),
                _ => return usage(out, "--limit-mib needs a whole number of MiB, above 0"),
            },
            other if other.starts_with("--") => return usage(out, &format!("unknown option: {other}")),
            other => positional.push(other),
        }
    }
    let Some(disk_arg) = positional.first() else {
        return usage(out, "usage: etcherust badblocks <disk> --erase [--limit-mib N]");
    };
    if !erase {
        return out.error(
            "erase_required",
            "refusing to check without --erase: the check replaces all data on the disk",
            exit::REFUSED,
        );
    }
    let number: u32 = match disk_arg.parse() {
        Ok(n) => n,
        Err(_) => return usage(out, "disk must be a disk number (see `etcherust drives`)"),
    };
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
    let limit_bytes = limit_mib.map(|m| m * 1024 * 1024);
    let tested = limit_bytes.map_or(disk.size, |l| disk.size.min(l)) / badblocks::BLOCK as u64
        * badblocks::BLOCK as u64;
    out.event(
        json!({"event": "started", "disk": number, "name": disk.model,
               "size_bytes": disk.size, "tested_bytes": tested}),
        || format!("checking disk {number} ({}) for bad blocks", disk.model),
    );

    let job = badblocks::Job::new();
    let cancel = job.cancel.clone();
    let log_path = log_arg.or_else(etcherust_engine::log::default_path);
    badblocks::start(job.clone(), disk, limit_bytes, log_path);
    spawn_controls(out.json, cancel, Arc::new(std::sync::atomic::AtomicBool::new(false)));

    let mut last = CheckStage::Idle;
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let stage = job.stage();
        if stage != last {
            last = stage;
            if let Some(name) = check_stage_name(stage) {
                out.event(json!({"event": "stage", "stage": name}), || format!("stage: {name}"));
            }
        }
        match stage {
            CheckStage::Writing | CheckStage::Reading => {
                let percent = (job.fraction() as f64 * 1000.0).round() / 10.0;
                let speed = job.speed_mb_s();
                let name = check_stage_name(stage).unwrap_or("");
                out.event(
                    json!({"event": "progress", "stage": name, "percent": percent, "speed_mb_s": speed}),
                    || match speed {
                        Some(s) => format!("{name} {percent:.1}%  {s:.2} MB/s"),
                        None => format!("{name} {percent:.1}%"),
                    },
                );
            }
            CheckStage::Done => {
                let Some(report) = job.report() else {
                    return out.error("check_failed", "the check ended without a report", exit::FAILED);
                };
                let passed = report.passed();
                let ranges: Vec<Value> = report
                    .bad_ranges
                    .iter()
                    .map(|&(offset, length)| json!({"offset_bytes": offset, "length_bytes": length}))
                    .collect();
                out.event(
                    json!({"event": "done", "passed": passed, "tested_bytes": report.tested_bytes,
                           "blocks": report.blocks, "bad_blocks": report.bad_blocks,
                           "read_errors": report.read_errors, "write_errors": report.write_errors,
                           "bad_ranges": ranges, "fake_capacity_bytes": report.fake_capacity_bytes}),
                    || {
                        let mut line = if passed {
                            format!("done: no bad blocks in {} bytes", report.tested_bytes)
                        } else {
                            format!("done: {} bad blocks", report.bad_blocks)
                        };
                        if let Some(real) = report.fake_capacity_bytes {
                            line.push_str(&format!("; the drive holds about {real} bytes, not what it reports"));
                        }
                        line
                    },
                );
                return if passed { exit::OK } else { exit::CHECK_FAILED };
            }
            CheckStage::Cancelled => {
                out.event(json!({"event": "cancelled"}), || "cancelled".into());
                return exit::CANCELLED;
            }
            CheckStage::Failed => {
                let message = job.error().unwrap_or_else(|| "the check failed".into());
                if message.contains("Access is denied") || message.contains("os error 5") {
                    return out.error("permission_denied", &message, exit::PERMISSION);
                }
                return out.error("check_failed", &message, exit::FAILED);
            }
            CheckStage::Idle => {}
        }
    }
}

fn check_stage_name(stage: CheckStage) -> Option<&'static str> {
    match stage {
        CheckStage::Idle => Some("starting"),
        CheckStage::Writing => Some("writing"),
        CheckStage::Reading => Some("reading"),
        CheckStage::Done | CheckStage::Failed | CheckStage::Cancelled => None,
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
