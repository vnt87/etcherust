//! Checks on an image file before it is written, as the original app does (source-selector.tsx), and
//! the image's checksums. Compressed images are read through their decoder, so the checks see the
//! image as it will be written.

use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::AtomicU64;

use md5::Md5;
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};

use crate::source;

/// What the checks found in an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Probe {
    /// The file's size on disk (the compressed size for compressed images).
    pub file_size: u64,
    /// The image starts with an MBR signature (0x55 0xAA at byte 510). GPT images have one too.
    pub has_partition_table: bool,
    /// The file name looks like a Windows image (the original's rule, see `looks_like_windows_image`).
    pub looks_like_windows: bool,
}

/// Bytes read from the start of the image for the checks: the MBR is in the first 512.
const HEAD_BYTES: usize = 1024;

/// The original's rule: the file name contains windows, win7, win8, win10 or winxp (any case).
pub fn looks_like_windows_image(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_lowercase();
    ["windows", "win7", "win8", "win10", "winxp"].iter().any(|w| name.contains(w))
}

/// Captures the first `HEAD_BYTES` of the decoded image, then stops the read.
struct Head {
    bytes: Vec<u8>,
}

impl Write for Head {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let room = HEAD_BYTES - self.bytes.len();
        self.bytes.extend_from_slice(&data[..room.min(data.len())]);
        if self.bytes.len() >= HEAD_BYTES {
            return Err(io::Error::other("enough"));
        }
        Ok(data.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Runs the checks on an image file. The image is read only as far as the first sector.
pub fn probe(path: &Path) -> io::Result<Probe> {
    let file_size = source::file_size(path)?;
    let mut head = Head { bytes: Vec::with_capacity(HEAD_BYTES) };
    // The copy stops on purpose once the head is full; that error is expected.
    let _ = source::copy_image(path, &mut head, &AtomicU64::new(0));
    if head.bytes.len() < 512 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "the image is too short to read"));
    }
    Ok(Probe {
        file_size,
        has_partition_table: head.bytes[510] == 0x55 && head.bytes[511] == 0xAA,
        looks_like_windows: looks_like_windows_image(path),
    })
}

/// The checksums of an image file, as lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digests {
    pub md5: String,
    pub sha1: String,
    pub sha256: String,
    pub sha512: String,
}

/// Reads the file once and computes all four digests.
pub fn digests(path: &Path) -> io::Result<Digests> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let (mut md5, mut sha1, mut sha256, mut sha512) = (Md5::new(), Sha1::new(), Sha256::new(), Sha512::new());
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        md5.update(&buf[..n]);
        sha1.update(&buf[..n]);
        sha256.update(&buf[..n]);
        sha512.update(&buf[..n]);
    }
    Ok(Digests {
        md5: format!("{:x}", md5.finalize()),
        sha1: format!("{:x}", sha1.finalize()),
        sha256: format!("{:x}", sha256.finalize()),
        sha512: format!("{:x}", sha512.finalize()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_file(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("etcher-probe-{}-{name}", std::process::id()));
        std::fs::write(&path, bytes).expect("write the test file");
        path
    }

    #[test]
    fn windows_names_are_found_in_any_case() {
        assert!(looks_like_windows_image(Path::new("C:/x/Win10_22H2.iso")));
        assert!(looks_like_windows_image(Path::new("windows-11.img")));
        assert!(!looks_like_windows_image(Path::new("raspios-bookworm.img")));
    }

    #[test]
    fn an_mbr_signature_means_a_partition_table() {
        let mut with = vec![0u8; 4096];
        with[510] = 0x55;
        with[511] = 0xAA;
        let p = temp_file("mbr.img", &with);
        let probe_result = probe(&p).expect("probe");
        std::fs::remove_file(&p).ok();
        assert!(probe_result.has_partition_table);
        assert_eq!(probe_result.file_size, 4096);

        let p = temp_file("none.img", &vec![0u8; 4096]);
        let probe_result = probe(&p).expect("probe");
        std::fs::remove_file(&p).ok();
        assert!(!probe_result.has_partition_table);
    }

    #[test]
    fn the_digests_match_the_known_values_for_abc() {
        let p = temp_file("abc.bin", b"abc");
        let d = digests(&p).expect("digests");
        std::fs::remove_file(&p).ok();
        assert_eq!(d.md5, "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(d.sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(d.sha256, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(d.sha512.starts_with("ddaf35a193617aba"));
    }
}
