# etcher-win command line

Everything the window does is also a command here. Commands never prompt, and each one exits when it
is done. Agents should use `--json`: every line of output is then one JSON object, and the exit code
says whether the command worked.

```
etcher-win                                        open the window (also: etcher-win gui)
etcher-win drives                                 list the disks (alias: list)
etcher-win image inspect <path>                   check an image file
etcher-win write <image> <disk> --erase [--skip-validation]
etcher-win settings get [key]                     read settings
etcher-win settings set <key> <true|false>        change a setting
etcher-win version
etcher-win help
```

Add `--json` anywhere on the line. Without it, the output is plain text for people.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Done. For `write`: the drive was written (and verified, unless validation was skipped). |
| 1 | The write or verification failed, or a disk could not be listed. |
| 2 | Bad command line, unknown setting, or bad value. |
| 3 | Cancelled (`cancel` on stdin, or Ctrl+C). |
| 4 | Refused before any write: no `--erase`, no such disk, or the disk is not eligible (system drive, or not removable). |
| 5 | The image is missing, or is not a supported type. |
| 6 | Access denied to the drive. Run from an administrator prompt. |

The codes are part of the contract. They do not change between versions.

## Drives

`etcher-win drives --json` prints one object per disk:

```json
{"number":4,"path":"\\\\.\\PHYSICALDRIVE4","name":"UFD 2.0 Silicon-Power4G USB Device",
 "size_bytes":4027580416,"removable":true,"system":false,"eligible":true,"reason":null,"volumes":["F:"]}
```

`eligible` is true only for a removable disk that is not the system disk. `reason` says why a disk is
not eligible: `"system drive"` or `"not removable"`. Only eligible disks can be written.

## Image

`etcher-win image inspect <path> --json`:

```json
{"path":"test.img","exists":true,"supported":true,"extension":"img","size_bytes":314572800}
```

Supported extensions: bin, bz2, dsk, etch, gz, hddimg, img, iso, raw, rpi-sdimg, sdcard, vhd, wic, xz, zip.

## Write

```
etcher-win write <image> <disk> --erase [--skip-validation] --json
```

`--erase` is required: the disk's data is replaced. `--skip-validation` skips the read-back check.

The command prints one JSON event per line:

| Event | Fields | When |
| --- | --- | --- |
| `started` | `image`, `image_size_bytes`, `disk`, `name`, `size_bytes` | Once the checks pass. |
| `stage` | `stage`: `starting`, `writing` or `verifying` | When the stage changes. |
| `progress` | `stage`, `percent`, `speed_mb_s`, `eta_s` | About every 250 ms while writing or verifying. `speed_mb_s` and `eta_s` can be null at first. |
| `done` | `verified`, `skipped_validation`, `average_mb_s` | Success. |
| `cancelled` | | A `cancel` line was read. |
| `error` | `code`, `message` | A failure. The exit code says which kind. |
| `control_error` | `message` | A stdin line that is not `cancel` or `skip`. The write goes on. |

Error codes: `erase_required`, `target_not_found`, `target_not_eligible`, `image_not_found`,
`image_unsupported`, `list_failed`, `permission_denied`, `verification_failed`, `write_failed`, `usage`.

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
  FileName = "etcher-win.exe"; Arguments = "write C:\img\pi.img 4 --erase --json"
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
etcher-win write pi.img 4 --erase --json | while read -r line; do echo "$line"; done
echo "exit ${PIPESTATUS[0]}"
```

## Settings

`etcher-win settings get --json` prints one object per setting. `settings get <key>` prints one.

| Key | Default | Meaning |
| --- | --- | --- |
| `autoBlockmapping` | true | Trim unallocated space on raw images (ext partitions). |
| `lightMode` | false | The Etcher theme, light. |
| `windowsTheme` | false | The Windows (Mica) theme in the window. |

The settings file is the original app's (`%APPDATA%\balenaEtcher\config.json`), so both apps agree.
Changing a setting here also changes it in the window the next time it starts, and the reverse.

## Version

`etcher-win version --json` prints `{"version":"..."}`.
