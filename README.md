<p align="center">
  <img src="assets/etcher-rust-logo.png" alt="Etcherust" width="480">
</p>

# Etcherust

> Flash OS images to SD cards & USB drives, safely and easily.

**This is a Rust rewrite of [balena Etcher](https://github.com/balena-io/etcher)** (v2.1.9, an
Electron and TypeScript app). It does what the original does and looks like it. This project is
unofficial and is not affiliated with or endorsed by balena.

> **Status: alpha (0.1.0-alpha.1) for Windows 11.** The app is in [`rust/app`](rust/app) and is written with
> [GPUI](https://www.gpui.rs) (ADR-018). It lists drives, writes an image and verifies the drive. The
> write, cancel and skip paths have been run on a real 4 GB USB stick (see [Progress](#progress)). The
> app writes to real drives and erases them. It is an alpha: use the original app for anything that
> matters, and read the [release notes](https://github.com/vnt87/etcherust/releases) before you try it.

## Screenshots

The original app, for comparison:

<img src="docs/images/original-main.png" alt="The original app" width="480">

The Rust app, step by step. Left: the Etcher theme. Right: the Windows (Mica) theme.

<table>
  <tr><th></th><th>Etcher theme</th><th>Windows theme</th></tr>
  <tr>
    <td valign="top"><b>1. Start</b><br>Nothing chosen yet.</td>
    <td><img src="docs/images/rust-etcher-1-start.png" alt="1. Start, Etcher theme" width="380"></td>
    <td><img src="docs/images/rust-windows-1-start.png" alt="1. Start, Windows theme" width="380"></td>
  </tr>
  <tr>
    <td valign="top"><b>2. Image chosen</b><br>The image's name and size, and the warnings if it has any.</td>
    <td><img src="docs/images/rust-etcher-2-image.png" alt="2. Image chosen, Etcher theme" width="380"></td>
    <td><img src="docs/images/rust-windows-2-image.png" alt="2. Image chosen, Windows theme" width="380"></td>
  </tr>
  <tr>
    <td valign="top"><b>3. Target chosen</b><br>The drive, and the checks on it.</td>
    <td><img src="docs/images/rust-etcher-3-target.png" alt="3. Target chosen, Etcher theme" width="380"></td>
    <td><img src="docs/images/rust-windows-3-target.png" alt="3. Target chosen, Windows theme" width="380"></td>
  </tr>
  <tr>
    <td valign="top"><b>4. Writing</b><br>Progress, speed and the time left.</td>
    <td><img src="docs/images/rust-etcher-4-flashing.png" alt="4. Writing, Etcher theme" width="380"></td>
    <td><img src="docs/images/rust-windows-4-flashing.png" alt="4. Writing, Windows theme" width="380"></td>
  </tr>
  <tr>
    <td valign="top"><b>5. Finished</b><br>The write is verified and the drive is ready.</td>
    <td><img src="docs/images/rust-etcher-5-finished.png" alt="5. Finished, Etcher theme" width="380"></td>
    <td><img src="docs/images/rust-windows-5-finished.png" alt="5. Finished, Windows theme" width="380"></td>
  </tr>
</table>

Settings (Etcher theme):

<img src="docs/images/rust-settings-etcher.png" alt="Settings, Etcher theme" width="380">

The screenshots are captures of the app at 100% scaling. The write is a 400 MB test image, generated for the
screenshots (it is not an OS image), written to a 4 GB USB stick.

## What Is Different in the Rust Rewrite

The decisions behind these changes are in [`rust/DECISIONS.md`](rust/DECISIONS.md).

**Matched to the original**

- The main screen: the three steps (image, target, Flash!), the colours, Source Sans Pro, the header
  and the strings. Names are cut in the middle the same way, sizes are formatted the same way, and the
  Change and Cancel links look the same (ADR-016).
- Drive names: the drive table and the step show the name Windows gives the disk, as the original does
  (for example "UFD 2.0 Silicon-Power4G USB Device"). The name comes from SetupAPI, the way drivelist reads it.
- The settings file: the trim-unallocated-space option is stored under the same key in the original's
  `config.json`, so both apps agree (ADR-005).

**Changed on purpose**

- Windows only for now. macOS and Linux are deferred (ADR-015). Builds are unsigned dev builds (ADR-014).
- The UI is [GPUI](https://www.gpui.rs) from the Zed repository, pinned to one commit (ADR-018). It
  replaces React and Electron. The earlier iced app was removed once the GPUI app reached parity
  (ADR-002 is superseded).
- A Windows 11 Mica theme sits next to Etcher's own theme, and Settings switches between them. The
  title bar and the window use the same material (ADR-018).
- No error reporting. Sentry is removed and not replaced (ADR-009).
- No auto-update in this round. Users stay on the original app for updates (ADR-010).
- Screen-reader support is not required at launch. This is a known regression from the Electron app
  and is recorded so it stays visible (ADR-011).

## Progress

| Area | Status |
| --- | --- |
| Main screen, both themes, light mode, Settings, Help | Built in the GPUI app and matched to the original by screenshot. |
| Write, verify and drive names on a real stick | Tested on a 4 GB USB stick: a 315 MB random image was written and verified, and an independent SHA-256 of the stick matches the image. The drive name matches the original. |
| Cancel during a write | Tested on the stick: the write stops, the Flash! button returns, and the image and drive stay selected. |
| Skip during validation | Tested on the stick: the finish page reads "Validation has been skipped". |
| Progress and finish screens | Built to the original's layout and strings, and checked on screen with a real write. |
| Dialogs: Attention, large drive (over 128 GB), URL, drive table, Settings | Built, checked by screenshot, and covered by state tests. |
| Image formats: raw, gz, xz, bz2, zip | Built. Round-trip tests cover raw, gz and bz2. xz and zip have no tests yet. |
| Windows 11 Mica theme | Built. Checked on this machine with a flat dark wallpaper: the title bar and the window are `#202020`. Not yet checked on a busy wallpaper, where Mica shows its tint. |
| Flash from URL, Clone drive | Not built. Both show a notice. |
| Authentication and Recent entries in the URL dialog | Not built. |
| Featured-project panel while flashing (the original's web view) | Not built. |
| Test coverage | GPUI state and palette tests (`cargo test`, with the job-state tests under `--features preview`), and engine tests (13). |
| macOS and Linux | Deferred (ADR-015). |

The plan and the open questions are in [`rust/GPUI_PLAN.md`](rust/GPUI_PLAN.md). The earlier plan is in
[`rust/MAP.md`](rust/MAP.md).

## Repository Layout

- `lib/`, `forge.*.ts`, `package.json`: the original Electron app. It is kept as the reference, and it
  is not changed by the rewrite.
- `rust/app/`: the app (crate `etcherust`): the GPUI window, and the command line (`list`, `write`).
- `rust/engine/`: the engine, which both the window and the command line use: drive access, write and
  verify, image sources, and the settings file.
- `rust/shared-rs/`, `rust/utils-rs/`: helpers ported from the original's JavaScript, each checked against
  cases recorded from the original. Known differences are listed in each crate's `known-diffs.jsonl`.
- `rust/DECISIONS.md`, `rust/MAP.md`, `rust/GPUI_PLAN.md`, `rust/research/`: decisions, plans, and research.
- `docs/images/`: the screenshots above.

## Run

The user guide for the app is [`docs/RUST-APP.md`](docs/RUST-APP.md). The window's (?) button opens it.

You need Windows 11 and a Rust toolchain. The app pins Rust 1.100.0 (`rust/app/rust-toolchain.toml`),
which rustup installs on first use. From the repository root:

```sh
cd rust/app
cargo run
```

**Pressing Flash! erases the selected drive.** Use a drive you do not need, and check the drive
letter before you press it.

The command line uses the same engine, and everything the window does is also a command. It never prompts,
and `--json` gives machine-readable output with stable exit codes for agents. The reference is
[`rust/app/CLI.md`](rust/app/CLI.md).

```sh
cargo run -- drives --json
cargo run -- write <image> <disk> --erase --json
```

`write` refuses to run without `--erase`, and it refuses system and non-removable disks. It writes the image
and then reads the drive back to check it.

Tests:

```sh
cargo test                      # the app's state and palette tests
cargo test --features preview   # plus the tests of job states
cd ../engine && cargo test      # the engine's tests
```

The `preview` feature shows any screen in a fake state, without listing disks or writing. It is for
screenshots: set `ETCHERUST_PREVIEW` to `idle`, `starting`, `flashing`, `validating`, `finishing`, `done`,
`skipped`, `attention`, `large`, `url`, `picker` or `settings`.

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
for the original app. For the Rust rewrite, start with [`rust/DECISIONS.md`](rust/DECISIONS.md) and
[`rust/GPUI_PLAN.md`](rust/GPUI_PLAN.md).

## Credits and License

The original Etcher was written by [balena.io](https://balena.io) and is licensed under the Apache
License 2.0. The [LICENSE](LICENSE) file in this repository is the same Apache License 2.0 and covers
this repository's contents, including the Rust code. The Rust app's icons are from
[Lucide](https://lucide.dev) (ISC license, `rust/app/assets/lucide`). The UI is built with GPUI from the
Zed repository (Apache-2.0).
