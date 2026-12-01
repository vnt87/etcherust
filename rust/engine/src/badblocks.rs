//! The bad-block and fake-capacity check (Rufus's "check device for bad blocks", FEATURES.md).
//!
//! The check writes a pattern to every block of the drive, then reads every block back and compares
//! it with what was written. Each block starts with its own number, so a fake drive is found by the
//! block that reads back holding another block's number: the drive stored the write somewhere else
//! and wrapped round. The gap between the two numbers is the drive's real capacity.
//!
//! Like a write, the check destroys the drive's data, and the same volume locks are taken.

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::log;
use crate::sink::{self, AlignedBuf, CHUNK};
use crate::win;

/// Bytes per tested block. A multiple of the sector size of every drive we meet (512 or 4096).
pub const BLOCK: usize = 4096;
const BLOCKS_PER_CHUNK: usize = CHUNK / BLOCK;
/// Bad ranges kept in the report. The count is always exact; only the list is capped.
const MAX_RANGES: usize = 64;
/// Chunk writes that fail in a row before the check gives up on the drive.
const MAX_CONSECUTIVE_WRITE_FAILURES: u32 = 16;

/// What the check found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// Bytes tested: the drive size, rounded down to whole blocks (or the limit, if one was set).
    pub tested_bytes: u64,
    pub blocks: u64,
    /// Blocks that did not read back as written, including blocks that were read as another block.
    pub bad_blocks: u64,
    /// Bad blocks whose read failed outright.
    pub read_errors: u64,
    /// Chunks whose write failed (their blocks are then checked by the read).
    pub write_errors: u64,
    /// Runs of bad blocks as (byte offset, byte length); the first `MAX_RANGES` runs.
    pub bad_ranges: Vec<(u64, u64)>,
    /// Set when blocks read back holding other blocks' data: the capacity the drive really has, in bytes.
    pub fake_capacity_bytes: Option<u64>,
}

impl Report {
    /// True when every block read back as written and the drive has the capacity it reports.
    pub fn passed(&self) -> bool {
        self.bad_blocks == 0 && self.fake_capacity_bytes.is_none()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckStage {
    Idle,
    Writing,
    Reading,
    Done,
    Failed,
    Cancelled,
}

/// A running check. It reports through shared counters, like the write job.
#[derive(Default)]
pub struct Job {
    stage: AtomicU8,
    done: AtomicU64,
    total: AtomicU64,
    /// Set by the user's Cancel. The check stops at the next chunk, and the drive is left partly written.
    pub cancel: Arc<AtomicBool>,
    error: Mutex<Option<String>>,
    report: Mutex<Option<Report>>,
    started: Mutex<Option<Instant>>,
}

impl Job {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn stage(&self) -> CheckStage {
        match self.stage.load(Ordering::Relaxed) {
            1 => CheckStage::Writing,
            2 => CheckStage::Reading,
            3 => CheckStage::Done,
            4 => CheckStage::Failed,
            5 => CheckStage::Cancelled,
            _ => CheckStage::Idle,
        }
    }

    /// Progress over both passes, 0.0 to 1.0.
    pub fn fraction(&self) -> f32 {
        let total = self.total.load(Ordering::Relaxed);
        if total == 0 {
            return 0.0;
        }
        (self.done.load(Ordering::Relaxed) as f64 / total as f64).min(1.0) as f32
    }

    /// Megabytes per second over both passes so far (MB = 10^6 bytes).
    pub fn speed_mb_s(&self) -> Option<f64> {
        let elapsed = self.started.lock().ok()?.as_ref()?.elapsed().as_secs_f64();
        let done = self.done.load(Ordering::Relaxed);
        if elapsed < 0.5 || done == 0 {
            return None;
        }
        Some(done as f64 / 1_000_000.0 / elapsed)
    }

    pub fn report(&self) -> Option<Report> {
        self.report.lock().ok()?.clone()
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().ok()?.clone()
    }

    fn set_stage(&self, stage: CheckStage) {
        let value = match stage {
            CheckStage::Idle => 0,
            CheckStage::Writing => 1,
            CheckStage::Reading => 2,
            CheckStage::Done => 3,
            CheckStage::Failed => 4,
            CheckStage::Cancelled => 5,
        };
        self.stage.store(value, Ordering::Relaxed);
    }

    fn begin(&self, stage: CheckStage, total: u64) {
        self.done.store(0, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
        if let Ok(mut started) = self.started.lock() {
            *started = Some(Instant::now());
        }
        self.set_stage(stage);
    }

    fn add_done(&self, bytes: u64) {
        self.done.fetch_add(bytes, Ordering::Relaxed);
    }
}

/// Checks the drive in the background. `limit_bytes` tests only the first part of the drive; a
/// limited check cannot find fake capacity beyond that limit. When `log` is given, the finished check
/// is appended to that activity log.
pub fn start(job: Arc<Job>, disk: win::Disk, limit_bytes: Option<u64>, log: Option<std::path::PathBuf>) {
    std::thread::spawn(move || {
        let mut fields = vec![("disk", disk.number.to_string()), ("name", disk.model.clone())];
        let result = match run(&job, &disk, limit_bytes) {
            Ok(report) => {
                let result = if report.passed() { "passed" } else { "failed" };
                fields.push(("tested_bytes", report.tested_bytes.to_string()));
                fields.push(("bad_blocks", report.bad_blocks.to_string()));
                if let Some(real) = report.fake_capacity_bytes {
                    fields.push(("fake_capacity_bytes", real.to_string()));
                }
                if let Ok(mut slot) = job.report.lock() {
                    *slot = Some(report);
                }
                job.set_stage(CheckStage::Done);
                result
            }
            Err(_) if job.cancel.load(Ordering::Relaxed) => {
                job.set_stage(CheckStage::Cancelled);
                "cancelled"
            }
            Err(e) => {
                let message = e.to_string();
                fields.push(("error", message.clone()));
                if let Ok(mut slot) = job.error.lock() {
                    *slot = Some(message);
                }
                job.set_stage(CheckStage::Failed);
                "error"
            }
        };
        if let Some(path) = log {
            fields.insert(0, ("result", result.to_string()));
            let _ = log::append(&path, "badblocks", &fields);
        }
    });
}

fn run(job: &Job, disk: &win::Disk, limit_bytes: Option<u64>) -> io::Result<Report> {
    let bytes = limit_bytes.map_or(disk.size, |limit| disk.size.min(limit));
    let blocks = bytes / BLOCK as u64;
    if blocks == 0 {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "the drive is too small to check"));
    }
    let win::WriteGuard { mut device, locks: _locks } = win::open_for_write(disk)?;
    run_on(&mut device, blocks, job)
}

/// The two passes, on any device: write every block, then read every block back.
pub fn run_on<D: Read + Write + Seek>(device: &mut D, blocks: u64, job: &Job) -> io::Result<Report> {
    let mut buf = AlignedBuf::new(CHUNK);

    job.begin(CheckStage::Writing, blocks * BLOCK as u64);
    let mut write_errors = 0u64;
    let mut failures = 0u32;
    let mut first = 0u64;
    while first < blocks {
        if job.cancel.load(Ordering::Relaxed) {
            return Err(cancelled());
        }
        let n = chunk_blocks(blocks, first);
        let len = n * BLOCK;
        for (i, block) in buf.as_mut_slice()[..len].chunks_mut(BLOCK).enumerate() {
            fill_block(first + i as u64, block);
        }
        let result = device
            .seek(SeekFrom::Start(first * BLOCK as u64))
            .and_then(|_| device.write_all(&buf.as_slice()[..len]));
        match result {
            Ok(()) => failures = 0,
            Err(e) => {
                // A failed chunk is not fatal: the read pass finds what did not get written. A drive
                // that refuses every write is not worth finishing, though.
                write_errors += 1;
                failures += 1;
                if failures >= MAX_CONSECUTIVE_WRITE_FAILURES {
                    return Err(io::Error::new(
                        e.kind(),
                        format!("the drive stopped accepting writes at block {first}: {e}"),
                    ));
                }
            }
        }
        first += n as u64;
        job.add_done(len as u64);
    }
    device.flush()?;

    job.begin(CheckStage::Reading, blocks * BLOCK as u64);
    let mut tally = Tally::new(blocks, write_errors);
    let mut expected = [0u8; BLOCK];
    let mut single = AlignedBuf::new(BLOCK);
    let mut first = 0u64;
    while first < blocks {
        if job.cancel.load(Ordering::Relaxed) {
            return Err(cancelled());
        }
        let n = chunk_blocks(blocks, first);
        let len = n * BLOCK;
        device.seek(SeekFrom::Start(first * BLOCK as u64))?;
        let whole = device.read_exact(&mut buf.as_mut_slice()[..len]).is_ok();
        for i in 0..n {
            let index = first + i as u64;
            if whole {
                tally.check(index, &buf.as_slice()[i * BLOCK..(i + 1) * BLOCK], &mut expected);
            } else {
                // The chunk read failed, so read its blocks one at a time to find the bad ones.
                device.seek(SeekFrom::Start(index * BLOCK as u64))?;
                match device.read_exact(single.as_mut_slice()) {
                    Ok(()) => tally.check(index, single.as_slice(), &mut expected),
                    Err(_) => tally.bad(index, true),
                }
            }
        }
        first += n as u64;
        job.add_done(len as u64);
    }
    Ok(tally.into_report())
}

fn cancelled() -> io::Error {
    io::Error::other(sink::CANCELLED)
}

fn chunk_blocks(blocks: u64, first: u64) -> usize {
    (blocks - first).min(BLOCKS_PER_CHUNK as u64) as usize
}

/// Fills one block: its number (8 bytes, little-endian), then a pseudo-random run derived from that
/// number, so every block holds different data and no block can pass for another.
fn fill_block(index: u64, block: &mut [u8]) {
    block[..8].copy_from_slice(&index.to_le_bytes());
    let mut x = index.wrapping_add(0x9E37_79B9_7F4A_7C15) | 1; // xorshift never leaves zero
    for word in block[8..].chunks_mut(8) {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        word.copy_from_slice(&x.to_le_bytes()[..word.len()]);
    }
}

fn read_stamp(block: &[u8]) -> u64 {
    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&block[..8]);
    u64::from_le_bytes(bytes)
}

struct Tally {
    report: Report,
    /// The smallest distance (in blocks) between a block and the block whose data it holds.
    /// A wrapping drive of capacity C gives C, since some block is always overwritten by one C blocks later.
    alias_distance: Option<u64>,
}

impl Tally {
    fn new(blocks: u64, write_errors: u64) -> Self {
        Self {
            report: Report {
                tested_bytes: blocks * BLOCK as u64,
                blocks,
                write_errors,
                ..Report::default()
            },
            alias_distance: None,
        }
    }

    /// Compares one block read back with the pattern for its number. A block holding another block's
    /// pattern is a sign of a fake drive.
    fn check(&mut self, index: u64, block: &[u8], expected: &mut [u8; BLOCK]) {
        fill_block(index, expected);
        if &expected[..] == block {
            return;
        }
        let stamp = read_stamp(block);
        if stamp != index {
            fill_block(stamp, expected);
            if &expected[..] == block {
                let distance = stamp.abs_diff(index);
                self.alias_distance = Some(self.alias_distance.map_or(distance, |d| d.min(distance)));
            }
        }
        self.bad(index, false);
    }

    fn bad(&mut self, index: u64, read_error: bool) {
        let start = index * BLOCK as u64;
        self.report.bad_blocks += 1;
        if read_error {
            self.report.read_errors += 1;
        }
        let ranges = &mut self.report.bad_ranges;
        let extends = matches!(ranges.last(), Some(&(s, l)) if s + l == start);
        if extends {
            if let Some(last) = ranges.last_mut() {
                last.1 += BLOCK as u64;
            }
        } else if ranges.len() < MAX_RANGES {
            ranges.push((start, BLOCK as u64));
        }
    }

    fn into_report(mut self) -> Report {
        self.report.fake_capacity_bytes = self.alias_distance.map(|d| d * BLOCK as u64);
        self.report
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A simulated drive of `capacity_blocks`. Offsets past the capacity wrap round, as a fake
    /// drive's do. Writes to block `stuck` are lost, as a bad block loses them.
    struct Sim {
        data: Vec<u8>,
        pos: u64,
        stuck: Option<u64>,
    }

    impl Sim {
        fn new(capacity_blocks: u64, stuck: Option<u64>) -> Self {
            Self { data: vec![0; capacity_blocks as usize * BLOCK], pos: 0, stuck }
        }
    }

    impl Write for Sim {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            for &b in bytes {
                let off = (self.pos % self.data.len() as u64) as usize;
                let lost = self.stuck.is_some_and(|s| off / BLOCK == s as usize);
                if !lost {
                    self.data[off] = b;
                }
                self.pos += 1;
            }
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Read for Sim {
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            for slot in out.iter_mut() {
                *slot = self.data[(self.pos % self.data.len() as u64) as usize];
                self.pos += 1;
            }
            Ok(out.len())
        }
    }

    impl Seek for Sim {
        fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
            match from {
                SeekFrom::Start(p) => {
                    self.pos = p;
                    Ok(p)
                }
                _ => Err(io::Error::other("only SeekFrom::Start is simulated")),
            }
        }
    }

    #[test]
    fn an_honest_drive_passes() {
        let mut drive = Sim::new(16, None);
        let report = run_on(&mut drive, 16, &Job::default()).expect("check");
        assert!(report.passed(), "{report:?}");
        assert_eq!(report.blocks, 16);
        assert_eq!(report.tested_bytes, 16 * BLOCK as u64);
    }

    #[test]
    fn a_lost_block_is_reported_as_one_bad_range() {
        let mut drive = Sim::new(16, Some(5));
        let report = run_on(&mut drive, 16, &Job::default()).expect("check");
        assert_eq!(report.bad_blocks, 1);
        assert_eq!(report.bad_ranges, vec![(5 * BLOCK as u64, BLOCK as u64)]);
        assert_eq!(report.fake_capacity_bytes, None);
        assert!(!report.passed());
    }

    #[test]
    fn a_drive_that_wraps_early_is_fake_and_its_real_size_is_found() {
        // Reports 16 blocks, really holds 8: the second half overwrites the first.
        let mut drive = Sim::new(8, None);
        let report = run_on(&mut drive, 16, &Job::default()).expect("check");
        assert_eq!(report.fake_capacity_bytes, Some(8 * BLOCK as u64));
        assert_eq!(report.bad_blocks, 8);
        assert!(!report.passed());
    }

    #[test]
    fn the_real_size_is_found_when_the_drive_wraps_more_than_once() {
        // 20 blocks tested on an 8-block drive: the first blocks now hold blocks 16..19, a distance of
        // 16, but blocks 4..7 hold 12..15, a distance of 8. The smallest distance is the capacity.
        let mut drive = Sim::new(8, None);
        let report = run_on(&mut drive, 20, &Job::default()).expect("check");
        assert_eq!(report.fake_capacity_bytes, Some(8 * BLOCK as u64));
    }

    #[test]
    fn the_pattern_differs_between_blocks() {
        let mut a = [0u8; BLOCK];
        let mut b = [0u8; BLOCK];
        fill_block(1, &mut a);
        fill_block(2, &mut b);
        assert_ne!(a, b);
        assert_eq!(read_stamp(&a), 1);
    }
}
