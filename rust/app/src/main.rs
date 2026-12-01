//! Etcher for Windows (Rust rewrite, in progress). See rust/MAP.md for the plan.
//!
//!   etcher-win                       open the app
//!   etcher-win list                  list disks
//!   etcher-win write <image> <disk> --erase   write and verify from the command line

mod mica;
mod ui;

// The engine lives in rust/engine (etcher-engine); the names keep their module paths.
use etcher_engine::{job, settings, source, win};

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use job::{Job, Stage};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => match ui::run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("window failed: {e}");
                ExitCode::FAILURE
            }
        },
        Some("list") => list(),
        Some("write") => write(&args[1..]),
        _ => {
            eprintln!("usage: etcher-win | etcher-win list | etcher-win write <image> <disk> --erase");
            ExitCode::from(2)
        }
    }
}

fn list() -> ExitCode {
    match win::list_disks() {
        Ok(disks) => {
            for d in disks {
                println!(
                    "disk {}  size {} bytes  removable {}  system {}  target {}  volumes {:?}",
                    d.number, d.size, d.removable, d.holds_system, d.is_target(), d.volumes
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("list failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn write(args: &[String]) -> ExitCode {
    let (Some(image), Some(number), Some(flag)) = (args.first(), args.get(1), args.get(2)) else {
        eprintln!("usage: etcher-win write <image> <disk> --erase");
        return ExitCode::from(2);
    };
    if flag != "--erase" {
        eprintln!("refusing to write without --erase: all data on the disk is replaced");
        return ExitCode::from(2);
    }
    let number: u32 = match number.parse() {
        Ok(n) => n,
        Err(_) => {
            eprintln!("disk must be a number");
            return ExitCode::from(2);
        }
    };
    let disk = match win::list_disks() {
        Ok(disks) => disks.into_iter().find(|d| d.number == number),
        Err(e) => {
            eprintln!("list failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(disk) = disk else {
        eprintln!("no disk {number}");
        return ExitCode::FAILURE;
    };
    let job = Job::new();
    job::start(job.clone(), PathBuf::from(image), disk);
    let mut last = Stage::Idle;
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let stage = job.stage();
        if stage != last {
            println!("stage: {stage:?}");
            last = stage;
        }
        match stage {
            Stage::Done => {
                println!("verified: the drive matches the image");
                return ExitCode::SUCCESS;
            }
            Stage::Failed => {
                eprintln!("failed: {}", job.error().unwrap_or_default());
                return ExitCode::FAILURE;
            }
            _ => {}
        }
    }
}
