# Plan: rewrite the Windows UI in GPUI

Status: all four phases are done (2026-12-01). Phase 3 results are below and in ADR-019. Remaining work is listed under Next moves. Decision record: ADR-018 (proposed) in
[DECISIONS.md](DECISIONS.md). It would supersede ADR-002 (iced) once the spike passes.

## Why

The Windows 11 Mica theme cannot show through the iced window. iced's wgpu swapchain on Windows
composites a transparent client as white (DX12, Vulkan) or black (OpenGL), and iced does not expose
the Windows window style that the DirectComposition path needs. See ADR-017 in
[DECISIONS.md](DECISIONS.md). GPUI is built for this: it uses its own Win32 and DirectX windowing and
exposes window background appearance as an API.

## What is verified and what is not

Verified from primary sources on 2026-12-01:
- The published `gpui` crate on crates.io is 0.2.2 (2025-10-22), Apache-2.0, edition 2024, pre-1.0
  with breaking changes. Its README still says "macOS or Linux". Treat the crates.io release as stale.
- The current GPUI README (Zed monorepo, `crates/gpui`) declares Windows supported: Win32 for
  windowing, DirectWrite for text, and no extra features needed.
- Issue zed-industries/zed#67282 (open, opened 2026-11-21): `WindowBackgroundAppearance::Blurred`
  is undone by DWM on Windows 11 when the window uses a DirectComposition swapchain. It reports the
  match arms Opaque, Transparent, Blurred, MicaBackdrop and MicaAltBackdrop. It does not say Mica is
  affected. Its analysis is unconfirmed and not reproduced in the thread.

Not verified (the spike must check these):
- That `WindowBackgroundAppearance::MicaBackdrop` in the current Zed source shows Mica through the
  client area and the title bar on this machine. This is the go/no-go test.
- That the Windows renderer is Direct3D 11 with DirectComposition. Only the issue reporter says so.
- The GPUI text path: Source Sans Pro loading, CJK and Vietnamese fallback, and DirectWrite metrics.
- That the monorepo license is Apache-2.0 for the `gpui` crate. The crates.io manifest says so; check
  the monorepo before depending on it.

## The main risk: how GPUI is depended on

The crates.io release is too old for Windows. The current code is in the Zed monorepo, so the app
would depend on it through a git dependency pinned to one commit. Upgrades then mean moving that pin
and fixing API changes, because GPUI has no stable API. Decide the pin policy before Phase 1.

## Phases

### Phase 0: spike and go/no-go (small)
A new crate `rust/gpui-spike` (removed in Phase 4):
1. Depend on GPUI through a pinned git revision, and build it on this machine. Record the build time
   and any missing tools. The local toolchain is Rust 1.99.1 with the MSVC linker and Windows Kits.
2. Open one 800x480 window with `WindowBackgroundAppearance::MicaBackdrop`. Capture the whole window,
   including the title bar, with the same DPI-aware method used for the iced screenshots. Pass only
   if the Mica material shows through the client and the title bar matches it.
3. Render Source Sans Pro, a CJK drive name, and a Vietnamese name. Check glyphs and widths.
4. Render one SVG icon from `rust/app/assets`.
5. Run the same window with `Blurred` to check whether #67282 reproduces here.
Go: MicaBackdrop works and the build succeeds. No-go: stop, and the next choice is the iced fork
(ADR-017, option 1) or a different toolkit. Decide before Phase 1.

### Phase 0 result (2026-12-01): go

Spike: `rust/gpui-spike`, pinned to Zed commit `9a1128236c49bf49e3e866be655f129838ab6e7c`, built on
Rust 1.100.0 (`rust-toolchain.toml`, the toolchain Zed pins). Build: passes. Rust 1.99.1 fails on an
unstable std API used by `gpui_macros`, so the toolchain pin is required.

Measured on this machine (window 800x480, Windows 11, dark system apps):
- Mica: the client and the title bar both sample `#202020`. Opaque renders the client `#FFFFFF`. Pass.
  Caveat: the wallpaper behind this machine is flat, so Mica looks like a solid dark colour here. The
  check that it is Mica is the material being wallpaper-based; a window moved over a varied backdrop
  would show it more clearly.
- Transparent: the desktop shows through the client. The alpha path works.
- Blurred: the client is `#272B33` and the title bar `#2B2B2B`, a visible seam. Consistent with the
  Blurred problem in issue #67282. Not used.
- Text: Source Sans Pro, Chinese, Vietnamese and Japanese names render correctly.
- SVG: `icons/image.svg` renders through GPUI's `AssetSource`.

Gaps found while setting up: the monorepo's `[patch.crates-io]` is not inherited, so the spike copies
calloop, async-task and async-process. Re-check that list on every pin change.

### Phase 1: architecture (no screens yet)
- Keep the engine unchanged: `win.rs`, `sink.rs`, `source.rs`, `job.rs`, `settings.rs`, `main.rs`
  (the CLI). Its 20 tests and its drive results stay the reference (ADR-004).
- New crate `rust/app` UI modules replace `ui.rs`. State is a GPUI entity holding the same fields as
  today's `App` (image, disks, selected, job, dialog, screen, settings flags).
- Polling: a GPUI timer task replaces the iced subscription (150 ms while a job runs), and calls
  `cx.notify()` so the job's atomics show up on screen.
- Messages become methods on the entity, or GPUI actions where a keyboard shortcut is wanted.
- Window: `WindowOptions` with the background appearance from the theme setting. The Etcher theme is
  opaque; the Windows theme is `MicaBackdrop` (and the title bar colour follows the light or dark mode).
- Keep the preview harness idea: an env var (`ETCHERUST_PREVIEW`) selects a state with a fake job or
  dialog. It must not list disks or write, and it stays out of normal builds (a cargo feature).

### Phase 2: screen parity
Port in the same order as the iced work, checking each against the original screenshot and the
source in `lib/gui/app`:
1. Header and the three steps, with the same geometry (200 px steps, 120 px lines, 55 px margins).
2. Source flows, Change and Cancel links, names cut with `middle_ellipsis(name, 20)`, sizes from
   `human_bytes`.
3. Progress block: status strings, Cancel and Skip, speed and ETA.
4. Finish page.
5. Dialogs: Attention, large drive (over 128 GB), Use Image URL (not built: says so), drive table,
   Settings with the Etcher and Windows themes and the light mode switch.
6. Light mode, and the theme switch on a running window.

### Phase 3: verification
- Unit tests for the pure helpers (ported from the iced code) and the state transitions.
- Engine tests unchanged.
- Preview screenshots for each state, compared by eye with the original and the iced screenshots.
- A real write only with the user's explicit yes (it erases a drive).

### Phase 4: cleanup
Remove the iced dependency and its code, update the README (status, screenshots, build notes), mark
ADR-002 superseded by ADR-018, and move the iced screenshots out of `docs/images`.

## Things that can make this longer than it looks
- GPUI is pre-1.0 with breaking changes. Budget for API fixes on every pin change.
- Text layout will not match iced pixel for pixel. Expect tuning of sizes and spacing in Phase 2.
- The Blurred bug (#67282) is open. If Mica also breaks, the Windows theme has no fallback.
- Accessibility: GPUI integrates AccessKit, but the app's ADR-011 says it is not required at launch.
- Build time and the size of the dependency tree will grow. Measure in Phase 0.

## Open questions for the user
1. Pin policy: pin GPUI to a Zed commit and update by hand, or track a tagged release once one exists?
2. Is a no-go in Phase 0 acceptable, with the iced fork as the fallback?
3. Keep the iced version in the repo until the GPUI version reaches parity, or remove it at the start?

## Phase 1 and 2 status (2026-12-01)

Built, in `rust/engine` (the shared engine) and `rust/app` (the GPUI app, `etcherust`; it was
`rust/gpui-app` until Phase 4):
- `rust/engine`: the five engine modules moved out of the iced app. The iced app now uses it
  (`rust/app` builds and its 7 UI tests pass). The engine's 13 tests pass. The `preview` feature moved
  with it.
- `rust/app` (then `rust/gpui-app`): the window (800x480, not resizable, title "Etcherust"), the state (`app.rs`, the
  same fields and rules as the iced `App`), the palette (`theme.rs`), the asset source (`assets.rs`), the
  formatting helpers (`format.rs`, 3 tests), and the UI (`ui/mod.rs` header and widgets, `ui/steps.rs`
  main screen, progress, finish page, `ui/dialogs.rs` dialogs). 4 tests pass; no warnings.
- Themes: the Etcher theme is opaque (dark, or light with the Light mode switch). The Windows theme is
  `MicaBackdrop`; its text follows the system's app mode. Switching the theme on a running window works
  (the settings click sets the background; sampled: `#27282C` opaque, `#11100F` Mica, both under the
  dim layer).
- Preview: `cargo run --features preview` with `ETCHERUST_PREVIEW` set to idle, starting, flashing,
  validating, finishing, done, skipped, attention, large, url, picker or settings (and `ETCHERUST_PREVIEW_IMAGE`,
  `ETCHERUST_PREVIEW_WINDOWS`, `ETCHERUST_PREVIEW_LIGHT`). It never lists disks or writes.

Verified by screenshot: the main screen, progress, finish, the Attention, large-drive, URL and picker
dialogs, Settings, light mode, and the Windows theme (title bar and client both `#202020`).

Lessons that changed the design:
- GPUI draws `svg()` as a single-colour mask: the colour is the element's `text_color`, and the element
  needs an explicit one. The wordmark is multi-colour, so it is drawn with `img()` from SVG bytes.
- The asset source serves SVGs by path; the path carries the colour for the icon mask.

Open items for Phase 2 (not blocking the next phase):
- The finish page sits about 20 px lower than the iced version; the spacing needs tuning.
- Drive device names (SetupAPI), the URL download, Clone drive, and the Authentication and Recent
  entries are not built, as in the iced app. Clone drive and the URL dialog show a notice.
- The real write from the GPUI app is not tested (it erases a drive; needs an explicit yes).

Phase 3 (verification) and Phase 4 (cleanup, removing iced) follow. The iced app stays until the user
signs off on parity (decision 3 in this plan).

## Next moves (planned 2026-12-01; done, see the Phase 3 and 4 results above)

Work that needs no approval, in this order:
1. Finish page spacing: tune the vertical offset (about 20 px low against the iced version).
2. Drive device names (SetupAPI): read the device description the original shows, for example
   "UFD 2.0 Silicon-Power4G USB Device". First check rust/research/drive-io.md for the property it names.
3. State tests for the GPUI app: flash, cancel, skip, retry, cancel attention, large-drive decision,
   flash another. Unit-test the rules in app.rs, as the iced app's tests do.
4. Check the Windows theme on a varied wallpaper, and the switch back to the Etcher theme, which has
   been checked only one way.
5. Phase 3 visual pass: compare each state with the original screenshots side by side.

Needs the user's decision first:
A. A real write from the GPUI app. It erases a drive, so it needs a yes and the drive and image to use.
B. Build now, or defer: download from a URL, and Clone drive. Both are notices in the GPUI app today.
C. Phase 4 timing. Removing iced needs the user's sign-off on parity. Before removing rust/app, move its
   command line (`etcherust list` and `write`) into a crate that does not depend on iced, since the CLI
   lives in rust/app/src/main.rs.

Phase 4 steps, once signed off: delete rust/app's UI (ui.rs, mica.rs, the iced dependency), move the CLI,
delete rust/spike-iced, mark ADR-002 superseded in DECISIONS.md, and update MAP.md and the README status.


## Phase 3 and 4 results (2026-12-01)

Phase 3 (verification):
- Device names: SetupAPI friendly names. The 4 GB stick reads "UFD 2.0 Silicon-Power4G USB Device".
- State tests: 9 normal, 14 with `--features preview`. The large-drive check is a method and is tested.
- Finish page: centred and spaced to the iced version's measurements; checked on screen.
- Real write on the 4 GB stick (disk 4), driven by clicks:
  - Cancel during the write: the write stopped and Flash! returned, with the image and drive still selected.
  - Full write: Flash Completed!. An independent SHA-256 of the stick's first 315 MB matches the image.
  - Skip during validation: "Validation has been skipped".
- Windows theme: the switch works on the running window in both directions (`#11100F` Mica, `#27282C`
  Etcher, under the dim layer). Not checked on a busy wallpaper: the test wallpaper is flat.

Phase 4 (cleanup):
- The iced app is removed. `rust/app` is now the GPUI app, `etcherust`, and keeps the CLI (`list`, `write`).
- The iced spike and the Phase 0 spike are removed. rust/engine, shared-rs and utils-rs stay.
- This branch is master.

Open after Phase 4:
- Flash from URL, Clone drive, the URL dialog's Authentication and Recent entries.
- The featured-project panel the original shows while flashing.
- Mica on a busy wallpaper.
- xz and zip extraction tests.
- A write of the 2.5 GB Raspberry Pi image through the GPUI app (the engine is the same one the CLI used).
- Light mode under the Windows theme has no effect, by design: the theme follows the system's app mode.
