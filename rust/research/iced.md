# Research: iced as the GUI toolkit (ADR-002)

Date: 2026-11-30. Scope: whether iced can carry Etcher's UI (wizard flow, drive table, progress,
modal dialogs, file picker, i18n with CJK and other scripts) on Windows, macOS and Linux.

## Verified from primary sources

- **License: MIT.** https://github.com/iced-rs/iced (sidebar link to LICENSE).
- **Latest release seen: 0.14.0, 2025-12-07.** https://github.com/iced-rs/iced/releases and
  https://github.com/iced-rs/iced/blob/master/CHANGELOG.md. https://docs.rs/iced also shows 0.14.0.
  Re-check for newer releases before pinning: the reading was made from these pages on 2026-11-30 and
  may not show every release after 0.14.0.
- **Stability: "Iced is currently experimental software."** https://github.com/iced-rs/iced
  This is the project's own statement. The API changes between minor versions, so the version must be
  pinned and the UI kept behind a thin layer (ADR-002).
- **0.14.0 notes include input-method (IME) support and variable text size for the preedit IME
  window.** https://github.com/iced-rs/iced/releases. Relevant to CJK input; not yet tested here.

## Not stated on the pages read (must be tested in the spike)

- Accessibility (AccessKit, screen readers): not stated on the upstream pages.
- Font fallback for CJK and other scripts: not stated on the pages read. The CHANGELOG has a 0.10.0
  "font fallback" entry that was not read in full.
- Right-to-left text: not stated.

## Accessibility: forks, not upstream

- A search found forks that wire iced to AccessKit (Plushie's iced branch `v0.14.0-a11y-accesskit`,
  and `toddy-iced`). Their docs are self-reported; no evidence that the work is merged into upstream
  iced. https://docs.rs/crate/toddy-iced/0.6.2 and https://hexdocs.pm/plushie/accessibility.html
- An old upstream issue (iced #552) describes AccessKit as Windows-only, with text-editing gaps.
  https://git.tdem.in/iced-rs/iced/issues/552 (undated; may be out of date).
- AccessKit itself: https://github.com/AccessKit/accesskit. Its docs say the Linux adapter is not yet
  fully usable with the Orca screen reader.

**Consequence:** upstream iced cannot yet be assumed to be accessible to screen readers. Etcher's
current UI is Electron/Chromium, which has screen-reader support. The user decided screen-reader
support is not required at launch (ADR-011 in DECISIONS.md), so this is a recorded regression.

## Spike result (Phase 0, rust/spike-iced, pinned iced =0.14.0 with the tokio feature)

- Builds on Windows with `cargo build` (15.7 s incremental after the first build).
- Runs for 10 s without crashing.
- **Drive-selection screen, verified by screenshot:** CJK names (闪迪 U盘, ドラゴンクエスト SD)
  and accented Latin and Vietnamese (Café Stick Été, Tháng Mười USB) render correctly with the
  default font on Windows. Font fallback works here; macOS and Linux are untested.
- **Flashing (progress) screen: verified by the user (manual check, 2026-11-30).** Selecting a drive,
  clicking Flash, and watching the progress bar behaved as described. The drives are emulated, not
  real. The earlier note on the automated attempts follows.
- Earlier, before the manual check: the first automated attempt clicked on the browser
  window instead of the spike (a mistake; the clicks hit whatever was under those coordinates). A
  second attempt checked the foreground window first and aborted, since Windows would not bring the
  spike to the front, so no clicks were sent. Needs a manual check: run `rust/spike-iced` and click a
  drive and Flash.
- Not tested: screen readers (not required, ADR-011), right-to-left text, macOS and Linux builds.

## Limits of this reading

- The releases page and the CHANGELOG were read only in part, so later sections came from summaries
  and are not checked.
- Upstream accessibility status could have changed since the sources were indexed.
