# Feature list

What the Rust app does, what it still needs, and what Rufus (https://github.com/pbatard/rufus) does
that we might add. Status is as of 2026-12-01 and is checked against the code in `rust/app` and
`rust/engine`.

Status values: **Have** (built and tested), **Partial** (built, with a limit noted), **Gap** (planned or
wanted), **Not planned** (out of scope for an image flasher, with the reason).

Priority: **P1** next, **P2** after P1, **Later**, or blank when the item is not planned.

Sources: "Etcher" means the original app (`lib/`); "Rufus" means the items found in the Rufus README and
wiki. The Rufus FAQ was read only in part, so items marked FAQ are from its summary.

## Writing and verification

| Feature | From | Status | Priority | Notes |
| --- | --- | --- | --- | --- |
| Write a disk image to a drive | Etcher, Rufus | Have | | Raw, gz, xz, bz2 and zip (ZIP: first image inside). |
| Verify the drive by reading it back | Etcher, Rufus | Have | | xxHash of the image, compared with the drive. |
| Skip the read-back check | Etcher | Have | | `skip` on stdin, or `--skip-validation`. |
| Cancel a write | Etcher | Have | | Leaves the drive partly written. |
| Bad-blocks check | Rufus | Gap | P1 | Read or write-and-read test, reporting bad sectors. Also catches fake flash drives (a drive that reports more capacity than it has). |
| Fake-capacity detection | Rufus | Gap | P1 | Part of the bad-blocks check: write a pattern past the reported size and read it back. |
| Image checksum (MD5, SHA-1, SHA-256, SHA-512) | Rufus | Gap | P1 | Show the hash of the chosen image, and compare with a checksum file if one is given. |
| Create an image from a drive (backup) | Rufus | Gap | P2 | Pairs with "Clone drive" (which is not built). Rufus writes raw, VHD and VHDX. |
| Compressed images beyond the current list (.Z, .lzma) | Rufus | Gap | Later | Rufus supports both; we support gz, xz, bz2 and zip. |

## Drive selection and safety

| Feature | From | Status | Priority | Notes |
| --- | --- | --- | --- | --- |
| Only removable, non-system drives are targets | Rufus (default), Etcher | Have | | The system drive and non-removable drives are refused in the window and the CLI. |
| Show USB hard drives (advanced option) | Rufus | Gap | P2 | Off by default, behind an advanced setting with a warning. |
| Show system drives, greyed out with a warning | Etcher | Gap | P2 | The original shows them and warns; we hide them. Decide whether to match. |
| Refresh the drive list while the table is open | Etcher | Gap | P1 | Plugging a stick in while the table is open does not show it yet. |
| Large-drive warning (over 128 GB) | Etcher | Have | | "Yes, I'm sure" or "Change target". |
| Warn when the image looks like a Windows image | Etcher | Gap | P1 | The original shows "Possible Windows image detected" and suggests Rufus for those. The strings are in `lib/gui/app/i18n/en.ts`. |
| Warn when the image has no partition table | Etcher | Gap | P1 | The original's "missing partition table" warning. |
| Drive too small for the image | Etcher | Gap | P1 | The original refuses a drive smaller than the image. Check whether our engine refuses it too. |
| Refuse a target that holds the image | Etcher | Gap | P2 | The original warns when the chosen drive contains the source image. |

## Image handling

| Feature | From | Status | Priority | Notes |
| --- | --- | --- | --- | --- |
| Choose an image from a file picker | Etcher, Rufus | Have | | Disk image extensions only. |
| Download an image from a URL | Etcher | Gap | P1 | Not built. The URL box shows a notice. |
| Verify a download's checksum or signature before writing | Rufus | Gap | P1 | Needed with the URL flow. Rufus checks a hash database and signed downloads. |
| Download official Windows and UEFI Shell ISOs | Rufus | Gap | Later | Needs Microsoft's download flow. Rufus uses a signature-checked PowerShell script. |
| Drag and drop an image onto the window | Etcher | Gap | P2 | The original accepts a dropped file. |

## Boot and filesystem options (out of scope for now)

| Feature | From | Status | Priority | Notes |
| --- | --- | --- | --- | --- |
| Make a bootable Windows, Linux or DOS drive with boot loaders | Rufus | Not planned | | Etcher writes an image as it is; boot loaders are the image's job. |
| Format a drive with FAT32, exFAT, NTFS, UDF, ReFS | Rufus | Not planned | | Etcher does not format. Reconsider if the app becomes a general drive tool. |
| Persistent Linux partition | Rufus | Not planned | | Needs a filesystem and boot setup. |
| Windows To Go | Rufus | Not planned | | Needs Windows installation and a host check. |
| Windows 11 installation drive without TPM or Secure Boot | Rufus | Not planned | | Modifies Windows setup. |
| Windows user-experience and OOBE settings | Rufus | Not planned | | Modifies the Windows image. |
| Multiboot, multiple partitions | Rufus | Not planned | | Rufus lists this as not planned. |

## Interface, settings and language

| Feature | From | Status | Priority | Notes |
| --- | --- | --- | --- | --- |
| Etcher and Windows (Mica) themes, light mode | Etcher (light), new (Mica) | Have | | The Windows theme needs Windows 11 22H2 or later. |
| Settings file shared with the original | Etcher | Have | | `%APPDATA%\balenaEtcher\config.json` (ADR-005). |
| Help button opens the user guide | Etcher | Have | | Opens `docs/RUST-APP.md`. |
| Translations (en, zh-CN, zh-TW now; more later) | Etcher, Rufus (38 languages) | Gap | P1 | ADR-005 keeps the original's locale files in scope. The GPUI app is English only. |
| Advanced mode with extra drive and format options | Rufus | Gap | P2 | Pairs with the USB hard drive option above. |
| Activity log in a file | Rufus | Gap | P1 | Keep a log per write (what was done, where, the result). Helps users and support. |
| Log in the window | Etcher (notices) | Partial | | Notices show in the window; there is no log file yet. |
| Portable mode (settings beside the exe) | Rufus | Gap | Later | A `rufus.ini` beside the exe enables it in Rufus. |
| Keyboard shortcuts for common actions | Etcher, Rufus | Gap | Later | Not in the original. |

## Automation

| Feature | From | Status | Priority | Notes |
| --- | --- | --- | --- | --- |
| Command line with JSON output and stable exit codes | new | Have | | `rust/app/CLI.md`. Every window action is a command. |
| Machine-readable events during a write | new | Have | | `started`, `stage`, `progress`, `done`, `cancelled`, `error`. |
| Refuse to write without `--erase` | new | Have | | Exit code 4. |
| Log file path option for the CLI | new | Gap | P1 | `--log <file>` so an agent can keep the record. |

## Updates, release and trust

| Feature | From | Status | Priority | Notes |
| --- | --- | --- | --- | --- |
| Auto-update | Etcher | Not planned | | Out of scope this round (ADR-010). Rufus's signed-update design is the model to follow later. |
| Opt-in update checks | Rufus | Later | | Only with consent, and signature-checked (Rufus does both). |
| Signed executable (Authenticode) | Rufus, Etcher | Gap | Later | The dev build is unsigned (ADR-014). |
| Reproducible builds and CI-built releases | Rufus | Gap | Later | Our builds run on this machine only. |
| Error reporting | Etcher | Not planned | | Removed (ADR-009). |

## Platform

| Feature | From | Status | Priority | Notes |
| --- | --- | --- | --- | --- |
| Windows | Etcher, Rufus | Have | | Windows 11 is the target of the GPUI app. |
| macOS and Linux | Etcher | Not planned | | Deferred (ADR-015). Rufus does not support them either. |
| Portable build with no installer | Rufus | Later | | Follows from the portable mode item. |

## Next, in order

1. Warnings from the original: Windows image, missing partition table, drive too small, the image on the target.
2. Image checksum (MD5, SHA-1, SHA-256, SHA-512), shown in the window and the CLI.
3. Bad-blocks and fake-capacity check on the drive, as a separate action.
4. Refresh the drive list while the table is open.
5. Activity log file, for the window and the CLI (`--log`).
6. Translations, with the original's locale files.
7. The URL download, with checksum or signature verification.
