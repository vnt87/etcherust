# Etcher (Rust rewrite)

> Flash OS images to SD cards & USB drives, safely and easily.

**This is a Rust rewrite of [balena Etcher](https://github.com/balena-io/etcher)** (v2.1.9, an
Electron and TypeScript app). The goal is a standalone Rust desktop app that does what the original
does, UI included. This project is unofficial and is not affiliated with or endorsed by balena.

> **Status: in progress.** The Rust app cannot flash drives yet. The only runnable Rust app is a
> UI spike that writes nothing to disk. The original Electron app is still the one to use. Do not
> flash real drives with the Rust code in this repository until the Rust app is announced as ready.

## Screenshots

These are real captures of the Phase 0 iced spike on Windows. It shows a drive list with fake drives,
and nothing is written to any disk.

| Select a drive | Flashing (progress) |
| --- | --- |
| ![Drive selection in the iced spike](docs/images/spike-select-screen.png) | ![Progress screen in the iced spike](docs/images/spike-flashing-screen.png) |

The image-selection step is not in the spike yet. This mockup shows the planned three-step flow,
based on the original wizard:

![Mockup of the planned three-step flow: select image, select drive, flashing](docs/images/mockup-flow.svg)

## What Is Different in the Rust Rewrite

The Rust rewrite follows the decisions recorded in [`rust/DECISIONS.md`](rust/DECISIONS.md).

**Planned to keep from the original** (none of this is built yet)

- The same features: image selection, drive selection, writing, verification, and the error and
  elevation handling of the original.
- The same results on the drive. The bytes written and verified, the error text and the settings file
  must match the original. Pixels and layout are not compared (ADR-004).
- The same settings file, locale files (`en`, `zh-CN`, `zh-TW`), CLI flags and environment variables
  (ADR-005).
- The same three platforms and packaging formats: Windows, macOS and Linux (ADR-006).

**Changed**

- The GUI is [iced](https://iced.rs) 0.14.0, pinned to one minor version (MIT license). It replaces
  React and Electron (ADR-002).
- No error reporting. Sentry is removed and not replaced (ADR-009).
- No auto-update in this round. Users stay on the original app for updates (ADR-010).
- Screen-reader support is not required at launch. This is a known regression from the Electron app
  and is recorded so it stays visible (ADR-011).

## Progress

| Area | Status |
| --- | --- |
| iced GUI spike (drive list with CJK and accented names, progress screen) | Done. Windows only. |
| Research: flashing engine, drive I/O, app services (translations, settings, elevation) | Partly done. Linux drive listing, USB boot and WinUSB adapters, and the dmg format are still open. |
| Ported helpers: `middleEllipsis` (`rust/utils-rs`) and most of `lib/shared` (`rust/shared-rs`) | Ported and checked against cases recorded from the original. Known differences are listed in each crate's `known-diffs.jsonl`. |
| Flashing engine (write and verify) | Not started |
| Full UI (image, target, flash and finish screens, settings, i18n) | Not started |
| Packaging and CI for Windows, macOS and Linux | Not started |

The port follows the phases and open questions in [`rust/MAP.md`](rust/MAP.md).

## Repository Layout

- `lib/`, `forge.*.ts`, `package.json`: the original Electron app. It is kept as the reference until
  cutover, and the Rust app will not replace it until cutover is approved (ADR-007).
- `rust/`: the porting workspace. Contains the decisions (`DECISIONS.md`), the port map (`MAP.md`),
  research notes, and the spike and helper crates.
  - `rust/spike-iced/`: the iced UI spike.
  - `rust/shared-rs/`, `rust/utils-rs/`: ported helpers, each with its own README.
- `docs/images/`: the screenshots and the mockup above.

## Try the Spike (Windows)

The spike is the only runnable Rust program. It needs a Rust toolchain.

```sh
cd rust/spike-iced
cargo run
```

The spike shows fake drives. Select one and press Flash to see the progress screen.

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
