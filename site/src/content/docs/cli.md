---
title: "Command line"
order: 2
summary: "Every window action as a command, with JSON output, stable exit codes and the event stream."
---

Everything the window does is also a command here. Commands never prompt, and each one exits when it
is done. Agents should use `--json`: every line of output is then one JSON object, and the exit code
says whether the command worked.

```
etcherust                                        open the window (also: etcherust gui)
etcherust drives                                 list the disks (alias: list)
etcherust image inspect <path>                   check an image file (warnings too)
etcherust image checksum <path>                  MD5, SHA-1, SHA-256 and SHA-512 of an image
etcherust write <image|https-url> <disk> --erase [--skip-validation] [--sha256 <hex>] [--log <file>]
etcherust badblocks <disk> --erase [--limit-mib N] [--log <file>]
etcherust settings get [key]                     read settings
etcherust settings set <key> <true|false>        change a setting
etcherust version
etcherust help
```

Add `--json` anywhere on the line. Without it, the output is plain text for people.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Done. For `write`: the drive was written (and verified, unless validation was skipped). |
| 1 | The write or verification failed, or a disk could not be listed. |
| 2 | Bad command line, unknown setting, or bad value. |
| 3 | Cancelled (`cancel` on stdin, or Ctrl+C). |
| 4 | Refused before any write: no `--erase`, no such disk, the disk is not eligible (system drive, or not removable), the disk is too small for the image, or the image is on that disk. |
| 5 | The image is missing, or is not a supported type. |
| 6 | Access denied to the drive. Run from an administrator prompt: the command line does not ask for administrator rights itself (the window does, when it starts). |
| 7 | `badblocks` finished and found bad blocks, or a fake capacity. The check's report is in the `done` event. |

The codes are part of the contract. They do not change between versions.

## Drives

`etcherust drives --json` prints one object per disk:

```json
{"number":4,"path":"\\\\.\\PHYSICALDRIVE4","name":"UFD 2.0 Silicon-Power4G USB Device",
 "size_bytes":4027580416,"removable":true,"system":false,"eligible":true,"reason":null,"volumes":["F:"]}
```

`eligible` is true only for a removable disk that is not the system disk. `reason` says why a disk is
not eligible: `"system drive"` or `"not removable"`. Only eligible disks can be written.

## Image

`etcherust image inspect <path> --json`:

```json
{"path":"win10.img","exists":true,"supported":true,"extension":"img","size_bytes":314572800,
 "has_partition_table":true,"looks_like_windows":true,"warnings":["windows_image"]}
```

`looks_like_windows` is true when the file name contains `windows`, `win7`, `win8`, `win10` or `winxp`
(any case). `has_partition_table` is true when the first sector ends in the MBR signature (0x55 0xAA).
`warnings` lists what the window would warn about, in the window's order: `windows_image`, or else
`missing_partition_table`. A warning does not stop a write.

Supported extensions: bin, bz2, dsk, etch, gz, hddimg, img, iso, raw, rpi-sdimg, sdcard, vhd, wic, xz, zip.

`etcherust image checksum <path> --json` prints the file's digests (lowercase hex), read once:

```json
{"path":"test.img","md5":"8a5b…","sha1":"d3d3…","sha256":"c1d3…","sha512":"ea1f…"}
```

## Write

```
etcherust write <image|https-url> <disk> --erase [--skip-validation] [--sha256 <hex>] --json
```

`--erase` is required: the disk's data is replaced. `--skip-validation` skips the read-back check.

### From a link

Give an `https://` link in place of the image: the image is downloaded first, then written. Only https is
used, and every redirect must also be https; a plain `http://` link is refused with `url_not_https` (exit 5).

The file is saved in `%LOCALAPPDATA%\etcherust\downloads` under its name in the link. It is written under a
`.partial` name and renamed only when complete, so a cut-off download is never used. Downloads happen before the
drive checks that need the file's size, so a download can finish and then be refused as too small for the drive.

Checksums: `--sha256 <64 hex digits>` is checked against the download. Without it, the server's `SHA256SUMS` file
in the same folder is used, when there is one. When neither exists the image is written **not verified**; the
`downloaded` event says so, and the activity log records `verified` or `unverified`. A checksum that does not
match stops the command before anything is erased (`checksum_mismatch`, exit 1). A local image given `--sha256` is
checked the same way before the erase.

Events, before `started`: `stage` (`downloading`, then `checking_download` when a checksum is checked),
`progress` (`stage: downloading`, `percent` when the size is known, `speed_mb_s`, `bytes_done`, `bytes_total`), and
`downloaded` (`file`, `verified`). `started` then has `image` (the link without its query string),
`checksum_verified`, and the rest as for a local image.

| Error code | Exit | Meaning |
| --- | --- | --- |
| `url_not_https` | 5 | The link is not https. |
| `download_failed` | 1 | The server could not be reached, answered with an error, or the download stopped early. |
| `checksum_mismatch` | 1 | The download, or the local image, does not match its checksum. Nothing was erased. |

The command prints one JSON event per line:

| Event | Fields | When |
| --- | --- | --- |
| `started` | `image`, `image_size_bytes`, `disk`, `name`, `size_bytes`, `warnings` | Once the checks pass. `warnings` holds the image warnings (see above) and `target_missing_partition_table` when the disk has no partition table. Warnings do not stop the write. |
| `stage` | `stage`: `starting`, `writing` or `verifying` | When the stage changes. |
| `progress` | `stage`, `percent`, `speed_mb_s`, `eta_s` | About every 250 ms while writing or verifying. `speed_mb_s` and `eta_s` can be null at first. |
| `done` | `verified`, `skipped_validation`, `average_mb_s` | Success. |
| `cancelled` | | A `cancel` line was read. |
| `error` | `code`, `message` | A failure. The exit code says which kind. |
| `control_error` | `message` | A stdin line that is not `cancel` or `skip`. The write goes on. |

Error codes: `erase_required`, `target_not_found`, `target_not_eligible`, `target_too_small`,
`target_contains_image`, `image_not_found`, `image_unsupported`, `image_unreadable`, `list_failed`,
`permission_denied`, `verification_failed`, `write_failed`, `usage`.

### Control lines on stdin

While a write runs, the command reads stdin, one line at a time:

- `cancel` stops the write. The stick is left partly written, so write it again before using it.
- `skip` skips the read-back check. The write itself still has to finish.

Closing stdin does nothing. Ctrl+C stops the command at once and leaves the drive as it is; use
`cancel` for a clean stop.

### Example (PowerShell, one write from start to finish)

```powershell
$p = New-Object System.Diagnostics.Process
$p.StartInfo = New-Object System.Diagnostics.ProcessStartInfo -Property @{
  FileName = "etcherust.exe"; Arguments = "write C:\img\pi.img 4 --erase --json"
  UseShellExecute = $false; RedirectStandardInput = $true; RedirectStandardOutput = $true }
$p.Start() | Out-Null
while (-not $p.StandardOutput.EndOfStream) {
  $event = $p.StandardOutput.ReadLine() | ConvertFrom-Json
  if ($event.event -eq "done") { "written, verified: $($event.verified)" }
}
$p.WaitForExit(); "exit $($p.ExitCode)"
```

### Example (bash)

```sh
etcherust write pi.img 4 --erase --json | while read -r line; do echo "$line"; done
echo "exit ${PIPESTATUS[0]}"
```

## Bad-block check

```
etcherust badblocks <disk> --erase [--limit-mib N] [--log <file>] --json
```

Writes a test pattern to every 4 KiB block of the drive, then reads every block back. Each block starts
with its own number, so a fake drive (one that reports more space than it has) shows up as blocks that
read back holding other blocks' data; the gap gives the drive's real size. Like a write, it replaces all
the data on the drive, and the same eligibility rules apply: only a removable, non-system disk.

`--limit-mib N` tests only the first N MiB, which is quicker but cannot find a fake capacity beyond that.
A full check of a 4 GB stick takes about 15 to 20 minutes.

Events, after `started` (`disk`, `name`, `size_bytes`, `tested_bytes`): `stage` (`writing`, then
`reading`), `progress` (`stage`, `percent`, `speed_mb_s`), then one of:

| Event | Fields | When |
| --- | --- | --- |
| `done` | `passed`, `tested_bytes`, `blocks`, `bad_blocks`, `read_errors`, `write_errors`, `bad_ranges` (`offset_bytes`, `length_bytes`), `fake_capacity_bytes` (null unless found) | The check finished. Exit 0 when `passed`, else 7. |
| `cancelled` | | A `cancel` line was read (exit 3). The drive is left partly written. |
| `error` | `code`, `message` | The check could not run (exit 1, or 6 for access denied). |

Refusals come before any write, with the same codes as `write`: `erase_required` (exit 4), `target_not_found`,
`target_not_eligible`. `skip` on stdin does nothing for this command.

## Activity log

Every finished write and bad-block check adds one line to `%LOCALAPPDATA%\etcherust\activity.log`, whether
it was run from the window or the command line:

```
2026-12-01T10:00:00Z write result=verified image="C:\pi.img" disk=4 name="UFD 2.0 Stick" bytes=315000000
2026-12-01T10:20:00Z badblocks result=passed disk=4 name="UFD 2.0 Stick" tested_bytes=4027580416 bad_blocks=0
```

`result` is `verified`, `validation_skipped`, `failed`, `cancelled` (writes) or `passed`, `failed`, `cancelled`,
`error` (checks). A failed write also has `error=`. The time is UTC. `--log <file>` on `write` or `badblocks`
appends to that file instead of the default, so an agent can keep its own record. Refused commands are not logged.

## Settings

`etcherust settings get --json` prints one object per setting. `settings get <key>` prints one.

| Key | Default | Meaning |
| --- | --- | --- |
| `autoBlockmapping` | true | Trim unallocated space on raw images (ext partitions). |
| `lightMode` | false | The Etcher theme, light. |
| `windowsTheme` | false | The Windows (Mica) theme in the window. |

The settings file is the original app's (`%APPDATA%\balenaEtcher\config.json`), so both apps agree.
Changing a setting here also changes it in the window the next time it starts, and the reverse.

## Version

`etcherust version --json` prints `{"version":"..."}`.
