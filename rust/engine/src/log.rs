//! The activity log: one line per finished write and per bad-block check, with the time in UTC, what
//! was done, where, and the result. The window and the command line both append to it (FEATURES.md).
//!
//! Lines look like `2026-12-01T10:00:00Z write result=verified image="C:\\pi.img" disk=4`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The default log: `%LOCALAPPDATA%\etcher-win\activity.log`.
pub fn default_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("etcher-win").join("activity.log"))
}

/// Appends one line for `action` with its `fields`, creating the file and its folder when needed.
pub fn append(path: &Path, action: &str, fields: &[(&str, String)]) -> io::Result<()> {
    append_at(path, SystemTime::now(), action, fields)
}

fn append_at(path: &Path, when: SystemTime, action: &str, fields: &[(&str, String)]) -> io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let mut line = format!("{} {action}", timestamp(when));
    for (key, value) in fields {
        line.push(' ');
        line.push_str(key);
        line.push('=');
        line.push_str(&quote(value));
    }
    line.push('\n');
    OpenOptions::new().create(true).append(true).open(path)?.write_all(line.as_bytes())
}

/// Values with spaces or quotes are quoted, with the quotes escaped; the rest are written as they are.
fn quote(value: &str) -> String {
    if value.is_empty() || value.chars().any(|c| c.is_whitespace() || c == '"') {
        format!("{value:?}")
    } else {
        value.to_string()
    }
}

/// The time as an RFC 3339 UTC string, to the second.
pub fn timestamp(when: SystemTime) -> String {
    let secs = when.duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) as i64;
    let (year, month, day) = civil_from_days(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The (year, month, day) of a count of days since 1970-01-01 (Howard Hinnant's civil_from_days).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_time_is_utc_to_the_second() {
        assert_eq!(timestamp(UNIX_EPOCH), "1970-01-01T00:00:00Z");
        assert_eq!(timestamp(UNIX_EPOCH + Duration::from_secs(1_700_000_000)), "2023-11-14T22:13:20Z");
        // A leap day.
        assert_eq!(timestamp(UNIX_EPOCH + Duration::from_secs(1_709_208_000)), "2024-02-29T12:00:00Z");
    }

    #[test]
    fn values_with_spaces_are_quoted() {
        assert_eq!(quote("disk"), "disk");
        assert_eq!(quote("UFD 2.0 Stick"), "\"UFD 2.0 Stick\"");
        assert_eq!(quote(""), "\"\"");
    }

    #[test]
    fn a_line_is_appended_per_call() {
        let dir = std::env::temp_dir().join(format!("etcher-log-{}", std::process::id()));
        let path = dir.join("activity.log");
        let _ = fs::remove_dir_all(&dir);
        append_at(&path, UNIX_EPOCH, "write", &[("result", "verified".into()), ("name", "A stick".into())]).unwrap();
        append(&path, "badblocks", &[("disk", "4".into())]).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let _ = fs::remove_dir_all(&dir);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], "1970-01-01T00:00:00Z write result=verified name=\"A stick\"");
        assert!(lines[1].ends_with(" badblocks disk=4"));
    }
}
