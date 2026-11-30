# Research: replacing `etcher-sdk` (the flashing engine)

Date: 2026-11-30. Source: the published npm package `etcher-sdk@10.0.0`, read from its tarball
(`npm pack etcher-sdk@10.0.0`, extracted under the session scratchpad; not executed). Repository per
the package metadata: https://github.com/balena-io-modules/etcher-sdk (the `balena-io` URL returns 404).
Files cited are under `package/build/` in the tarball.

## What the app uses (from this repo)

- `lib/util/child-writer.ts`: `decompressThenFlash` from `multi-write`, the sources `File`, `Http`
  and `BlockDevice`, and `cleanupTmpFiles` from `tmp`.
- `lib/util/drive-scanner.ts`: `Scanner` with `BlockDeviceAdapter` (always), `UsbbootDeviceAdapter`
  (non-Linux, or Linux as root), and `DriverlessDeviceAdapter` (Windows only).
- `lib/shared/supported-formats.ts`: image extensions include bz2, gz, xz, zip, dmg, and raw images.

## How the engine works (verified in the package source)

- **Write path:** `multi-write.js` `decompressThenFlash` and `pipeSourceToDestinations`. Sparse images
  go through `pipeSparseSourceToDestination`; other images through `pipeRegularSourceToDestination`.
- **Verification:** the source is hashed while it is written. The hash is **xxHash**, seeded with
  `XXHASH_SEED` (`source-destination/source-destination.js`, `createHasher`, using `ProgressHashStream`).
  The destination is then read back and its hash compared (`StreamVerifier` in the same file, which
  raises `ChecksumVerificationError` on mismatch). Sparse images verify block by block.
- **Drive open:** `source-destination/block-device.js` opens the device with `O_DIRECT` (through
  `@ronomon/direct-io`), unmounts it first with `mountutils.unmountDisk` (`lazy.js`), and on Windows
  runs `diskpart clean` (`diskpart.js`, which shells out to `diskpart /s`).
- **Decompression:** gzip (`zlib`/`gzip-stream`), xz and lzma (`lzma-native`), bzip2
  (`unbzip2-stream`), zip (`yauzl`, `unzip-stream`, `zip-part-stream`), dmg (`@balena/udif`).
- **Other modules in the package, not used by this app:** balena S3 sources, `configured-source`,
  `balena-image-fs`, `aws4-axios`. Confirm with the user before dropping any of them (see below).
- **Device adapters the app uses:** `usbboot` (Raspberry Pi and BeagleBone USB boot, via
  `node-raspberrypi-usbboot` and `@balena/node-beaglebone-usbboot`) and `driverless` (WinUSB, Windows).

## Rust replacement, per part

| Part | Node implementation | Rust candidate | Status |
| --- | --- | --- | --- |
| xxHash checksum | `xxhash-addon` | `xxhash-rust` | Not checked against its docs yet |
| gzip | `zlib` | `flate2` (miniz_oxide by default, pure Rust) | Source: https://docs.rs/crate/flate2/latest |
| xz, lzma | `lzma-native` | `xz2` (liblzma bindings) | Maintenance unverified; a C library is linked |
| bzip2 | `unbzip2-stream` | `bzip2` (libbzip2), or pure Rust `libbz2-rs-sys` | Maintenance unverified |
| zip | `yauzl`, `unzip-stream` | `zip` crate (reads bzip2, zstd, xz, lzma) | Source: https://docs.rs/crate/zip/9.6.1 (MSRV 1.88) |
| dmg | `@balena/udif` | none found | Needs a port of the UDIF format |
| Drive open, direct I/O | `@ronomon/direct-io` | `std` plus `libc` (`O_DIRECT` on Linux, `F_NOCACHE` on macOS), `windows-sys` (`FILE_FLAG_NO_BUFFERING`) | Platform flags not yet checked against primary docs |
| Unmount | `mountutils` | per-platform commands or APIs | Not yet researched |
| Windows clean | `diskpart clean` | `diskpart` as the SDK does, or the Windows API | Not yet researched |
| USB boot (Pi, BeagleBone) | `node-raspberrypi-usbboot`, `@balena/node-beaglebone-usbboot` | none found | Needs research; hardware needed to test |
| WinUSB driverless scan | `DriverlessDeviceAdapter` | none found | Needs research; Windows hardware needed to test |

## Open risks

- **No crate replaces the whole engine.** The write, verify and device layers are ours to write,
  test against image files and virtual disks first, then real drives (Phase 3).
- **The write path is safety-critical.** A wrong device path destroys data. Device checks come first,
  with tests.
- **Version:** `package.json` pins `etcher-sdk` at `10.0.0`, and this note reads that version only.

## Decision needed from the user

The app loads the usbboot and driverless adapters and reads dmg images. ADR-003 keeps every shipped
feature, so these stay in scope. Confirm that, and confirm the SDK modules the app does not load
(S3 sources, `configured-source`, `balena-image-fs`) are out of scope.
