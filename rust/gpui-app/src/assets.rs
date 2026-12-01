//! The icons and the wordmark, served by path. A path is `svg/<name>/<hex>.svg`: the same SVG with
//! its colour tokens (`#FFF`, `#fff`, `currentColor`) replaced by `<hex>`. That is how one icon takes
//! the colour of the step it sits in, as the iced app tints its icons.

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

/// The SVGs this app uses, by name, from the iced app's assets (which are the original's).
fn base(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "etcher" => include_bytes!("../../app/assets/brand/etcher.svg"),
        "image" => include_bytes!("../../app/assets/brand/image.svg"),
        "drive" => include_bytes!("../../app/assets/brand/drive.svg"),
        "flash" => include_bytes!("../../app/assets/brand/flash.svg"),
        "tgt" => include_bytes!("../../app/assets/brand/tgt.svg"),
        "settings" => include_bytes!("../../app/assets/lucide/settings.svg"),
        "circle-help" => include_bytes!("../../app/assets/lucide/circle-help.svg"),
        "circle-check" => include_bytes!("../../app/assets/lucide/circle-check.svg"),
        "triangle-alert" => include_bytes!("../../app/assets/lucide/triangle-alert.svg"),
        "file" => include_bytes!("../../app/assets/lucide/file.svg"),
        "link" => include_bytes!("../../app/assets/lucide/link.svg"),
        "copy" => include_bytes!("../../app/assets/lucide/copy.svg"),
        "check" => include_bytes!("../../app/assets/lucide/check.svg"),
        "chevron-right" => include_bytes!("../../app/assets/lucide/chevron-right.svg"),
        _ => return None,
    })
}

/// `#rrggbb` as the SVG colour token.
pub fn svg_path(name: &str, hex: &str) -> SharedString {
    format!("svg/{name}/{hex}.svg").into()
}

/// The wordmark, in full colour (it has a green cube and text). Drawn with `img()`, not `svg()`:
/// GPUI draws `svg()` as a single-colour mask. The white text is #666 in light mode.
pub fn wordmark(light: bool) -> Vec<u8> {
    let text = String::from_utf8_lossy(include_bytes!("../../app/assets/brand/etcher.svg"));
    let text = if light {
        text.replace("#fff", "#666666").replace("#FFF", "#666666")
    } else {
        text.into_owned()
    };
    text.into_bytes()
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let Some(rest) = path.strip_prefix("svg/") else {
            return Ok(None);
        };
        let Some((name, file)) = rest.split_once('/') else {
            return Ok(None);
        };
        let Some(hex) = file.strip_suffix(".svg") else {
            return Ok(None);
        };
        let Some(bytes) = base(name) else {
            return Ok(None);
        };
        let text = String::from_utf8_lossy(bytes);
        let colored = text
            .replace("#FFF", &format!("#{hex}"))
            .replace("#fff", &format!("#{hex}"))
            .replace("currentColor", &format!("#{hex}"));
        Ok(Some(Cow::Owned(colored.into_bytes())))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}
