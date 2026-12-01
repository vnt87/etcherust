//! The write and verify engine.
//!
//! The image is pushed into an `ImageSink` (a `Write`), so decompressors can feed it directly. The
//! sink hashes the bytes it writes and pads the last block to the sector size. `verify` reads the
//! target back and compares the hash of the image length only, so padding is not counted.
//!
//! Raw Windows devices need sector-aligned buffers and sizes when opened unbuffered; `AlignedBuf`
//! provides them. Files work the same way, so the engine is tested against a file first.

use std::io::{self, Read, Seek, SeekFrom, Write};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use xxhash_rust::xxh64::Xxh64;

/// The message of the error that a cancelled write or verify returns.
pub const CANCELLED: &str = "cancelled";

fn cancelled() -> io::Error {
    io::Error::other(CANCELLED)
}

/// Alignment and padding unit. 4096 covers 512-byte and 4 KiB sector devices.
pub const ALIGN: usize = 4096;
/// Bytes per write to the target.
pub const CHUNK: usize = 4 * 1024 * 1024;

/// A heap buffer whose data starts on an `ALIGN` boundary.
pub struct AlignedBuf {
    raw: Vec<u8>,
    start: usize,
    len: usize,
}

impl AlignedBuf {
    pub fn new(len: usize) -> Self {
        assert_eq!(len % ALIGN, 0, "aligned buffer length must be a multiple of ALIGN");
        let raw = vec![0u8; len + ALIGN];
        let addr = raw.as_ptr() as usize;
        let start = (ALIGN - addr % ALIGN) % ALIGN;
        Self { raw, start, len }
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.raw[self.start..self.start + self.len]
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.raw[self.start..self.start + self.len]
    }
}

/// Receives the image bytes, writes them to the target and hashes them.
pub struct ImageSink<T: Write> {
    target: T,
    buf: AlignedBuf,
    filled: usize,
    hasher: Xxh64,
    /// Bytes of image data received (not counting padding).
    image_len: u64,
    /// Bytes written to the target so far (including padding).
    written: u64,
    /// Set by the user to stop the write; the next `write` call fails.
    cancel: Arc<AtomicBool>,
}

impl<T: Write> ImageSink<T> {
    pub fn new(target: T) -> Self {
        Self {
            target,
            buf: AlignedBuf::new(CHUNK),
            filled: 0,
            hasher: Xxh64::new(0),
            image_len: 0,
            written: 0,
            cancel: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Makes the sink stop with a cancelled error once `flag` is set.
    pub fn with_cancel(mut self, flag: Arc<AtomicBool>) -> Self {
        self.cancel = flag;
        self
    }

    /// Writes the buffered bytes and pads the final block with zeros to the sector size.
    pub fn finish(mut self) -> io::Result<FinishedWrite<T>> {
        if self.filled > 0 {
            let padded = self.filled.div_ceil(ALIGN) * ALIGN;
            self.buf.as_mut_slice()[self.filled..padded].fill(0);
            self.target.write_all(&self.buf.as_slice()[..padded])?;
            self.written += padded as u64;
            self.filled = 0;
        }
        self.target.flush()?;
        Ok(FinishedWrite {
            target: self.target,
            image_len: self.image_len,
            written: self.written,
            source_hash: self.hasher.digest(),
        })
    }
}

impl<T: Write> Write for ImageSink<T> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let mut rest = data;
        while !rest.is_empty() {
            if self.cancel.load(Ordering::Relaxed) {
                return Err(cancelled());
            }
            let room = CHUNK - self.filled;
            let n = room.min(rest.len());
            self.buf.as_mut_slice()[self.filled..self.filled + n].copy_from_slice(&rest[..n]);
            self.hasher.update(&rest[..n]);
            self.filled += n;
            self.image_len += n as u64;
            rest = &rest[n..];
            if self.filled == CHUNK {
                self.target.write_all(self.buf.as_slice())?;
                self.written += CHUNK as u64;
                self.filled = 0;
            }
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.target.flush()
    }
}

/// The result of writing: what the target now holds, and the hash of the image as it was written.
pub struct FinishedWrite<T> {
    pub target: T,
    pub image_len: u64,
    pub written: u64,
    pub source_hash: u64,
}

/// Reads `image_len` bytes from the start of the target and compares their hash with the
/// image's hash. `progress` is advanced by the image bytes checked so far. The app verifies with
/// `verify_with`; this plain form is what the tests use.
#[cfg_attr(not(test), allow(dead_code))]
pub fn verify<T: Read + Seek>(
    target: &mut T,
    image_len: u64,
    expected: u64,
    progress: &AtomicU64,
) -> io::Result<bool> {
    static NEVER: AtomicBool = AtomicBool::new(false);
    verify_with(target, image_len, expected, progress, &NEVER, &NEVER)
}

/// `verify`, with two controls: `cancel` makes it fail with a cancelled error, and `skip` makes
/// it stop early and report a match (the original's "Skip" on the Validating step).
pub fn verify_with<T: Read + Seek>(
    target: &mut T,
    image_len: u64,
    expected: u64,
    progress: &AtomicU64,
    cancel: &AtomicBool,
    skip: &AtomicBool,
) -> io::Result<bool> {
    target.seek(SeekFrom::Start(0))?;
    let mut buf = AlignedBuf::new(CHUNK);
    let mut hasher = Xxh64::new(0);
    let mut remaining = image_len;
    while remaining > 0 {
        if cancel.load(Ordering::Relaxed) {
            return Err(cancelled());
        }
        if skip.load(Ordering::Relaxed) {
            return Ok(true);
        }
        let want = remaining.min(CHUNK as u64) as usize;
        // Read whole aligned blocks, then hash only the image bytes.
        let block = want.div_ceil(ALIGN) * ALIGN;
        let mut got = 0;
        while got < block {
            let n = target.read(&mut buf.as_mut_slice()[got..block])?;
            if n == 0 {
                return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "target ended during verify"));
            }
            got += n;
        }
        hasher.update(&buf.as_slice()[..want]);
        remaining -= want as u64;
        progress.fetch_add(want as u64, Ordering::Relaxed);
    }
    Ok(hasher.digest() == expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn pattern(len: usize) -> Vec<u8> {
        (0..len).map(|i| (i.wrapping_mul(31) % 251) as u8).collect()
    }

    #[test]
    fn aligned_buffer_is_aligned() {
        let mut b = AlignedBuf::new(CHUNK);
        assert_eq!(b.as_mut_slice().as_ptr() as usize % ALIGN, 0);
    }

    #[test]
    fn write_then_verify_round_trips_an_odd_sized_image() {
        let image = pattern(CHUNK + 12345);
        let mut sink = ImageSink::new(Cursor::new(Vec::new()));
        sink.write_all(&image).unwrap();
        let done = sink.finish().unwrap();
        assert_eq!(done.image_len, image.len() as u64);
        assert_eq!(done.written % ALIGN as u64, 0);
        let mut target = done.target;
        assert!(verify(&mut target, done.image_len, done.source_hash, &std::sync::atomic::AtomicU64::new(0)).unwrap());
    }

    #[test]
    fn verify_catches_a_changed_byte() {
        let image = pattern(10_000);
        let mut sink = ImageSink::new(Cursor::new(Vec::new()));
        sink.write_all(&image).unwrap();
        let done = sink.finish().unwrap();
        let mut bytes = done.target.into_inner();
        bytes[5000] ^= 0xff;
        let mut target = Cursor::new(bytes);
        assert!(!verify(&mut target, done.image_len, done.source_hash, &std::sync::atomic::AtomicU64::new(0)).unwrap());
    }

    #[test]
    fn padding_is_zero_and_not_hashed() {
        let image = pattern(100);
        let mut sink = ImageSink::new(Cursor::new(Vec::new()));
        sink.write_all(&image).unwrap();
        let done = sink.finish().unwrap();
        let bytes = done.target.into_inner();
        assert_eq!(bytes.len(), ALIGN);
        assert!(bytes[100..].iter().all(|&b| b == 0));
    }

    #[test]
    fn a_cancelled_write_stops_with_the_cancelled_error() {
        let cancel = Arc::new(AtomicBool::new(true));
        let mut sink = ImageSink::new(Cursor::new(Vec::new())).with_cancel(cancel);
        let err = sink.write_all(&pattern(CHUNK * 2)).unwrap_err();
        assert_eq!(err.to_string(), CANCELLED);
    }

    #[test]
    fn a_cancelled_verify_stops_with_the_cancelled_error() {
        let image = pattern(10_000);
        let mut sink = ImageSink::new(Cursor::new(Vec::new()));
        sink.write_all(&image).unwrap();
        let done = sink.finish().unwrap();
        let mut target = done.target;
        let cancel = AtomicBool::new(true);
        let skip = AtomicBool::new(false);
        let err = verify_with(&mut target, done.image_len, done.source_hash, &AtomicU64::new(0), &cancel, &skip).unwrap_err();
        assert_eq!(err.to_string(), CANCELLED);
    }

    #[test]
    fn a_skipped_verify_reports_a_match_without_reading() {
        let image = pattern(10_000);
        let mut sink = ImageSink::new(Cursor::new(Vec::new()));
        sink.write_all(&image).unwrap();
        let done = sink.finish().unwrap();
        let mut bytes = done.target.into_inner();
        bytes[5000] ^= 0xff;
        let mut target = Cursor::new(bytes);
        let cancel = AtomicBool::new(false);
        let skip = AtomicBool::new(true);
        let progress = AtomicU64::new(0);
        assert!(verify_with(&mut target, done.image_len, done.source_hash, &progress, &cancel, &skip).unwrap());
        assert_eq!(progress.load(Ordering::Relaxed), 0);
    }
}
