---
title: "User guide"
order: 1
summary: "Flashing an image, the checks, the settings and the command line, for the Windows app."
---

This guide is for the Rust rewrite of balenaEtcher, in `rust/app`. It is a Windows 11 dev build and is not
released yet. The original app's guide is [USER-DOCUMENTATION.md](https://github.com/vnt87/etcherust/blob/master/docs/USER-DOCUMENTATION.md), and it describes
the Electron app, not this one.

> **Pressing Flash! erases the selected drive.** Choose the drive carefully, and check its letter first.

## Administrator rights

Writing to a drive needs administrator rights. When you start Etcherust without them, it asks Windows for them
(the User Account Control prompt) and starts again elevated, so the window opens after you answer yes. If you say
no, nothing starts. The command line does not ask: from a normal prompt, a write or a bad-block check fails with
`permission_denied` (exit 6), so run it from an administrator prompt.

## Flash an image

1. **Flash from file** opens a file picker. Choose a disk image (`.img`, `.iso`, `.raw`, `.gz`, `.xz`,
   `.bz2`, `.zip`, `.wic`, `.vhd` and the other types the app lists).
2. **Select target** opens the drive table. Tick one drive, then **Select 1**. Only removable drives that are
   not the system drive are listed.
3. **Flash!** writes the image and then checks the drive by reading it back.

A drive over 128 GB asks you to confirm first: it may be a storage drive, not a stick.

While it runs:

- **Cancel** stops the write. The drive is left partly written, so write it again before you use it.
- **Skip** (shown during the check) skips the read-back check. The drive is still written.

When it finishes you see **Flash Completed!** (or "Validation has been skipped" if you skipped the check).
**Flash another** clears the drive and keeps the image, so you can write the same image to the next stick.

If a write fails, an **Attention** dialog shows the reason. **Retry** closes it and keeps the image and the
drive, so you can press Flash! again. **Cancel** closes it and clears the drive choice.

The image screen also warns you in two cases, and you can still flash:

- **Possible Windows image detected**: the file name looks like a Windows image. Those need a tool such as Rufus
  to be made bootable.
- **Missing partition table**: the image does not start with a partition table, so it may not boot.

Under the image, **Checksums** shows its MD5, SHA-1, SHA-256 and SHA-512, to compare with the publisher's.

A drive that is too small for the image, or that holds the image, is greyed out in the drive table with the
reason, and cannot be picked.

## Flash from a link

The image screen has **Flash from URL**. Paste an `https://` link to an image and press OK. The file is
downloaded into `%LOCALAPPDATA%\etcherust\downloads`, with progress and a **Cancel**, and then shown like a
picked file: the same warnings, checksums and drive checks apply.

- Only `https://` links are used. A plain `http://` link is refused, and so is a redirect to one.
- The download is checked against a checksum before it is used. The checksum is the server's `SHA256SUMS`
  file in the same folder as the image, when the server has one. When it has none, the image is marked
  **Not verified** and you can still write it; check it yourself with **Checksums** against the publisher's
  figures first if you can.
- A download that does not match its checksum is thrown away, and you see an Attention message.
- Nothing is erased while the download runs.

## Check a drive for bad blocks

Under the drive's size, **Check drive** tests the whole drive. It writes test data to every block, reads it
all back, and reports the blocks that do not match. It also finds a **fake** drive: one that reports more space
than it has. The check **erases the drive**, like a write does.

**Stop** ends the check early. The drive is then partly written and its data is not usable until it is written
again. A drive with bad blocks is still usable for files, but do not trust it with an image you need to keep.

A full check of a 4 GB stick takes about 15 to 20 minutes. While it runs, no write can start, and the drive
table cannot be opened.

## Activity log

Each finished write and check adds a line to `%LOCALAPPDATA%\etcherust\activity.log`: the time, what was done,
the drive, and the result. The command line writes to the same file. See [rust/app/CLI.md](../cli/)
for the format and for `--log`.

## Settings

Open the gear icon, top right.

- **Trim unallocated space on raw images**: the same option as the original app.
- **Light mode**: the Etcher theme, light. It does not apply to the Windows theme.
- **Theme**:
  - **Etcher** is the app's own theme.
  - **Windows** uses the Windows 11 Mica material, so the title bar and the window look like one surface.
    It follows the system's light or dark mode, and it needs Windows 11.

These settings are kept in the same file as the original app, so both apps agree.

## Command line

Every action in the window is also a command, for scripts and agents. The reference, with the JSON output and
the exit codes, is [rust/app/CLI.md](../cli/).

```
etcherust drives --json
etcherust write <image> <disk> --erase --json
etcherust badblocks <disk> --erase --json
etcherust image checksum <image> --json
etcherust write https://example.com/pi.img 4 --erase --sha256 <hex> --json
```

## What is not built yet

- **Clone drive** shows a notice. It is not built.
- A download's checksum is checked, but its signature is not. Only the checksum file the server publishes is used.
- The drive names match the original app's, but they are not yet tested on drives other than the one
  used for testing.
- The original app's panel with featured projects, which it shows while flashing, is not here.
- Windows only. macOS and Linux are not built.

## Getting help

- **Problems with this app**: [open an issue](https://github.com/vnt87/etcherust/issues/new). Say which
  version you are running, what you were doing, and what the window or the command line said.
- **Questions about the design**: [rust/DECISIONS.md](https://github.com/vnt87/etcherust/blob/master/rust/DECISIONS.md) records the decisions, and
  [rust/GPUI_PLAN.md](https://github.com/vnt87/etcherust/blob/master/rust/GPUI_PLAN.md) has the plan and the open items.
- **The original app**: see its [support page](https://github.com/vnt87/etcherust/blob/master/docs/SUPPORT.md) and [FAQ](https://github.com/vnt87/etcherust/blob/master/docs/FAQ.md).
