---
title: "Documentation"
order: 0
summary: "Where to start: the user guide for flashing and checking drives, and the command line for scripts and agents."
---

Etcherust has two parts that share one engine: the window, and a command line that does everything the window
does.

- **[User guide](guide/)**: flashing an image, the checks on a drive, the settings, and the first run. Start here.
- **[Command line](cli/)**: every action as a command, with JSON output and stable exit codes. For scripts and
  agents.

## Before you start

Etcherust erases the drive it writes to. Check the drive letter and the size before you choose it. The window
refuses the system drive, drives that are not removable, and the drive the image is on, but it cannot tell which
removable drive holds your files.

Writing needs administrator rights. The window asks for them when it starts (the Windows prompt). The command
line does not ask: run it from an administrator prompt.

## Status

This is an alpha for Windows 11. It is not signed, so Windows may warn before it starts. The source code and the
release notes are on [GitHub](https://github.com/vnt87/etcherust).
