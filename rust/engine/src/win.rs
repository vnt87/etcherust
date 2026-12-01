//! Windows drive access: listing disks, locking volumes, and opening a physical drive for writing.
//!
//! Safety defaults (ADR-015, the Phase 3 plan):
//! - A disk that holds the system drive is listed but never offered as a target.
//! - Only removable disks are offered by default (USB sticks and SD cards).
//! - Writing locks and dismounts every volume on the disk first; a volume that another program has
//!   open makes the lock fail, and nothing is written.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W,
    SP_DEVINFO_DATA, SPDRP_DEVICEDESC, SPDRP_FRIENDLYNAME, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
    SetupDiGetDeviceRegistryPropertyW,
};
use windows_sys::Win32::Foundation::{HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetLogicalDrives, FILE_FLAG_NO_BUFFERING, FILE_FLAG_WRITE_THROUGH,
};
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::System::Ioctl::{
    FSCTL_DISMOUNT_VOLUME, FSCTL_LOCK_VOLUME, GET_LENGTH_INFORMATION, IOCTL_DISK_GET_LENGTH_INFO,
    GUID_DEVINTERFACE_DISK, IOCTL_STORAGE_GET_DEVICE_NUMBER, STORAGE_DEVICE_NUMBER,
};

/// GetDriveTypeW results (Win32 values): removable and fixed drives.
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

/// A physical disk, as the app shows it.
#[derive(Debug, Clone)]
pub struct Disk {
    pub number: u32,
    /// Length in bytes, or 0 if it could not be read (needs administrator rights).
    pub size: u64,
    /// True when every volume on the disk is removable.
    pub removable: bool,
    /// True when the system drive is on this disk. Never a target.
    pub holds_system: bool,
    /// Drive letters of the volumes on this disk.
    pub volumes: Vec<char>,
    /// The product name Windows reports for the drive, or empty if it could not be read.
    pub model: String,
}

impl Disk {
    /// Offered as a write target: removable, and not the system disk.
    pub fn is_target(&self) -> bool {
        self.removable && !self.holds_system
    }
}

/// Lists the disks that have volumes, grouped from the drive letters. Needs no administrator
/// rights for the list itself.
/// The name Windows shows for each disk (its device description), keyed by disk number. This is the
/// name the original app shows (drivelist reads it with SetupAPI, the same way).
fn friendly_names() -> HashMap<u32, String> {
    let mut names = HashMap::new();
    // SAFETY: every pointer passed is to a live local of the size stated in its cbSize, and the device
    // info set is destroyed before returning.
    unsafe {
        let set = SetupDiGetClassDevsW(
            &GUID_DEVINTERFACE_DISK,
            std::ptr::null(),
            std::ptr::null_mut(),
            DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
        );
        if set == INVALID_HANDLE_VALUE as isize {
            return names;
        }
        let mut index = 0u32;
        loop {
            let mut iface: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            iface.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, std::ptr::null(), &GUID_DEVINTERFACE_DISK, index, &mut iface) == 0 {
                break;
            }
            index += 1;
            // The first call only reports the size of the detail buffer.
            let mut required = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &iface, std::ptr::null_mut(), 0, &mut required, std::ptr::null_mut());
            if required == 0 {
                continue;
            }
            // u32 storage keeps the buffer 4-byte aligned, as the detail struct needs.
            let mut detail_buf = vec![0u32; (required as usize).div_ceil(4)];
            let detail = detail_buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            let mut devinfo: SP_DEVINFO_DATA = std::mem::zeroed();
            devinfo.cbSize = std::mem::size_of::<SP_DEVINFO_DATA>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &iface, detail, required, std::ptr::null_mut(), &mut devinfo) == 0 {
                continue;
            }
            // The device path starts after cbSize (4 bytes) and is NUL-terminated.
            let bytes = std::slice::from_raw_parts(detail_buf.as_ptr() as *const u16, required as usize / 2);
            let path_units: Vec<u16> = bytes[2..].iter().copied().take_while(|&c| c != 0).collect();
            let path = OsString::from_wide(&path_units);

            let description = registry_string(set, &devinfo, SPDRP_FRIENDLYNAME)
                .or_else(|| registry_string(set, &devinfo, SPDRP_DEVICEDESC));
            let number = OpenOptions::new()
                .access_mode(0)
                .share_mode(3)
                .open(&path)
                .ok()
                .and_then(|f| disk_number(&f).ok());
            if let (Some(number), Some(description)) = (number, description) {
                names.insert(number, description);
            }
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    names
}

/// A device registry string (REG_SZ), or None.
///
/// # Safety
/// `set` and `devinfo` must come from a live device info set, as `friendly_names` has them.
unsafe fn registry_string(
    set: windows_sys::Win32::Devices::DeviceAndDriverInstallation::HDEVINFO,
    devinfo: &SP_DEVINFO_DATA,
    property: u32,
) -> Option<String> {
    let mut buf = vec![0u8; 1024];
    let mut kind = 0u32;
    let mut required = 0u32;
    // SAFETY: `buf` is valid for the size given.
    let ok = unsafe {
        SetupDiGetDeviceRegistryPropertyW(set, devinfo, property, &mut kind, buf.as_mut_ptr(), buf.len() as u32, &mut required)
    };
    if ok == 0 {
        return None;
    }
    let units: Vec<u16> = buf[..required as usize]
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&c| c != 0)
        .collect();
    let text = String::from_utf16_lossy(&units).trim().to_string();
    (!text.is_empty()).then_some(text)
}

pub fn list_disks() -> io::Result<Vec<Disk>> {
    let system = system_drive_letter();
    let mut by_disk: Vec<(u32, Vec<(char, u32)>)> = Vec::new();
    for letter in logical_drive_letters() {
        let root: Vec<u16> = format!("{letter}:\\").encode_utf16().chain([0]).collect();
        // SAFETY: `root` is a valid, NUL-terminated UTF-16 string for the call's duration.
        let kind = unsafe { GetDriveTypeW(root.as_ptr()) };
        if kind != DRIVE_REMOVABLE && kind != DRIVE_FIXED {
            continue;
        }
        let Ok(volume) = open_volume(letter, 0) else { continue };
        let Ok(number) = disk_number(&volume) else { continue };
        match by_disk.iter_mut().find(|(n, _)| *n == number) {
            Some((_, vols)) => vols.push((letter, kind)),
            None => by_disk.push((number, vec![(letter, kind)])),
        }
    }
    let names = friendly_names();
    let mut disks: Vec<Disk> = by_disk
        .into_iter()
        .map(|(number, vols)| Disk {
            number,
            size: physical_size(number).unwrap_or(0),
            removable: vols.iter().all(|(_, k)| *k == DRIVE_REMOVABLE),
            holds_system: vols.iter().any(|(l, _)| Some(*l) == system),
            volumes: vols.iter().map(|(l, _)| *l).collect(),
            model: names.get(&number).cloned().unwrap_or_else(|| device_model(number)),
        })
        .collect();
    disks.sort_by_key(|d| d.number);
    Ok(disks)
}

/// Locks and dismounts the volumes of `disk`, then opens the physical drive for unbuffered writes.
/// The locks are held by the returned `WriteGuard`; dropping it releases them.
pub fn open_for_write(disk: &Disk) -> io::Result<WriteGuard> {
    if !disk.is_target() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("disk {} is not a removable target", disk.number),
        ));
    }
    let mut locks = Vec::new();
    for letter in &disk.volumes {
        let vol = open_volume(*letter, 0x8000_0000 | 0x4000_0000)?; // GENERIC_READ | GENERIC_WRITE
        // Another program (Explorer, the search indexer, antivirus) often holds the volume for a
        // few seconds after it is plugged in. Retry for up to 15 seconds before giving up.
        let mut attempt = 0;
        loop {
            match ioctl_no_out(&vol, FSCTL_LOCK_VOLUME) {
                Ok(()) => break,
                Err(e) if attempt < 30 => {
                    attempt += 1;
                    let _ = e;
                    std::thread::sleep(std::time::Duration::from_millis(500));
                }
                Err(e) => {
                    return Err(io::Error::new(
                        e.kind(),
                        format!("{letter}: is in use, close File Explorer windows and other programs on it ({e})"),
                    ))
                }
            }
        }
        ioctl_no_out(&vol, FSCTL_DISMOUNT_VOLUME)?;
        locks.push(vol);
    }
    let device = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH)
        .open(format!(r"\\.\PhysicalDrive{}", disk.number))?;
    Ok(WriteGuard { device, locks })
}

/// The open physical drive, with the volume locks it depends on.
pub struct WriteGuard {
    pub device: File,
    pub locks: Vec<File>,
}

fn logical_drive_letters() -> Vec<char> {
    // SAFETY: GetLogicalDrives takes no arguments and returns a bitmask of drive letters.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u32)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| (b'A' + i as u8) as char)
        .collect()
}

fn system_drive_letter() -> Option<char> {
    std::env::var("SystemDrive")
        .ok()
        .and_then(|s| s.chars().next())
        .map(|c| c.to_ascii_uppercase())
}

fn open_volume(letter: char, access: u32) -> io::Result<File> {
    OpenOptions::new()
        .access_mode(access)
        .share_mode(0x1 | 0x2) // FILE_SHARE_READ | FILE_SHARE_WRITE
        .open(format!(r"\\.\{letter}:"))
}

fn disk_number(volume: &File) -> io::Result<u32> {
    let mut out = STORAGE_DEVICE_NUMBER {
        DeviceType: 0,
        DeviceNumber: 0,
        PartitionNumber: 0,
    };
    let mut returned = 0u32;
    // SAFETY: `out` is a plain struct of the size the IOCTL writes; the handle is open for the call.
    let ok = unsafe {
        DeviceIoControl(
            volume.as_raw_handle() as HANDLE,
            IOCTL_STORAGE_GET_DEVICE_NUMBER,
            std::ptr::null(),
            0,
            &mut out as *mut _ as *mut _,
            std::mem::size_of::<STORAGE_DEVICE_NUMBER>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(out.DeviceNumber)
}

/// IOCTL_STORAGE_QUERY_PROPERTY: CTL_CODE(0x2d, 0x500, METHOD_BUFFERED, FILE_ANY_ACCESS).
const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;

/// The product name from the storage device descriptor (StorageDeviceProperty, standard query).
/// Empty if the drive cannot be opened or the descriptor has no product name.
fn device_model(number: u32) -> String {
    let Ok(disk) = OpenOptions::new()
        .read(true)
        .open(format!(r"\\.\PhysicalDrive{number}"))
    else {
        return String::new();
    };
    // STORAGE_PROPERTY_QUERY is PropertyId, QueryType (both 0 for StorageDeviceProperty and
    // PropertyStandardQuery) and one parameter byte: twelve zero bytes.
    let query = [0u8; 12];
    let mut buf = [0u8; 1024];
    let mut returned = 0u32;
    // SAFETY: `query` and `buf` are valid for the sizes passed; the handle is open for the call.
    let ok = unsafe {
        DeviceIoControl(
            disk.as_raw_handle() as HANDLE,
            IOCTL_STORAGE_QUERY_PROPERTY,
            query.as_ptr() as *const _,
            query.len() as u32,
            buf.as_mut_ptr() as *mut _,
            buf.len() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    let returned = (returned as usize).min(buf.len());
    if ok == 0 || returned < 20 {
        return String::new();
    }
    // STORAGE_DEVICE_DESCRIPTOR: ProductIdOffset is the u32 at byte 16. It points at a
    // NUL-terminated string inside the same buffer.
    let offset = u32::from_le_bytes([buf[16], buf[17], buf[18], buf[19]]) as usize;
    if offset == 0 || offset >= returned {
        return String::new();
    }
    let end = buf[offset..returned]
        .iter()
        .position(|&b| b == 0)
        .map_or(returned, |p| offset + p);
    String::from_utf8_lossy(&buf[offset..end]).trim().to_string()
}

fn physical_size(number: u32) -> io::Result<u64> {
    let disk = OpenOptions::new()
        .read(true)
        .open(format!(r"\\.\PhysicalDrive{number}"))?;
    let mut info = GET_LENGTH_INFORMATION { Length: 0 };
    let mut returned = 0u32;
    // SAFETY: `info` matches the size the IOCTL writes; the handle is open for the call.
    let ok = unsafe {
        DeviceIoControl(
            disk.as_raw_handle() as HANDLE,
            IOCTL_DISK_GET_LENGTH_INFO,
            std::ptr::null(),
            0,
            &mut info as *mut _ as *mut _,
            std::mem::size_of::<GET_LENGTH_INFORMATION>() as u32,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(info.Length as u64)
}

fn ioctl_no_out(file: &File, code: u32) -> io::Result<()> {
    let mut returned = 0u32;
    // SAFETY: no input or output buffer is passed; the handle is open for the call.
    let ok = unsafe {
        DeviceIoControl(
            file.as_raw_handle() as HANDLE,
            code,
            std::ptr::null(),
            0,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Opens the physical drive read-only, unbuffered, for verification.
pub fn open_for_read(number: u32) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING)
        .open(format!(r"\\.\PhysicalDrive{number}"))
}
