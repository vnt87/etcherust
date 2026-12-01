//! The Windows 11 Mica backdrop for the window (DWM system backdrop, Windows 11 22H2 or later).
//!
//! Status: the title bar takes the Mica material and the title text follows the app's light or
//! dark mode, but the client area does not show the backdrop through the window with the renderer
//! iced uses. DX12 and Vulkan swapchains composite the transparent client as white, and OpenGL as
//! black, so the window does not look seamless yet. ui.rs keeps the Windows theme off until that is
//! solved (`WINDOWS_THEME_AVAILABLE`). See rust/DECISIONS.md, ADR-017.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use raw_window_handle::RawWindowHandle;
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{
    DwmEnableBlurBehindWindow, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
    DWMSBT_MAINWINDOW, DWMSBT_NONE, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWM_BB_ENABLE, DWM_BLURBEHIND,
};
use windows_sys::Win32::UI::Controls::MARGINS;

/// False once a Mica request was refused, so the Windows theme is not offered.
static SUPPORTED: AtomicBool = AtomicBool::new(true);

/// Whether this Windows accepts the Mica backdrop (the last request to set it succeeded).
pub fn supported() -> bool {
    SUPPORTED.load(Ordering::Relaxed)
}

/// Sets the Mica backdrop (or none), the title bar colour, and the frame extension that lets the
/// backdrop show through the client area.
pub fn apply(window: &dyn iced::window::Window, mica: bool, dark: bool) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(raw) = handle.as_raw() else {
        return;
    };
    let hwnd = raw.hwnd.get() as HWND;
    let set = |attribute: i32, value: i32| -> i32 {
        // SAFETY: `hwnd` is this process's window; `value` is a 4-byte DWORD/BOOL-sized value for
        // the attributes used here, and it lives for the duration of the call.
        unsafe {
            DwmSetWindowAttribute(
                hwnd,
                attribute as u32,
                &value as *const i32 as *const c_void,
                std::mem::size_of::<i32>() as u32,
            )
        }
    };
    let backdrop = if mica { DWMSBT_MAINWINDOW } else { DWMSBT_NONE };
    let result = set(DWMWA_SYSTEMBACKDROP_TYPE, backdrop);
    if mica {
        SUPPORTED.store(result == 0, Ordering::Relaxed);
    }
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as i32);
    let edge = if mica { -1 } else { 0 };
    let margins = MARGINS {
        cxLeftWidth: edge,
        cxRightWidth: edge,
        cyTopHeight: edge,
        cyBottomHeight: edge,
    };
    // SAFETY: `margins` is a valid MARGINS for the call.
    unsafe {
        DwmExtendFrameIntoClientArea(hwnd, &margins);
    }
    // winit gives transparent windows a blur-behind region; turn it off for the Mica client.
    if mica {
        let blur = DWM_BLURBEHIND {
            dwFlags: DWM_BB_ENABLE,
            fEnable: 0,
            hRgnBlur: std::ptr::null_mut(),
            fTransitionOnMaximized: 0,
        };
        // SAFETY: `blur` is a valid DWM_BLURBEHIND for the call.
        unsafe {
            DwmEnableBlurBehindWindow(hwnd, &blur);
        }
    }
}
