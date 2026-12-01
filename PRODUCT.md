# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

Note: Etcherust is a Windows desktop app, written with GPUI (rust/app), not a web page. `web` is recorded
because the platform field has no desktop value. The web-specific rules (layout breakpoints, the HTML/CSS
detector) do not describe this app; check its design by running the window, not by the detector.

## Stack
Astro, static output (no server), published to GitHub Pages by GitHub Actions. Docs are markdown in the site.
Chosen by the user.

## Users
- **Hobbyists and makers** writing an OS or board image to a USB stick or SD card.
- **IT staff and operators** preparing several drives, who need writes that can be repeated and checked.
- **Developers and engineers** writing firmware or board images, who also use the command line.
- **Scripts and AI agents** that drive the command line and read its JSON output.

## Product Purpose
The project has a public site: a landing page that persuades a visitor to download and try Etcherust, and the
documentation (the user guide and the CLI reference) in the same site. The site is for the same users as the app.

Etcherust writes a disk image (a file such as `.img`, `.iso` or a compressed image) to a removable drive, then
reads the drive back to check the write. It is a Rust rewrite of balena Etcher for Windows. It erases the
drive it writes to, so the main job is to make that step hard to do by accident. Success is a drive that boots or
works with the image, and no other drive lost.

## Positioning
Etcherust is a Windows flasher that refuses drives it should never write to (the system drive, non-removable
drives, and the drive the image itself is on), checks every write by reading it back, and has a command line
that does everything the window does, with the same engine behind both. The command line returns JSON and
stable exit codes, so a script or an agent can run a write and act on the result.

## Operating Context
- Used on a Windows 11 PC with a USB stick, SD card or card reader plugged in.
- The write needs administrator rights. The window asks for them (UAC) when it starts; the command line does
  not, and reports `permission_denied` instead.
- Images come from the user's disk, or from an `https://` link. Downloads are checked against a checksum when
  the server publishes one, and marked unverified when it does not.
- Settings are kept in `%APPDATA%\balenaEtcher\config.json`, the original app's file, so both apps share the
  theme and option settings.

## Capabilities and Constraints
- Write a raw image, or a `gz`, `xz`, `bz2` or `zip` image, to a removable drive; verify by reading back (xxHash).
- Cancel a write; skip the read-back check.
- Show image warnings (a Windows image, a missing partition table), checksums (MD5, SHA-1, SHA-256, SHA-512),
  and a bad-block and fake-capacity check on a drive.
- Flash from a URL: `https://` only, every redirect checked for https, checksum from `--sha256` or the server's
  `SHA256SUMS`.
- Activity log at `%LOCALAPPDATA%\etcherust\activity.log`, one line per write or check.
- Two themes: the Etcher theme and the Windows (Mica) theme, switchable in Settings. Mica needs Windows 11
  22H2 or later.
- Windows only. macOS and Linux are not planned (ADR-015). English only for now; translations are planned.
- The executable is unsigned for now (ADR-014).
- Clone drive shows a notice; it is not built.
- Download signatures are not checked; only checksums are.

## Brand Commitments
- Site: no made-up claims (no speed comparisons with other flashers, no invented users, testimonials or
  "trusted by" lines), no analytics or other tracking, no third-party scripts, fonts or embeds. Chosen by the user.
- Name: **Etcherust**, the official name of this fork (from the user). The original project is balena Etcher, and
  the attribution "a Rust rewrite of balena Etcher" stays wherever the project is described.
- Logo: `assets/etcher-rust-logo.png` (full logo) and `assets/etcher-rust-logo-only.png` (the badge). The header
  uses the full logo; the exe icon is the badge.

## Evidence on Hand
- A real write of a 400 MB test image to a 4 GB USB stick, and a full bad-block check of that stick (no bad
  blocks, correct capacity): see the README and `docs/images/`.
- Real downloads over https, checked against a published hash (tested against a public GitHub archive).
- Absent: user research, testimonials, customers, benchmarks against other flashers. Future work must not invent
  any of them.

## Product Principles
1. **Safety before speed.** Never offer a drive the write could destroy by accident: the system drive,
   non-removable drives, or the drive the image is on. Make the erase clear before it happens.
2. **Check what was written.** A write is not done until the drive has been read back and matched to the image,
   unless the user chose to skip the check, and the result says so.
3. **One engine, two front ends.** The window and the command line run the same code, and every window action
   has a command with JSON output and stable exit codes.
4. **Say what happened.** Each finished write or check leaves a line in the activity log, and each error has a
   plain message and a code.
