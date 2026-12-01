# Etcher (Rust rewrite)

> Flash OS images to SD cards & USB drives, safely and easily.

**This is a Rust rewrite of [balena Etcher](https://github.com/balena-io/etcher)** (v2.1.9, an
Electron and TypeScript app). The goal is a standalone Rust desktop app that does what the original
does, and looks like it. This project is unofficial and is not affiliated with or endorsed by balena.

> **Status: Windows dev build, not released.** The app is the GPUI version in `rust/gpui-app`. It
> lists drives, picks an image and a target, and switches between the Etcher and Windows (Mica)
> themes. The write engine (`rust/engine`) has been tested from the command line on a 4 GB USB stick.
> Pressing **Flash!** in the GPUI app has not been tested yet. The app writes to real drives and erases
> them. Until it is released, use the original app for anything that matters.

## Screenshots

| Original (balenaEtcher) | Rust rewrite, Etcher theme |
| --- | --- |
| ![The original main screen](docs/images/original-main.png) | ![The Rust main screen, Etcher theme](docs/images/gpui-etcher-theme.png) |

| Rust rewrite, Windows theme (Mica) |
| --- |
| ![The Rust main screen, Windows theme](docs/images/gpui-windows-theme.png) |

The Rust screenshots are captures of the GPUI app's main screen with no image chosen. The Windows
theme takes the Mica material behind the title bar and the window, so the two match.

## What Is Different in the Rust Rewrite

The decisions behind these changes are in [`rust/DECISIONS.md`](rust/DECISIONS.md).

**Matched to the original**

- The main screen: the three steps (image, target, Flash!), colours, Source Sans Pro, the header, and
  the strings. Names are cut in the middle the same way, sizes are formatted the same way, and the
  Change and Cancel links look the same (ADR-016).
- The settings file: the trim-unallocated-space option is stored under the same key in the original's
  `config.json`, so both apps agree (ADR-005).

**Changed on purpose**

- Windows only for now. macOS and Linux are deferred (ADR-015). Builds are unsigned dev builds
  (ADR-014).
- The GUI is [GPUI](https://www.gpui.rs) from Zed, pinned to one commit of the Zed repository (ADR-018).
  It replaces React and Electron. The earlier [iced](https://iced.rs) app (`rust/app`) is kept until the
  GPUI app reaches parity (ADR-002).
- No error reporting. Sentry is removed and not replaced (ADR-009).
- No auto-update in this round. Users stay on the original app for updates (ADR-010).
- Screen-reader support is not required at launch. This is a known regression from the Electron app
  and is recorded so it stays visible (ADR-011).

## Progress

| Area | Status |
| --- | --- |
| Main screen: image, target and Flash! steps, Settings, Help | Built in the GPUI app, matched to the original's layout and colours in screenshots. Not yet tested by pressing Flash!. |
| Source flows: Flash from file, Flash from URL, Clone drive | Flash from file is built. Flash from URL and Clone drive are shown as in the original but are not built; pressing them shows a notice. |
| Drive picker | Built as the original's table: name, size, location and a checkbox per drive. Lists removable, non-system drives only. Checked with one USB stick. |
| Dialogs: Attention (failed write), large-drive warning over 128 GB, Flash from URL, Settings | Built as overlay cards, checked by screenshot. The URL dialog's OK says the download is not built yet. |
| Write and verify engine | Built and tested from the command line. An 8 MB test image was written and verified. A 2.5 GB Raspberry Pi image was written and verified after a replug, and one earlier verification failed when the stick dropped off the bus. |
| Image formats: raw, gz, xz, bz2, zip | Built. Round-trip tests cover raw, gz and bz2; xz and zip have no tests yet. |
| Drive names as the original shows them | Partly. The Rust app shows the product name. The original shows the full device description, so names differ. |
| Flash from the window, end to end | Not tested |
| Progress and finish screens | Built to the original's layout and strings, and checked by screenshot in each state. Cancel and Skip stop the write or check; the engine tests cover both. Not yet tried with a real write to a drive. |
| Windows 11 Mica theme (Settings) | Built in the GPUI app. The title bar and the window use Mica, and the switch in Settings changes it on the running window. Earlier iced attempt: ADR-017. |
| Remaining UI | Flash from URL (download), Clone drive, the source's Authentication and Recent entries, and the original's featured-project panel shown during flashing. |
| macOS and Linux | Deferred (ADR-015) |

The plan and open questions are in [`rust/MAP.md`](rust/MAP.md).

## Repository Layout

- `lib/`, `forge.*.ts`, `package.json`: the original Electron app. It is kept as the reference until
  cutover, and the Rust app will not replace it until cutover is approved (ADR-007).
- `rust/`: the porting workspace.
  - `rust/gpui-app/`: the GPUI app (crate `etcher-gpui`), the current UI.
  - `rust/engine/`: the engine, shared by both UIs: drive access, write and verify, settings.
  - `rust/app/`: the earlier iced app (crate `etcher-win`), kept until the GPUI app reaches parity.
    Its command line (`etcher-win list`, `etcher-win write`) still works.
  - `rust/gpui-spike/`: the Phase 0 spike that tested Mica in GPUI.
  - `rust/spike-iced/`: the first iced UI spike, kept for reference.
  - `rust/shared-rs/`, `rust/utils-rs/`: ported helpers, each checked against cases recorded from the
    original. Known differences are listed in each crate's `known-diffs.jsonl`.
  - `rust/DECISIONS.md`, `rust/MAP.md`, `rust/GPUI_PLAN.md`, `rust/research/`: decisions, plans, and
    research notes.
- `docs/images/`: the screenshots above.

## Run the Windows Dev Build

You need a Rust toolchain for Windows. The GPUI app pins Rust 1.100.0 (`rust/gpui-app/rust-toolchain.toml`),
which rustup installs on first use. From the repository root:

```sh
cd rust/gpui-app
cargo run
```

**Pressing Flash! erases the selected drive.** Use a drive you do not need, and check the drive
letter before you press it.

The earlier iced app's command line still erases a disk from a terminal. This erases disk `<number>`
(see `etcher-win list`):

```sh
cd rust/app
cargo run -- write <image> <disk> --erase
```

It refuses to run without `--erase`.

## Use the Original App

If you need a working flasher today, use the original Electron app. Its downloads and package
instructions are below.

Supported systems for the original:

- Linux; most distributions; Intel 64-bit.
- Windows 10 and later; Intel 64-bit.
- macOS 10.13 (High Sierra) and later; Intel and Apple Silicon.

Installers for all supported systems are on the [downloads page](https://balena.io/etcher) and the
[upstream releases page](https://github.com/balena-io/etcher/releases/).

### Debian and Ubuntu (GNU/Linux x86/x64)

Download the `.deb` file from the upstream release page, then install it with apt:

```sh
sudo apt install ./balena-etcher_******_amd64.deb
```

Uninstall with:

```sh
sudo apt remove balena-etcher
```

### Fedora and Red Hat (GNU/Linux x86/x64)

Download the `.rpm` file from the upstream release page, then install it:

```sh
sudo yum localinstall balena-etcher-***.x86_64.rpm
```

### Arch and Manjaro (GNU/Linux x64)

Install from the Arch User Repository with an AUR helper:

```sh
yay -S balena-etcher
```

Uninstall with `yay -R balena-etcher`.

### WinGet (Windows)

```sh
winget install balenaEtcher
```

Uninstall with `winget uninstall balenaEtcher`.

### Chocolatey (Windows)

```sh
choco install etcher
```

Uninstall with `choco uninstall etcher`.

## Support

If you have a problem with this Rust rewrite, [open an issue](https://github.com/vnt87/etcherust/issues/new).
For the original app, use the [upstream support page](https://github.com/balena-io/etcher/blob/master/docs/SUPPORT.md).

## Contributing

Read the upstream [contributing guide](https://github.com/balena-io/etcher/blob/master/docs/CONTRIBUTING.md)
for the original app. For the Rust port, start with [`rust/DECISIONS.md`](rust/DECISIONS.md) and
[`rust/MAP.md`](rust/MAP.md).

## Credits and License

The original Etcher was written by [balena.io](https://balena.io) and is licensed under the Apache
License 2.0. The [LICENSE](LICENSE) file in this repository is the same Apache License 2.0 and covers
this repository's contents, including the Rust code. The Rust GUI dependency, iced, is MIT licensed.
The Rust app's icons are from [Lucide](https://lucide.dev) (ISC license, `rust/app/assets/lucide`).
