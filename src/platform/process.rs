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
