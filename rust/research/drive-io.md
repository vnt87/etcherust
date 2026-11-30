# Research: drive listing and raw device I/O

Date: 2026-11-30. Scope: `drivelist` (drive enumeration), `@ronomon/direct-io` (unbuffered I/O), and
`mountutils` (unmount), used by the app through `etcher-sdk`. See [etcher-sdk.md](etcher-sdk.md).

## Verified from primary sources

- **drivelist** README (https://github.com/balena-io-modules/drivelist): lists drives on Windows, Linux
  (needs util-linux and udev) and macOS, with no admin rights required. The README does not name the
  commands or APIs it uses on any platform. Its sample output shows `\\.\PHYSICALDRIVE1` (Windows),
  `/dev/sda` (Linux) and `/dev/disk0` with raw device `/dev/rdisk0` (macOS). The scanning scripts are
  in its `src/` or `lib/` folders, not read yet.
- **Rust candidates for enumeration:** `rs-drivelist`, `bb-drivelist` (a port of drivelist), `sysinfo`
  (its Disks API reports removability), `drives` (Linux only, last release 0.6.0 in 2024), `usbenum`
  (Windows, macOS and Linux, but mostly undocumented). No single crate was found with current
  maintenance covering all three platforms. Sources: https://lib.rs/crates/rs-drivelist,
  https://docs.rs/bb-drivelist/0.2.0, https://docs.rs/usbenum, https://www.lib.rs/crates/drives.
- **Unmount and Windows clean:** `block-device.js` calls `mountutils.unmountDisk` before opening, and
  `diskpart.clean` on Windows (`build/diskpart.js` runs `diskpart /s`). Verified in the SDK tarball.

- **drivelist, Windows** (https://github.com/balena-io-modules/drivelist/blob/master/src/windows/list.cpp):
  native Win32, no command. `SetupDiGetClassDevsA` with `GUID_DEVICE_INTERFACE_DISK`, then
  `DeviceIoControl` with `IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS`, `IOCTL_STORAGE_GET_DEVICE_NUMBER`,
  `IOCTL_STORAGE_QUERY_PROPERTY`, `IOCTL_DISK_GET_DRIVE_GEOMETRY_EX`, `IOCTL_DISK_GET_DRIVE_LAYOUT_EX`
  and `IOCTL_DISK_IS_WRITABLE`. Device path `\\.\PhysicalDriveN`.
- **drivelist, macOS** (https://github.com/balena-io-modules/drivelist/blob/master/src/darwin/list.mm):
  DiskArbitration (`DASessionCreate`, `DADiskCreateFromBSDName`, `DADiskCopyDescription`), mount points
  from `NSFileManager`. Device `/dev/<bsd>`, raw `/dev/r<bsd>`. Removable and ejectable flags, block size,
  writable flag and an SD-card icon check come from the description keys.
- **drivelist, Linux** (https://github.com/balena-io-modules/drivelist/blob/master/src/linux/list.cpp):
  the native file is a **stub** (`// TODO: Implement`, returns an empty list). The README says Linux is
  supported, so the working Linux listing must be elsewhere in the package. Not found yet; check its
  JavaScript code before designing the Linux side.

## Not yet verified (must be checked before porting)

- Where drivelist's Linux listing lives (see above).
- The IOCTL and DiskArbitration calls are from the source text, not yet checked against Microsoft or
  Apple docs.
- The `O_DIRECT` (Linux), `F_NOCACHE` (macOS) and `FILE_FLAG_NO_BUFFERING` (Windows) flags, against
  their platform docs.
- Whether the write path needs the device locked (Windows volume lock, macOS unmount-then-open).
  The SDK does an unmount; the lock step was not read.

## Plan

- Enumeration: write our own per-platform code first, because no crate is confirmed for all three
  platforms. Keep it behind one trait so a crate can replace it later.
- Device open and unbuffered I/O: `std` with `libc` and `windows-sys` flags, after the checks above.
- Test: image files and virtual disks first; real drives only after the safety checks pass.
