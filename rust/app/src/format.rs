//! Text helpers, ported from the iced app (rust/app/src/ui.rs) so both UIs show the same strings.

/// The original's `prettyBytes` (pretty-bytes): decimal units and three significant digits, with
/// trailing zeros dropped, so 4_027_580_416 reads "4.03 GB" and 596_000_000 reads "596 MB".
pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 9] = ["B", "kB", "MB", "GB", "TB", "PB", "EB", "ZB", "YB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1000.0 && unit < UNITS.len() - 1 {
        value /= 1000.0;
        unit += 1;
    }
    let decimals = if value < 10.0 {
        2
    } else if value < 100.0 {
        1
    } else {
        0
    };
    let number = format!("{value:.decimals$}");
    let number = if number.contains('.') {
        number.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        number
    };
    format!("{number} {}", UNITS[unit])
}

/// A drive or image name for a label that may take two lines (the labels use `line_clamp(2)`). A
/// zero-width space after each separator is a place the text may wrap, so a long file name breaks
/// at its dashes, dots and spaces instead of running past the label.
pub fn name_text(name: &str) -> String {
    let mut out = String::with_capacity(name.len() * 2);
    for c in name.chars() {
        out.push(c);
        if matches!(c, '-' | '_' | '.' | ' ') {
            out.push('\u{200B}');
        }
    }
    out
}

/// `minutes`m`seconds`s, as the original's ETA line (flash.eta).
pub fn format_eta(secs: f64) -> String {
    let total = secs.max(0.0).round() as u64;
    format!("{}m{}s", total / 60, total % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_like_pretty_bytes() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1_500), "1.5 kB");
        assert_eq!(human_bytes(596_000_000), "596 MB");
        assert_eq!(human_bytes(4_027_580_416), "4.03 GB");
        assert_eq!(human_bytes(2_520_776_704), "2.52 GB");
    }

    #[test]
    fn names_may_wrap_after_separators_and_keep_their_text() {
        let wrapped = name_text("2023-10-10-raspios-bookworm-armhf-lite.img");
        assert_eq!(wrapped.replace('\u{200B}', ""), "2023-10-10-raspios-bookworm-armhf-lite.img");
        assert!(wrapped.contains("-\u{200B}raspios"));
        assert_eq!(name_text("SanDisk"), "SanDisk");
    }

    #[test]
    fn eta_reads_minutes_and_seconds() {
        assert_eq!(format_eta(75.4), "1m15s");
        assert_eq!(format_eta(9.0), "0m9s");
    }
}
