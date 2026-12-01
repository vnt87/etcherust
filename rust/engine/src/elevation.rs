//! Administrator rights. Writing to a drive needs them.
//!
//! The window asks for them by starting itself again with the `runas` verb, which shows the Windows
//! prompt (UAC). The command line never does: an elevated copy has no console to send its output to, so the
//! command line reports `permission_denied` (exit 6) instead. The executable carries no manifest that asks
//! for administrator rights, because GPUI embeds its own manifest and the two cannot both be linked.

use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// Whether this process runs elevated, that is, as administrator.
pub fn is_elevated() -> bool {
    // SAFETY: the calls take valid pointers to local variables, and the token handle is closed before return.
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        CloseHandle(token);
        ok != 0 && elevation.TokenIsElevated != 0
    }
}

/// Starts this program again, elevated, with no arguments. Windows shows the prompt; if the user says no,
/// or the program cannot start, the error is returned.
pub fn relaunch_elevated() -> io::Result<()> {
    let exe = std::env::current_exe()?;
    let verb = wide(OsStr::new("runas"));
    let file = wide(exe.as_os_str());
    // SAFETY: the strings are NUL-terminated and live for the call. A result above 32 means success.
    let result = unsafe { ShellExecuteW(null_mut(), verb.as_ptr(), file.as_ptr(), null(), null(), SW_SHOWNORMAL) };
    if result as isize > 32 {
        Ok(())
    } else {
        Err(io::Error::other(format!("could not start with administrator rights (code {})", result as isize)))
    }
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain(std::iter::once(0)).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_elevation_check_runs() {
        // The result depends on how the tests were started, so only the call is checked here.
        let _ = super::is_elevated();
    }
}
