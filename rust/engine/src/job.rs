//! The write job. It runs in a worker thread and reports through shared counters, which the UI polls.
//!
//! Stages: writing (progress is the compressed bytes read, out of the file size), then verifying
//! (progress is the image bytes read back, out of the image length).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::{log, sink, source, win};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Idle,
    Writing,
    Verifying,
    Done,
    Failed,
    Cancelled,
}

#[derive(Default)]
pub struct Job {
    stage: AtomicU8,
    pub done: AtomicU64,
    pub total: AtomicU64,
    error: Mutex<Option<String>>,
    /// When the writing stage started, for speed and ETA.
    started: Mutex<Option<Instant>>,
    /// Set by the user's Cancel: the write or verify stops with a cancelled error.
    pub cancel: Arc<AtomicBool>,
    /// Set by the user's Skip on the Validating step: verification stops and counts as a match.
    pub skip: Arc<AtomicBool>,
    /// Uncompressed image length, set once writing has finished (for the average speed).
    pub image_bytes: AtomicU64,
    /// Seconds from the start of writing to the end of it.
    write_secs: Mutex<Option<f64>>,
}

impl Job {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn stage(&self) -> Stage {
        match self.stage.load(Ordering::Relaxed) {
            1 => Stage::Writing,
            2 => Stage::Verifying,
            3 => Stage::Done,
            4 => Stage::Failed,
            5 => Stage::Cancelled,
            _ => Stage::Idle,
        }
    }

    fn set_stage(&self, stage: Stage) {
        let value = match stage {
            Stage::Idle => 0,
            Stage::Writing => 1,
            Stage::Verifying => 2,
            Stage::Done => 3,
            Stage::Failed => 4,
            Stage::Cancelled => 5,
        };
        self.stage.store(value, Ordering::Relaxed);
    }

    /// Progress through the current stage, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return 0.0;
        }
        (self.done.load(Ordering::Relaxed) as f32 / total as f32).clamp(0.0, 1.0)
    }

    /// True when the user skipped validation (the original's "Validation has been skipped").
    pub fn was_skipped(&self) -> bool {
        self.skip.load(Ordering::Relaxed)
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|e| e.clone())
    }

    /// Writing speed in MB per second, once some bytes have been written.
    pub fn speed_mb_s(&self) -> Option<f64> {
        let started = (*self.started.lock().ok()?)?;
        let secs = started.elapsed().as_secs_f64();
        let done = self.done.load(Ordering::Relaxed) as f64;
        if secs < 1.0 || done <= 0.0 {
            return None;
        }
        Some(done / secs / 1_000_000.0)
    }

    /// The average write speed in MB per second, as the original shows it on the finish page
    /// (image size over the time spent writing). None until writing has finished.
    pub fn average_mb_s(&self) -> Option<f64> {
        let secs = (*self.write_secs.lock().ok()?)?;
        let bytes = self.image_bytes.load(Ordering::Relaxed) as f64;
        if secs <= 0.0 || bytes <= 0.0 {
            return None;
        }
        Some(bytes / secs / 1_000_000.0)
    }

    /// Seconds left in the writing stage, at the current speed.
    pub fn eta_secs(&self) -> Option<f64> {
        let speed = self.speed_mb_s()?;
        let left = self.total.load(Ordering::Relaxed).saturating_sub(self.done.load(Ordering::Relaxed)) as f64;
        Some(left / (speed * 1_000_000.0))
    }

    fn begin(&self, stage: Stage, total: u64) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
        if stage == Stage::Writing {
            if let Ok(mut s) = self.started.lock() {
                *s = Some(Instant::now());
            }
        }
        if stage == Stage::Verifying {
            let elapsed = self.started.lock().ok().and_then(|s| *s).map(|t| t.elapsed().as_secs_f64());
            if let Ok(mut w) = self.write_secs.lock() {
                *w = elapsed;
            }
        }
        self.set_stage(stage);
    }
}

/// Starts writing `image` to `disk` and verifying it, on a worker thread. When `log` is given, the
/// finished write is appended to that activity log (see `log`).
pub fn start(job: Arc<Job>, image: PathBuf, disk: win::Disk, log: Option<PathBuf>) {
    std::thread::spawn(move || {
        let outcome = run(&job, &image, &disk);
        let (result, error) = match outcome {
            Ok(()) if job.was_skipped() => {
                job.set_stage(Stage::Done);
                ("validation_skipped", None)
            }
            Ok(()) => {
                job.set_stage(Stage::Done);
                ("verified", None)
            }
            Err(_) if job.cancel.load(Ordering::Relaxed) => {
                job.set_stage(Stage::Cancelled);
                ("cancelled", None)
            }
            Err(e) => {
                let message = e.to_string();
                if let Ok(mut slot) = job.error.lock() {
                    *slot = Some(message.clone());
                }
                job.set_stage(Stage::Failed);
                ("failed", Some(message))
            }
        };
        if let Some(path) = log {
            let mut fields = vec![
                ("result", result.to_string()),
                ("image", image.display().to_string()),
                ("disk", disk.number.to_string()),
                ("name", disk.model.clone()),
                ("bytes", job.image_bytes.load(Ordering::Relaxed).to_string()),
            ];
            if let Some(message) = error {
                fields.push(("error", message));
            }
            let _ = log::append(&path, "write", &fields);
        }
    });
}

fn run(job: &Job, image: &Path, disk: &win::Disk) -> io::Result<()> {
    if !source::is_supported(image) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "unsupported image type"));
    }
    let compressed = source::file_size(image)?;
    let win::WriteGuard { device, locks } = win::open_for_write(disk)?;
    job.begin(Stage::Writing, compressed);
    let mut sink = sink::ImageSink::new(device).with_cancel(job.cancel.clone());
    source::copy_image(image, &mut sink, &job.done).map_err(|e| {
        let read = job.done.load(Ordering::Relaxed);
        io::Error::new(e.kind(), format!("{e} (after reading {read} compressed bytes)"))
    })?;
    let finished = sink.finish()?;
    let (image_len, source_hash) = (finished.image_len, finished.source_hash);
    job.image_bytes.store(image_len, Ordering::Relaxed);
    // Verification only reads, so release the write handle and the volume locks first.
    drop(finished.target);
    drop(locks);

    job.begin(Stage::Verifying, image_len);
    let mut reader = win::open_for_read(disk.number)?;
    if sink::verify_with(&mut reader, image_len, source_hash, &job.done, &job.cancel, &job.skip)? {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "verification failed: the drive does not match the image",
        ))
    }
}

#[cfg(feature = "preview")]
impl Job {
    /// A job in a given stage, without running a write, so the UI can be shown in each state.
    pub fn preview(stage: Stage, fraction: f32, error: Option<&str>, skipped: bool) -> Arc<Self> {
        let job = Self::new();
        let total: u64 = 2_520_776_704;
        job.total.store(total, Ordering::Relaxed);
        job.done.store((fraction as f64 * total as f64) as u64, Ordering::Relaxed);
        if let Ok(mut s) = job.started.lock() {
            *s = Some(Instant::now() - std::time::Duration::from_secs(12));
        }
        if let Ok(mut e) = job.error.lock() {
            *e = error.map(str::to_string);
        }
        job.skip.store(skipped, Ordering::Relaxed);
        job.image_bytes.store(total, Ordering::Relaxed);
        if let Ok(mut w) = job.write_secs.lock() {
            *w = Some(12.0);
        }
        job.set_stage(stage);
        job
    }
}
