//! Native window handle lookup and self-relaunch for renderer switching.

use std::path::PathBuf;

use iced::window;
use raw_window_handle::RawWindowHandle;

/// Extract the native Win32 HWND from an iced window.
pub fn hwnd_of(w: &dyn window::Window) -> Option<isize> {
    match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

/// Start a fresh copy of this executable with the given paths so a saved renderer setting applies.
pub fn relaunch(paths: &[PathBuf]) -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    std::process::Command::new(exe)
        .args(paths)
        .env_remove("ICED_BACKEND")
        .spawn()
        .map(|_| ())
}

/// Check whether a Windows process with `pid` is currently running.
///
/// Used during hot-exit recovery so a second Lite Editor window never steals
/// live backups belonging to another running instance.
pub fn is_process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, STILL_ACTIVE};
        use windows_sys::Win32::System::Threading::{
            GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        // SAFETY: `OpenProcess` with read-only query rights returns either null or a valid
        // handle, which we inspect with `GetExitCodeProcess` and always close via `CloseHandle`.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return false;
            }
            let mut exit_code: u32 = 0;
            let ok = GetExitCodeProcess(handle, &mut exit_code);
            let _ = CloseHandle(handle);
            ok != 0 && exit_code == STILL_ACTIVE as u32
        }
    }
    #[cfg(not(windows))]
    {
        false
    }
}
