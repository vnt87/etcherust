# Research: settings, translations and elevation

Date: 2026-11-30. Sources are files in this repo, read directly.

## Translations (i18n)

- Library: `i18next` (`lib/gui/app/i18n/README.md`).
- Shipped locales: **three**: `en.ts`, `zh-CN.ts`, `zh-TW.ts` (`lib/gui/app/i18n/`). An earlier note
  said "many languages"; that was wrong. The repo ships English and two Chinese variants.
- The README's steps to add a language: a `xx.ts` file, an import and a `resources` entry in
  `lib/gui/app/i18n.ts`, and a macOS askpass dialog in `lib/shared/catalina-sudo/` (the directory the
  README names; the repo has `lib/shared/sudo/`, so the README is out of date there).
- Compatibility (ADR-005): the locale files keep their format. The Rust side needs a loader that reads
  them, with the same key lookup and the same `zh-CN`/`zh-TW` selection rule (`langParser()`).
- Open for research: a Rust crate that reads i18next's JSON-style resources, or a plain loader.

## Settings

- File: `config.json` in Electron's `userData` directory (`lib/gui/app/models/settings.ts`,
  `getConfigPath`). The file is written with two-space JSON indentation.
- `userData` resolves from the app name. `package.json` sets `name` to `balena-etcher` and
  `productName` to `balenaEtcher`. Electron's docs (https://www.electronjs.org/docs/latest/api/app)
  say `productName` is preferred over `name`, so the folder is `balenaEtcher` under each platform's
  `appData`: `%APPDATA%\balenaEtcher\config.json` (Windows), `~/Library/Application Support/balenaEtcher/config.json`
  (macOS), `$XDG_CONFIG_HOME/balenaEtcher/config.json` or `~/.config/balenaEtcher/config.json` (Linux).
  Confirm by running the original on one machine per platform before the Rust side writes there (ADR-005).
- Read errors fall back to an empty config (`readConfigFile` starts from `'{}'`).

## Elevation (`lib/shared/sudo/`)

- **Linux:** looks for `/usr/bin/kdesudo` or `/usr/bin/pkexec` and spawns it (`linux.ts`).
- **macOS:** an `osascript` askpass dialog with English and Chinese strings
  (`sudo-askpass.osascript-en.js`, `-zh.js`).
- **Windows:** `windows.ts` runs `powershell.exe` with `Start-Process -Verb runAs` (UAC) and a hidden
  window, and passes environment as arguments because `sudo -E` has no Windows equivalent.
- Porting elevation means reproducing the same helper choice and the same prompt text.

## Open

- Electron's exact `userData` folder per platform (above).
- The Windows elevation path (`windows.ts`).
- The renderer's IPC between the UI and the writer process (`lib/util/api.ts`, not read here).
