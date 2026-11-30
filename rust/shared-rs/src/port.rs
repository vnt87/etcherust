//! The Rust port of `lib/shared/`.
//!
//! `isElevated` and `isElevatedUnixSync` read the process's user ID, which is state outside the
//! arguments: they stay in TypeScript (see the notes in `rust/MAP.md`).
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

use serde_json::{Map, Number, Value};

/// JS `String(n)` for a JSON number: integers print without a fraction, exponents as JS does.
fn js_number_to_string(n: f64) -> String {
    if n == 0.0 {
        return "0".into();
    }
    let abs = n.abs();
    if abs.fract() == 0.0 && abs < 1e21 {
        return format!("{n:.0}");
    }
    if abs < 1e-6 || abs >= 1e21 {
        // JS writes `1e+21` and `1e-7`; Rust writes `1e21` and `1e-7`.
        let s = format!("{n:e}");
        return match s.split_once('e') {
            Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
            _ => s,
        };
    }
    format!("{n}")
}

/// JS `String(value)` for a JSON value, as used in template strings.
fn js_to_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => js_number_to_string(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        // JS `Array.prototype.join`: null and undefined elements become empty strings.
        Value::Array(items) => items
            .iter()
            .map(|v| match v {
                Value::Null => String::new(),
                other => js_to_string(other),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// Port of `toJSON` (`lib/shared/errors.ts:191`).
///
/// Every field of the source's result is present. A field the input lacks is `undefined`, which
/// the bridge returns as the `{"$undefined": true}` marker. A `null` input throws in JS.
pub fn to_json(error: Value) -> Result<Value, String> {
    if error.is_null() {
        return Err("TypeError: Cannot read properties of null (reading 'name')".into());
    }
    const FIELDS: [&str; 11] = [
        "name",
        "message",
        "description",
        "stack",
        "report",
        "code",
        "syscall",
        "errno",
        "stdout",
        "stderr",
        "device",
    ];
    let map = match &error {
        Value::Object(map) => Some(map),
        _ => None,
    };
    let mut out = Map::new();
    for field in FIELDS {
        let value = map
            .and_then(|m| m.get(field).cloned())
            .unwrap_or_else(|| serde_json::json!({ "$undefined": true }));
        out.insert(field.into(), value);
    }
    Ok(Value::Object(out))
}

/// Port of `looksLikeWindowsImage` (`lib/shared/supported-formats.ts:38`).
///
/// The source takes the file name and tests `/windows|win7|win8|win10|winxp/i`. The pattern is
/// ASCII, and JS without the `u` flag never folds a non-ASCII letter onto an ASCII one, so the
/// case folding here is ASCII only (Rust's `(?i)` would match `ſ` and the Kelvin sign).
pub fn looks_like_windows_image(image_path: String) -> Result<bool, String> {
    let name = std::path::Path::new(&image_path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let lower = name.to_ascii_lowercase();
    Ok(["windows", "win7", "win8", "win10", "winxp"]
        .iter()
        .any(|p| lower.contains(p)))
}

/// Port of `bytesToMegabytes` (`lib/shared/units.ts:19`).
pub fn bytes_to_megabytes(bytes: f64) -> Result<f64, String> {
    const MEGABYTE_TO_BYTE_RATIO: f64 = 1_000_000.0;
    Ok(bytes / MEGABYTE_TO_BYTE_RATIO)
}

/// Port of `isValidPercentage` (`lib/shared/utils.ts:19`): a number from 0 to 100.
pub fn is_valid_percentage(percentage: Value) -> Result<bool, String> {
    Ok(match &percentage {
        Value::Number(n) => n.as_f64().is_some_and(|p| (0.0..=100.0).contains(&p)),
        _ => false,
    })
}

/// Port of `percentageToFloat` (`lib/shared/utils.ts:23`). An invalid percentage throws the
/// error `createError` builds: an `Error` whose message is the title.
pub fn percentage_to_float(percentage: Value) -> Result<Value, String> {
    if !is_valid_percentage(percentage.clone())? {
        return Err(format!(
            "Error: Invalid percentage: {}",
            js_to_string(&percentage)
        ));
    }
    let p = percentage.as_f64().unwrap_or(f64::NAN);
    Number::from_f64(p / 100.0)
        .map(Value::Number)
        .ok_or_else(|| "Error: percentage is not a finite number".into())
}

/// Port of `isJson` (`lib/shared/utils.ts:38`): whether `JSON.parse` accepts the string.
pub fn is_json(json_string: String) -> Result<bool, String> {
    Ok(serde_json::from_str::<Value>(&json_string).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_image_match_is_ascii_only() {
        assert_eq!(
            looks_like_windows_image("C:\\x\\WINDOWS10.iso".into()),
            Ok(true)
        );
        // The long s (U+017F) folds to `s` under Rust's (?i), but not under JS without `u`.
        assert_eq!(
            looks_like_windows_image("/tmp/win\u{17f}.img".into()),
            Ok(false)
        );
    }

    #[test]
    fn percentage_bounds_and_error_text() {
        assert_eq!(is_valid_percentage(serde_json::json!(100)), Ok(true));
        assert_eq!(is_valid_percentage(serde_json::json!("50")), Ok(false));
        assert_eq!(
            percentage_to_float(serde_json::json!(150)),
            Err("Error: Invalid percentage: 150".into())
        );
    }

    #[test]
    fn js_number_strings() {
        assert_eq!(js_number_to_string(-0.0), "0");
        assert_eq!(js_number_to_string(1e21), "1e+21");
        assert_eq!(js_number_to_string(1e-7), "1e-7");
        assert_eq!(js_number_to_string(0.5), "0.5");
    }

    #[test]
    fn is_json_accepts_and_rejects() {
        assert_eq!(is_json("[1,2,3]".into()), Ok(true));
        assert_eq!(is_json("{bad".into()), Ok(false));
    }
}
