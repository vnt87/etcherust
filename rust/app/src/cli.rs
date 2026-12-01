//! The command line: list the disks, and write an image to one with the same engine as the window.
//! These are the commands the earlier iced app had, kept as they were.

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use etcher_engine::job::{self, Job, Stage};
use etcher_engine::win;

/// `etcher-win list`: one line per disk.
pub fn list() -> ExitCode {
    match win::list_disks() {
        Ok(disks) => {
            for d in disks {
                println!(
                    "disk {}  size {} bytes  removable {}  system {}  target {}  volumes {:?}  name {:?}",
                    d.number, d.size, d.removable, d.holds_system, d.is_target(), d.volumes, d.model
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

/// `etcher-win write <image> <disk> --erase`: writes the image, then verifies the drive.
pub fn write(args: &[String]) -> ExitCode {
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
            Stage::Cancelled => {
                eprintln!("cancelled");
                return ExitCode::FAILURE;
            }
            _ => {}
        }
    }
}
