//! The write job. It runs in a worker thread and reports through shared counters, which the UI polls.
//!
//! Stages: writing (progress is the compressed bytes read, out of the file size), then verifying
//! (progress is the image bytes read back, out of the image length).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::{sink, source, win};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Idle,
    Writing,
    Verifying,
    Done,
    Failed,
}

#[derive(Default)]
pub struct Job {
    stage: AtomicU8,
    pub done: AtomicU64,
    pub total: AtomicU64,
    error: Mutex<Option<String>>,
    /// When the writing stage started, for speed and ETA.
    started: Mutex<Option<Instant>>,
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
        self.set_stage(stage);
    }
}

/// Starts writing `image` to `disk` and verifying it, on a worker thread.
pub fn start(job: Arc<Job>, image: PathBuf, disk: win::Disk) {
    std::thread::spawn(move || {
        let outcome = run(&job, &image, &disk);
        match outcome {
            Ok(()) => job.set_stage(Stage::Done),
            Err(e) => {
                if let Ok(mut slot) = job.error.lock() {
                    *slot = Some(e.to_string());
                }
                job.set_stage(Stage::Failed);
            }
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
    let mut sink = sink::ImageSink::new(device);
    source::copy_image(image, &mut sink, &job.done).map_err(|e| {
        let read = job.done.load(Ordering::Relaxed);
        io::Error::new(e.kind(), format!("{e} (after reading {read} compressed bytes)"))
    })?;
    let finished = sink.finish()?;
    let (image_len, source_hash) = (finished.image_len, finished.source_hash);
    // Verification only reads, so release the write handle and the volume locks first.
    drop(finished.target);
    drop(locks);

    job.begin(Stage::Verifying, image_len);
    let mut reader = win::open_for_read(disk.number)?;
    if sink::verify(&mut reader, image_len, source_hash, &job.done)? {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "verification failed: the drive does not match the image",
        ))
    }
}
