# Etcher Rust spike (Phase 0)

A UI spike in iced 0.14.0 (pinned). It shows a drive list and a flash progress screen with **fake
drives**. It does not read the system's drives and writes nothing to any disk.

## Run it on Windows

Requires the Rust toolchain (`rustup`), stable.

```sh
cd rust/spike-iced
cargo run
```

Then, in the window:
1. Click a drive. It is marked with ●.
2. Click **Flash**. The screen shows a progress bar that fills to 100%.
3. Click **Done** (or **Cancel** while it runs) to go back.

## What it does not do yet

- It does not flash. The write, verify and drive-scanning code is Phase 3.
- It has no signing or packaging (ADR-014).
- It is Windows-only for now (ADR-014).
