//! The Rust port of `lib/gui/app/utils/`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

use crate::utf16;

/// Port of `middleEllipsis` (`lib/gui/app/utils/middle-ellipsis.ts:21`).
///
/// Indexing follows JS: lengths and slices are in UTF-16 code units. A cut inside a surrogate pair
/// leaves a lone surrogate in JS; a Rust `String` cannot hold one, so it becomes U+FFFD here (a
/// known difference, see `known-diffs.jsonl` once approved).
pub fn middle_ellipsis(input: String, limit: f64) -> Result<String, String> {
    // JS: `limit < 3` throws; NaN compares false and does not throw.
    if limit < 3.0 {
        return Err("Error: middleEllipsis: Limit should be at least 3".into());
    }
    let units = utf16::units(&input);
    // JS: `input.length <= limit` returns the input unchanged.
    if (units.len() as f64) <= limit {
        return Ok(input);
    }
    // JS: Math.floor((limit - 1) / 2). With NaN, slice(0, NaN) is empty and slice(length - NaN)
    // starts at 0, so the result is "" + "…" + the whole input.
    let half = ((limit - 1.0) / 2.0).floor();
    let (left, right): (&[u16], &[u16]) = if half.is_nan() {
        (&[], &units[..])
    } else {
        let h = half as usize;
        let len = units.len();
        (
            utf16::slice_units(&units, 0, h),
            utf16::slice_units(&units, len - h, len),
        )
    };
    let mut out: Vec<u16> = Vec::with_capacity(left.len() + 1 + right.len());
    out.extend_from_slice(left);
    out.push(0x2026); // '…'
    out.extend_from_slice(right);
    Ok(String::from_utf16_lossy(&out))
}

#[cfg(test)]
mod tests {
    use super::middle_ellipsis;

    #[test]
    fn short_input_is_unchanged() {
        assert_eq!(middle_ellipsis("abc".into(), 3.0), Ok("abc".into()));
    }

    #[test]
    fn long_ascii_is_cut_in_the_middle() {
        assert_eq!(middle_ellipsis("abcdefgh".into(), 5.0), Ok("ab…gh".into()));
    }

    #[test]
    fn limit_below_three_is_an_error() {
        assert!(middle_ellipsis("abcdef".into(), 2.0).is_err());
    }

    #[test]
    fn nan_limit_gives_ellipsis_and_whole_input() {
        assert_eq!(middle_ellipsis("abc".into(), f64::NAN), Ok("…abc".into()));
    }

    #[test]
    fn counts_utf16_units_not_chars() {
        // "😀" is two UTF-16 units; "a😀bcdefg" has 9 units, so limit 5 cuts it to 2 + … + 2.
        assert_eq!(
            middle_ellipsis("a😀bcdefg".into(), 5.0),
            Ok("a\u{FFFD}…fg".into())
        );
    }
}
