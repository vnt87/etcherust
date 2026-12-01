# Etcher (Rust rewrite): user guide

This guide is for the Rust rewrite of balenaEtcher, in `rust/app`. It is a Windows 11 dev build and is not
released yet. The original app's guide is [USER-DOCUMENTATION.md](USER-DOCUMENTATION.md), and it describes
the Electron app, not this one.

> **Pressing Flash! erases the selected drive.** Choose the drive carefully, and check its letter first.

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
the exit codes, is [rust/app/CLI.md](../rust/app/CLI.md).

```
etcher-win drives --json
etcher-win write <image> <disk> --erase --json
```

## What is not built yet

- **Flash from URL** and **Clone drive** show a notice. They are not built.
- The drive names match the original app's, but they are not yet tested on drives other than the one
  used for testing.
- The original app's panel with featured projects, which it shows while flashing, is not here.
- Windows only. macOS and Linux are not built.

## Getting help

- **Problems with this app**: [open an issue](https://github.com/vnt87/etcherust/issues/new). Say which
  version you are running, what you were doing, and what the window or the command line said.
- **Questions about the design**: [rust/DECISIONS.md](../rust/DECISIONS.md) records the decisions, and
  [rust/GPUI_PLAN.md](../rust/GPUI_PLAN.md) has the plan and the open items.
- **The original app**: see its [support page](SUPPORT.md) and [FAQ](FAQ.md).
