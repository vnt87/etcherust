//! Checks on a target drive for a given image, as the original app does (drive-constraints.ts and
//! the drive table): a drive smaller than the image is not offered, and neither is the drive that
//! holds the image.

use std::fs::OpenOptions;
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

use crate::win::Disk;

/// Why a drive cannot take an image (the original's statuses: tooSmall and containsImage).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conflict {
    /// The drive is smaller than the image (for compressed images, than the file).
    TooSmall,
    /// The image is on this drive, so writing the drive would destroy it.
    ContainsImage,
}

impl Conflict {
    /// The text the window and the CLI show for this conflict (the original's strings, en.ts).
    pub fn message(self) -> &'static str {
        match self {
            Conflict::TooSmall => "Too small",
            Conflict::ContainsImage => "Contains the image you chose to flash",
        }
    }
}

/// The conflict, if any, between a drive and an image of `image_size` bytes at `image`.
pub fn conflict(disk: &Disk, image: &Path, image_size: u64) -> Option<Conflict> {
    if image_on_drive(image, disk) {
        return Some(Conflict::ContainsImage);
    }
    if disk.size < image_size {
        return Some(Conflict::TooSmall);
    }
    None
}

/// Whether the image is on one of the drive's volumes (the original's isSourceDrive). Only a path that
/// starts with a drive letter and a colon ("F:\...") names a volume; a relative path such as "img.img"
/// does not, even though its first letter is one.
pub fn image_on_drive(image: &Path, disk: &Disk) -> bool {
    match image.as_os_str().as_encoded_bytes() {
        [letter, b':', ..] if letter.is_ascii_alphabetic() => {
            let c = (*letter as char).to_ascii_uppercase();
            disk.volumes.iter().any(|v| v.to_ascii_uppercase() == c)
        }
        _ => false,
    }
}

/// Whether the drive starts with an MBR or GPT signature. Reads only the first sector; needs
/// administrator rights, as every drive access does.
pub fn drive_has_partition_table(number: u32) -> io::Result<bool> {
    let mut file = OpenOptions::new()
        .read(true)
        .share_mode(3)
        .open(format!(r"\\.\PhysicalDrive{number}"))?;
    let mut sector = [0u8; 512];
    file.read_exact(&mut sector)?;
    Ok(sector[510] == 0x55 && sector[511] == 0xAA)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(size: u64, volumes: Vec<char>) -> Disk {
        Disk {
            number: 4,
            size,
            removable: true,
            holds_system: false,
            volumes,
            model: "stick".into(),
        }
    }

    #[test]
    fn an_image_on_the_drive_is_a_conflict() {
        let d = disk(8_000_000_000, vec!['F']);
        assert_eq!(conflict(&d, Path::new("F:/pi.img"), 1_000), Some(Conflict::ContainsImage));
        assert_eq!(conflict(&d, Path::new("f:\\pi.img"), 1_000), Some(Conflict::ContainsImage));
        assert_eq!(conflict(&d, Path::new("D:/pi.img"), 1_000), None);
    }

    #[test]
    fn a_relative_path_is_not_on_a_drive_letter_just_because_it_starts_with_one() {
        let d = disk(8_000_000_000, vec!['I']);
        assert_eq!(conflict(&d, Path::new("img.img"), 1_000), None);
        assert_eq!(conflict(&d, Path::new("Images/pi.img"), 1_000), None);
        assert!(!image_on_drive(Path::new("\\\\server\\share\\pi.img"), &d));
    }

    #[test]
    fn a_smaller_drive_is_too_small() {
        let d = disk(4_027_580_416, vec!['F']);
        assert_eq!(conflict(&d, Path::new("D:/big.img"), 5_000_000_000), Some(Conflict::TooSmall));
        assert_eq!(conflict(&d, Path::new("D:/small.img"), 4_000_000_000), None);
    }
}
