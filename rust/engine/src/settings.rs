//! The settings file, shared with the original app (ADR-005): `%APPDATA%\balenaEtcher\config.json`,
//! written with two-space indentation like the original (`lib/gui/app/models/settings.ts`).
//!
//! Only the settings the Rust app uses are read here. Other keys in the file are kept as they are.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde_json::{Map, Value};

/// Trim unallocated space on raw images (the original's `autoBlockmapping`, default on).
pub const AUTO_BLOCKMAPPING: &str = "autoBlockmapping";

/// Light mode for the window (the Rust app only; the original has no such setting).
pub const LIGHT_MODE: &str = "lightMode";
/// true: the Windows 11 Mica theme; false: Etcher's own theme. The original app does not read it.
pub const WINDOWS_THEME: &str = "windowsTheme";

/// Where the original keeps its settings: the `userData` folder, which Electron builds from
/// `productName` (`balenaEtcher`) under `%APPDATA%`.
pub fn config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("balenaEtcher").join("config.json"))
}

fn read_map(path: &PathBuf) -> Map<String, Value> {
    match fs::read_to_string(path) {
        Ok(text) => match serde_json::from_str::<Value>(&text) {
            Ok(Value::Object(map)) => map,
            _ => Map::new(),
        },
        Err(_) => Map::new(),
    }
}

/// A boolean setting, or `default` when the file or the key is missing.
pub fn get_bool(key: &str, default: bool) -> bool {
    config_path()
        .map(|p| read_map(&p))
        .and_then(|m| m.get(key).and_then(Value::as_bool))
        .unwrap_or(default)
}

/// Stores a boolean setting, keeping every other key in the file.
pub fn set_bool(key: &str, value: bool) -> io::Result<()> {
    let path = config_path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "APPDATA is not set"))?;
    let mut map = read_map(&path);
    map.insert(key.to_string(), Value::Bool(value));
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string_pretty(&Value::Object(map))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_file_uses_the_default() {
        // A path that does not exist: nothing is read, so the default is returned.
        let p = PathBuf::from("this-directory-does-not-exist/config.json");
        assert!(read_map(&p).is_empty());
    }

    #[test]
    fn a_non_object_file_reads_as_empty() {
        let p = std::env::temp_dir().join("etcher-win-settings-test.json");
        fs::write(&p, "[1,2,3]").unwrap();
        assert!(read_map(&p).is_empty());
        let _ = fs::remove_file(&p);
    }
}
