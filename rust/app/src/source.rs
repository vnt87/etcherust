//! Opens an image file and streams its bytes into a sink, decompressing as needed.
//!
//! Formats follow the original's supported extensions (`lib/shared/supported-formats.ts`): gz, xz,
//! bz2, zip and raw images. dmg is not supported yet (it is a macOS format; out of scope for now).

use std::fs::File;
use std::io::{self, BufReader, Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

/// Counts the bytes read from the underlying file, so the UI can show progress through the
/// compressed source (the uncompressed size is not known up front for every format).
struct CountingReader<'a, R> {
    inner: R,
    count: &'a AtomicU64,
}

impl<R: Read> Read for CountingReader<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.count.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }
}

impl<R: Seek> Seek for CountingReader<'_, R> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        self.inner.seek(pos)
    }
}

/// Streams the image at `path` into `sink`. Compressed formats are decompressed on the way.
/// `read_count` is advanced by every byte read from the file.
pub fn copy_image<W: Write>(path: &Path, sink: &mut W, read_count: &AtomicU64) -> io::Result<()> {
    let ext = extension(path);
    let file = CountingReader { inner: File::open(path)?, count: read_count };
    match ext.as_str() {
        "gz" => {
            let mut d = flate2::read::GzDecoder::new(BufReader::new(file));
            io::copy(&mut d, sink).map(|_| ())
        }
        "bz2" => {
            let mut d = bzip2::read::BzDecoder::new(BufReader::new(file));
            io::copy(&mut d, sink).map(|_| ())
        }
        "xz" => {
            // lzma-rs pushes decompressed bytes into the writer; there is no reader to pull from.
            lzma_rs::xz_decompress(&mut BufReader::new(file), sink)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("xz: {e}")))
        }
        "zip" => copy_first_image_in_zip(file, sink),
        _ => {
            let mut f = file;
            io::copy(&mut f, sink).map(|_| ())
        }
    }
}

/// Copies the first file in the archive that looks like a disk image.
fn copy_first_image_in_zip<W: Write, R: Read + Seek>(file: R, sink: &mut W) -> io::Result<()> {
    let mut archive = zip::ZipArchive::new(BufReader::new(file))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("zip: {e}")))?;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("zip: {e}")))?;
        if entry.is_dir() || matches!(entry.name(), Ok(n) if n.starts_with("__MACOSX")) {
            continue;
        }
        return io::copy(&mut entry, sink).map(|_| ());
    }
    Err(io::Error::new(io::ErrorKind::InvalidData, "zip: no file in the archive"))
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Whether the extension is one this app can read (the supported list, minus dmg).
pub fn is_supported(path: &Path) -> bool {
    matches!(
        extension(path).as_str(),
        "bin" | "bz2" | "dsk" | "etch" | "gz" | "hddimg" | "img" | "iso" | "raw" | "rpi-sdimg" | "sdcard"
            | "vhd" | "wic" | "xz" | "zip"
    )
}

/// The size of the file on disk (the compressed size for compressed images).
pub fn file_size(path: &Path) -> io::Result<u64> {
    Ok(std::fs::metadata(path)?.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sink::{verify, ImageSink};
    use std::io::Cursor;

    fn temp_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("etcher-win-test-{name}"));
        std::fs::write(&p, bytes).unwrap();
        p
    }

    fn round_trip(path: &Path, expected: &[u8]) {
        let counter = AtomicU64::new(0);
        let mut sink = ImageSink::new(Cursor::new(Vec::new()));
        copy_image(path, &mut sink, &counter).unwrap();
        let done = sink.finish().unwrap();
        assert_eq!(done.image_len, expected.len() as u64);
        assert!(counter.load(Ordering::Relaxed) > 0);
        let mut t = done.target;
        assert!(verify(&mut t, done.image_len, done.source_hash, &AtomicU64::new(0)).unwrap());
        assert_eq!(&t.into_inner()[..expected.len()], expected);
    }

    #[test]
    fn raw_image_round_trips() {
        let data: Vec<u8> = (0..70_000u32).map(|i| (i % 253) as u8).collect();
        let p = temp_file("raw.img", &data);
        round_trip(&p, &data);
    }

    #[test]
    fn gzip_image_round_trips() {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        let data: Vec<u8> = (0..50_000u32).map(|i| (i % 7) as u8).collect();
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&data).unwrap();
        let p = temp_file("gz.img.gz", &enc.finish().unwrap());
        round_trip(&p, &data);
    }

    #[test]
    fn bzip2_image_round_trips() {
        use bzip2::write::BzEncoder;
        let data: Vec<u8> = (0..50_000u32).map(|i| (i % 11) as u8).collect();
        let mut enc = BzEncoder::new(Vec::new(), bzip2::Compression::default());
        enc.write_all(&data).unwrap();
        let p = temp_file("bz.img.bz2", &enc.finish().unwrap());
        round_trip(&p, &data);
    }

    #[test]
    fn unsupported_extension_is_rejected() {
        assert!(!is_supported(Path::new("disk.dmg")));
        assert!(is_supported(Path::new("disk.IMG.XZ")));
    }
}
