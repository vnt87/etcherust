//! Colours, from the original's lib/gui/app/theme.ts and the modal and progress styles.
//!
//! Two themes. Etcher's own theme paints an opaque background (dark, or light when the Light mode
//! switch is on). The Windows theme leaves the window background transparent so the Mica material
//! shows through; its text follows the system's app mode (dark or light).

use gpui::{Hsla, Rgba, transparent_black};

/// A colour from `0xRRGGBB`, usable in constants (gpui::rgb is not const).
const fn rgb_c(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

/// The colours of one screen state.
#[derive(Clone, Copy)]
pub struct Palette {
    /// The window's root background (transparent under the Windows theme).
    pub window_bg: Hsla,
    /// Primary text.
    pub ink: Hsla,
    /// Secondary text (the icons of steps that are not chosen yet).
    pub soft: Hsla,
    /// Disabled text and the grey details under a name.
    pub disabled_text: Hsla,
    /// Disabled buttons.
    pub disabled_bg: Hsla,
    /// The 2px lines between steps.
    pub line: Hsla,
    /// The progress track.
    pub track: Hsla,
}

pub const PRIMARY: Rgba = rgb_c(0x00aeef);
pub const SUCCESS: Rgba = rgb_c(0x1ac135);
pub const DANGER: Rgba = rgb_c(0xd9534f);
pub const WARNING: Rgba = rgb_c(0xfca321);
pub const FLASHING: Rgba = rgb_c(0xda60ff);
pub const VERIFYING: Rgba = rgb_c(0x1ac135);
pub const STATS: Rgba = rgb_c(0x7e8085);
/// The dialogs' text, on their white card.
pub const DARK_TEXT: Rgba = rgb_c(0x2f3033);
/// The Cancel button's outline, on the dialogs.
pub const MODAL_BORDER: Rgba = rgb_c(0x2a506f);
/// The "N found" count in the drive table.
pub const SUB_BLUE: Rgba = rgb_c(0x5b82a7);
pub const WARNING_BG: Rgba = rgb_c(0xfff5e6);
pub const WHITE: Rgba = rgb_c(0xffffff);

/// The palette for a state. `system_dark` is the system's app mode (used by the Windows theme).
pub fn palette(windows_theme: bool, light_mode: bool, system_dark: bool) -> Palette {
    let light = if windows_theme { !system_dark } else { light_mode };
    if light {
        Palette {
            window_bg: if windows_theme { transparent_black() } else { rgb_c(0xffffff).into() },
            ink: rgb_c(0x666666).into(),
            soft: rgb_c(0xb3b3b3).into(),
            disabled_text: rgb_c(0x787c7f).into(),
            disabled_bg: rgb_c(0xd5d5d5).into(),
            line: rgb_c(0xb3b3b3).into(),
            track: rgb_c(0xd5d5d5).into(),
        }
    } else {
        Palette {
            window_bg: if windows_theme { transparent_black() } else { rgb_c(0x4d5057).into() },
            ink: rgb_c(0xffffff).into(),
            soft: rgb_c(0xdddddd).into(),
            disabled_text: rgb_c(0x787c7f).into(),
            disabled_bg: rgb_c(0x3a3c41).into(),
            line: rgb_c(0xffffff).into(),
            track: rgb_c(0x2f3033).into(),
        }
    }
}
