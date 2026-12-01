# Decisions: etcherust to pure Rust

Numbered in order, never renumbered. A changed decision gets a new ADR that supersedes the old one.

## ADR-001: Whole app to a pure Rust app, UI included
Status: accepted (2026-11-30)
Context: The repo is an Electron desktop app (`package.json` `main` is `.webpack/main`), not a
library. `rust-anything analyze --whole-app` read it as a library and recommended keeping the UI in
the source language. The user asked for a pure Rust app.
Decision: Rewrite the whole app in Rust, UI included (option a of Q1). No web or TypeScript code
remains at lift. The original stays in the repo as reference until cutover.
Consequences: The largest piece of work. The tool has no desktop-app front door (its front doors
cover CLI, HTTP server and library), so the app shell and the glue are written by hand. Electron
features (auto-update, Sentry, webview, remote) need a Rust replacement each.

## ADR-002: GUI toolkit is iced (0.14.x, pinned)
Status: superseded by ADR-018 (2026-12-01). The iced app was removed in Phase 4 of GPUI_PLAN.md.
Context: Candidates were iced, Slint, egui and GPUI. See [research/iced.md](research/iced.md).
- iced: MIT license (Etcher is Apache-2.0), pure Rust, Elm-style update loop that fits the wizard's
  states. Pre-1.0 and "experimental software" per its README, so the API changes between releases.
- Slint: stable 1.x API, but its own `.slint` markup, and the royalty-free license needs attribution
  and a legal check for an Apache-2.0 project.
- GPUI: official crate's stability and Windows support unconfirmed; ruled out for now.
- egui: weaker for a polished product UI.
Decision: iced, pinned to one minor version. The UI sits behind a thin layer so a version bump is
contained.
Consequences:
- Upstream iced has no confirmed screen-reader (AccessKit) support; forks do. Accessibility is an open
  question (Q7 in MAP.md).
- CJK, RTL and font fallback are untested and must be checked in the spike.
- Re-check the newest iced release before pinning: the research read 0.14.0 as the latest.

## ADR-003: Scope keeps every shipped feature
Status: accepted (2026-11-30, user accepted the default); superseded in part by ADR-009 and ADR-010
Context: The app ships flashing, verification, drive detection, elevation, auto-update, error
reporting, i18n and settings on Windows, macOS and Linux.
Decision: Port every shipped feature. Nothing is dropped. Any drop is a later, separate ADR.
Consequences: Every Electron feature needs a Rust replacement, not a removal (see the dependency
list in MAP.md).

## ADR-004: Equivalence bar is the drive result, not the pixels
Status: accepted (2026-11-30, user accepted the default)
Context: A GUI cannot be compared byte for byte, but the app's real job is writing and verifying a
drive.
Decision: The bytes written to and verified on the drive, the error text, and the settings file must
match the original. Pixels and layout are not compared; the UI is checked by hand.
Consequences: Recorded cases cover the drive, error and settings behavior. UI checks are manual and
need a checklist.

## ADR-005: Compatibility: settings, locales, CLI flags and environment variables unchanged
Status: accepted (2026-11-30, user accepted the default)
Context: Existing users have settings files and translations; scripts may call the CLI.
Decision: The settings file format and location, the locale files in `lib/gui/app/i18n/`, CLI flags
and environment variables keep their current names and meaning.
Consequences: The Rust app reads the same files. Any change to them needs a new ADR.

## ADR-006: Targets: Windows, macOS and Linux with the current packaging
Status: accepted (2026-11-30, user accepted the default)
Context: `forge.config.ts` defines the current packaging for the three platforms.
Decision: Build and package for the same three platforms and formats. The minimum Rust version is
set during setup, not here.
Consequences: Each platform needs a CI build and a packaging step in the Rust tooling.

## ADR-007: Cutover runs the Rust app beside the original first
Status: accepted (2026-11-30, user accepted the default)
Context: A desktop app that writes drives cannot be rolled back easily if it fails.
Decision: Run the Rust app beside the original behind a switch. Cut over only when the user approves.
The original stays in the repo as reference until then.
Consequences: Two builds exist during the port. The switch needs a design during the first unit.

## ADR-009: Error reporting is removed
Status: accepted (2026-11-30, user decision on Q10)
Context: The Electron app reports errors through `@sentry/electron`. ADR-003 kept every feature.
Decision: The Rust app has no error reporting. Sentry is not ported, and no Rust Sentry SDK is added.
This supersedes ADR-003 for error reporting only.
Consequences: Crashes and errors in the Rust app are not reported anywhere. The Electron original
keeps Sentry until cutover. Any privacy text or docs that mention Sentry need an update before
cutover (not yet checked).

## ADR-010: Auto-update is out of scope for this round
Status: accepted (2026-11-30, user decision on Q9)
Context: The Electron app updates itself through `electron-updater`. ADR-003 kept every feature.
Decision: Auto-update is not ported in this round. It is not dropped for good: a later round decides
it. This supersedes ADR-003 for auto-update only.
Consequences: The Rust build does not update itself in this round. Users rely on the original app
until a later round covers updates.

## ADR-011: Screen-reader support is not required at launch
Status: accepted (2026-11-30, user decision on Q7; overrides the recommendation in the reply)
Context: Upstream iced does not confirm screen-reader support (see research/iced.md). The Electron app
has it today.
Decision: The launch build does not have to support screen readers. The spike does not need to test
them, and the cutover does not wait on them.
Consequences: This is a regression from the current app for screen-reader users. It is recorded here
so it is visible. Revisit before any wider release.

## ADR-012: The flashing engine is ported to Rust, not replaced by a crate
Status: accepted (2026-11-30, the engineering choice from Phase 1 research; no crate covers the
engine, see research/etcher-sdk.md)
Context: `etcher-sdk@10.0.0` does the write, verify, decompression and device work. No Rust crate
covers the whole engine. Parts have crates: `flate2`, `zip`, `xz2`, `bzip2`, `xxhash-rust`.
Decision: Port the engine's parts to Rust. Use crates for decompression and hashing. Write the device
and write-verify layers ourselves, with recorded cases and the safety tests first.
Consequences: The largest technical unit. Phase 3 depends on it. The dmg format and the USB boot and
WinUSB adapters have no crate and need their own research.

## ADR-013: Drive listing is our own per-platform code behind one trait
Status: accepted (2026-11-30, the engineering choice from Phase 1 research)
Context: No crate was found with current maintenance for all three platforms (research/drive-io.md).
Decision: Write enumeration per platform behind one trait. A crate may replace one platform later
without changing the callers.
Consequences: Three implementations to test. The drivelist commands per platform are still to be read.

## ADR-014: Windows-only local dev build, unsigned, for now
Status: accepted (2026-11-30, user decision: no access to the signing certificates; run the dev version on Windows only)
Context: The original signs its builds with balena.io's certificates (Apple Developer ID and notarization, DigiCert cloud signing for Windows; `docs/PUBLISHING.md`). The user does not have access to them, and a fork must not sign with balena's certificates.
Decision: Until the user gets their own certificates, the Rust app is built and run on Windows only, as an unsigned dev build. macOS and Linux builds and all signed releases are deferred. This supersedes ADR-006 for targets and Phase 5 for signing.
Consequences: Phase 5 is reduced to an unsigned Windows dev build. The dev build cannot flash real drives until Phase 3 is done. Signed releases need a separate decision and the user's own certificates.

## ADR-015: Windows only for now; priority is a working local version with a polished UI
Status: accepted (2026-11-30, user decision)
Context: The user has no access to the signing certificates (ADR-014) and wants a working version running on this Windows machine, with a polished UI, before anything else.
Decision: macOS and Linux are out of scope for now. The plan is Windows-first: drive scanning, writing, verifying and the iced UI for Windows. Work is ordered so that a Windows build that flashes a real drive comes first, and the UI is polished on that build. Deferred, not dropped: macOS, Linux, signed releases, auto-update (ADR-010), screen-reader support (ADR-011).
Consequences: The Linux listing research and the macOS paths are paused. The dmg source format is kept in the plan but comes after the Windows write path. ADR-006 (targets) is superseded for now.

## ADR-008: Shape is a desktop app with a Rust shell
Status: accepted (2026-11-30, the working reading stated in the reply; user accepted all defaults)
Context: The tool's front doors cover CLI, HTTP server and library. The app is an Electron desktop
app (`package.json` `main` is `.webpack/main`).
Decision: Treat the app as a desktop app. The Rust shell owns the window and the entry point, built by
hand because the tool has no desktop front door.
Consequences: The fallback-to-original front door does not apply as written. Its design is part of
the first unit's plan.

## ADR-016: The Windows main screen matches the original's v2.1.9 main screen
Status: accepted (2026-12-01, user request: "look exactly like the original version"). Supersedes ADR-004 for the UI only. ADR-004's bar for the drive result still holds.
Context: ADR-004 said pixels are not compared. The user now wants the Windows app to look like the original. The reference is the original's source (`lib/gui/app/theme.ts`, `pages/main/MainPage.tsx`, `pages/main/Flash.tsx`, `components/source-selector/`, `components/target-selector/target-selector-button.tsx`, `utils/middle-ellipsis.ts`) and a screenshot of the original's main screen (`docs/images/original-main.png`).
Decision: The main screen follows the original: the theme colours, Source Sans Pro, the header with the balenaEtcher title, three 200px steps with centres at about 158, 398 and 632 of the 800px window, 120px step lines, names cut with `middleEllipsis(name, 20)`, sizes in `prettyBytes` form ("2.52 GB"), link-style Change and Cancel (Cancel clears the image, as `deselectImage` does), and grey details text. The drive name is the device name read from the storage descriptor. Screens still to match, each in its own step: the drive picker's full layout, progress, finish, warning and error dialogs, and the source URL dialog.
Consequences:
- The check is by screenshot on the same display scale, not by pixel diff. The captured main screens are within a few pixels of the original's on the step centres, lines, names and buttons; they are not identical.
- The original's drive name is the Windows device description (for example "UFD 2.0 Silicon-Power4G USB Device"). The Rust app reads the product name from the storage descriptor, so names still differ. Matching them needs the device description from SetupAPI; not done yet.
- Settings and Help icons are Lucide icons (ISC), not Font Awesome, so they are close to but not the same as the original's.
- Addendum (2026-12-01): the idle source step shows the original's three flows (Flash from file, Flash from URL, Clone drive). Only Flash from file is built. The other two are shown but press to a notice, so no button is silently dead.
- Addendum (2026-12-01, progress screen): the progress block follows the original's ProgressButton: status line (Starting..., Flashing..., Validating..., Finishing... at 100%), the position in the stage colour, a Cancel link while writing or Skip while validating, and a 12px bar. Cancel stops the write or verify and returns the Flash! button; Skip stops verification and the result says "Validation has been skipped". Both are tested in the engine. Checking the screen by eye needs a real write to a drive, which has not been done without the user's go-ahead.
- Addendum (2026-12-01, dialogs and finish page): the dialogs are overlay cards over the main screen, as the original's Modal is: Attention (SmallModal, 400px, Retry or Cancel; Cancel clears the targets), the large-drive warning (over 128 GB, the original's LARGE_DRIVE_SIZE; Yes I'm sure or Change target), Use Image URL (input and OK; the download is not built), the drive table, and Settings. The finish page replaces the main screen under the header, with the result, the successful count, the average speed and Flash another (which keeps the image, as restart() does). Settings keeps a Light mode switch that the original does not have. Error-reporting and auto-update toggles are not in this build (ADR-009, ADR-010).
- Screenshot preview: `cargo run --features preview` with ETCHER_PREVIEW set to one of starting, flashing, validating, finishing, done, skipped, attention, large, url, picker, settings (and ETCHER_PREVIEW_IMAGE for the image's name) shows that state with a fake job or dialog. It does not list disks or write anything. It is off in normal builds.

## ADR-017: Windows 11 Mica theme (blocked on the renderer, 2026-12-01)
Status: superseded by ADR-018 (2026-12-01): the Mica theme works in the GPUI app. The iced attempt is kept here as the record of why.
Context: The user asked for a Windows theme that uses Mica, switchable with Etcher's theme in Settings.
Findings (measured on this machine, Windows 11 26300):
- DWM accepts the Mica request (DWMWA_SYSTEMBACKDROP_TYPE returns S_OK). The title bar takes the
  dark title colour the app asks for.
- The client area does not show the backdrop. The swapchain is transparent (iced picks PreMultiplied
  alpha on Vulkan, DX12 offers only Opaque for a window handle), and winit's blur-behind region was
  disabled as a test. The client still renders white under DX12 and Vulkan, and black under OpenGL.
- iced 0.14 does not expose winit's no_redirection_bitmap option, so that route needs an iced or
  winit change.
Decision: keep the code, leave the switch off, and show the Windows theme as unavailable in Settings.
Options to finish it, pending the user's choice: (a) a DirectComposition visual for the wgpu surface
(needs a fork of iced_wgpu/iced_winit); (b) WS_EX_NOREDIRECTIONBITMAP at window creation, also a
fork; (c) Mica on the title bar only, with a client colour tuned to look like it (not the material).
Consequences: the Windows theme does not work yet. Mica code in src/mica.rs is unused until enabled.
- Addendum (2026-12-01, DirectComposition test): wgpu 27 has a DX12 swapchain made from a DirectComposition visual (Dx12SwapchainKind::DxgiFromVisual, selected with WGPU_DX12_PRESENTATION_SYSTEM=visual) that its docs say supports transparent windows. With that set, and winit's blur-behind region turned off, the client renders black instead of white. Mica still does not show through. Not yet tried: setting the presentation system in code before the window is created, and a wgpu backend change for the whole app. The switch stays off.
- Addendum (2026-12-01, in-code DirectComposition test): setting WGPU_BACKEND=dx12 and WGPU_DX12_PRESENTATION_SYSTEM=visual in main() before iced creates the GPU instance gives the same result as setting them from outside: the client is black. With a half-transparent clear colour, the desktop shows through only outside the window, so the client is opaque to DWM. Adding WS_EX_NOREDIRECTIONBITMAP to the existing window at runtime did not change it: the redirection surface is set up at window creation. iced 0.14 does not pass winit's no_redirection_bitmap option, so the next step needs a Windows option in iced_core and iced_winit (a vendored patch), or a move to GPUI. Experiment switches removed; WINDOWS_THEME_AVAILABLE stays false.

## ADR-018: GPUI for the Windows UI (accepted 2026-12-01)
Status: accepted for Phase 1. Phase 0 passed: the Mica client matches the title bar, and the build works on Rust 1.100.0. The decision is to pin one Zed commit (9a1128236c49bf49e3e866be655f129838ab6e7c), keep the iced code until parity, and fall back to the iced fork (ADR-017, option 1) if a later phase fails. Supersedes ADR-002 once Phase 4 is done.
Context: ADR-017. The iced window cannot show the Mica backdrop through the client on Windows with the current wgpu and winit code.
Decision (proposed): rewrite the UI in GPUI, pinned to one Zed monorepo revision, and keep the engine (win.rs, sink.rs, source.rs, job.rs, settings.rs) as it is.
Consequences: a pre-1.0 toolkit with breaking changes, and a git dependency on the Zed monorepo, since the crates.io release is 0.2.2 from October 2025. The Windows GPUI path is young; issue zed-industries/zed#67282 is open against its Blurred mode. See the plan for the risks and the phases.
- Addendum (2026-12-01, Phases 1 and 2): the engine moved to rust/engine, shared by the iced app and the GPUI app (rust/gpui-app). GPUI draws SVG as a single-colour mask, so icons take their colour from text_color; the multi-colour wordmark is drawn with img(). Under the Windows theme the text follows the system's app mode. The iced app stays until the user signs off on parity.

## ADR-019: Phase 3 results, the branch becomes master, and the iced app is removed (2026-12-01)
Status: accepted (user decision: "finish phase 3, then remove iced, make GPUI the choice, make this branch main").
Context: GPUI_PLAN.md phases 0 to 2 were done. Phase 3 needed the state tests, the device names and a
real write. The user approved writes to the 4 GB USB stick (disk 4, the only target the app offers).
Decision:
- Drive names come from SetupAPI (SPDRP_FRIENDLYNAME, with SPDRP_DEVICEDESC as the fallback), matched to
  each disk by IOCTL_STORAGE_GET_DEVICE_NUMBER. The stick reads "UFD 2.0 Silicon-Power4G USB Device", the
  name the original shows.
- Phase 3 tests: 9 GPUI state and palette tests (14 with the preview feature, which adds the job-state
  tests) and the engine's 13. The finish page was tuned against the iced version's measurements.
- Real write on disk 4 (GUI, driven by clicks): cancel during the write returns to Flash!; a full write
  reaches Flash Completed!; a write with Skip during validation reaches "Validation has been skipped".
  An independent SHA-256 of the stick's first 315 MB matches the image.
- Phase 4: rust/app (the iced app) is replaced by the GPUI app, which keeps the CLI (list, write). The
  iced spike and the Phase 0 spike are removed. rust/engine, rust/shared-rs and rust/utils-rs stay.
- This branch becomes master (fast-forward; master was an ancestor of rust-rewrite-plan).
Consequences:
- Not verified: Mica on a busy wallpaper; xz and zip extraction tests; a write of the 2.5 GB Raspberry Pi
  image through the GPUI app (the iced CLI did it earlier; the engine is the same).
- Still to build: Flash from URL, Clone drive, the URL dialog's Authentication and Recent entries, and the
  featured-project panel.
- The Windows theme in the user's settings was set during the switch test and left on (windowsTheme: true).

## ADR-020: The app is driven headlessly by agents (2026-12-01)
Status: accepted (user requirement; recorded as a rule in rust/RULES.md through the rust-anything rules tool).
Context: The app must be usable by agents with no window. The rust-anything rules did not cover it.
Decision: Every action the window takes is a command: drives, image inspect, write (with progress events,
and cancel and skip on stdin), settings get and set, version. Output is JSON with --json, one object per line;
exit codes are fixed (CLI.md). The window and the command line share rust/engine.
Consequences: rust/app/CLI.md is the contract. Changing an event field or an exit code is a breaking change
and needs a new ADR.

