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
Status: accepted (2026-11-30); go confirmed by the user after the Phase 0 manual check (2026-11-30)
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
