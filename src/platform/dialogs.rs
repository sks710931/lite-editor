//! Native Windows file, folder, and message dialogs owned by the editor window.

use std::path::PathBuf;

use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, RawWindowHandle,
    Win32WindowHandle, WindowHandle,
};
use rfd::{AsyncFileDialog, AsyncMessageDialog, MessageButtons, MessageLevel};

/// Owner window wrapper for native dialogs so they stay modal to the editor.
#[derive(Debug, Clone, Copy)]
struct ParentWindow(isize);

impl HasWindowHandle for ParentWindow {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let hwnd = std::num::NonZeroIsize::new(self.0).ok_or(HandleError::Unavailable)?;
        // SAFETY: the editor window outlives every modal dialog it owns.
        Ok(unsafe {
            WindowHandle::borrow_raw(RawWindowHandle::Win32(Win32WindowHandle::new(hwnd)))
        })
    }
}

impl HasDisplayHandle for ParentWindow {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Ok(DisplayHandle::windows())
    }
}

/// Build an async native file/folder picker optionally owned by `hwnd`.
pub fn file_dialog(
    hwnd: Option<isize>,
    title: &str,
    start_dir: Option<PathBuf>,
) -> AsyncFileDialog {
    let mut dialog = AsyncFileDialog::new().set_title(title);
    if let Some(parent) = hwnd.map(ParentWindow) {
        dialog = dialog.set_parent(&parent);
    }
    if let Some(dir) = start_dir {
        dialog = dialog.set_directory(dir);
    }
    dialog
}

/// Build an async native message dialog optionally owned by `hwnd`.
pub fn message_dialog(
    hwnd: Option<isize>,
    level: MessageLevel,
    title: &str,
    body: String,
    buttons: MessageButtons,
) -> AsyncMessageDialog {
    let mut dialog = AsyncMessageDialog::new()
        .set_level(level)
        .set_title(title)
        .set_description(body)
        .set_buttons(buttons);
    if let Some(parent) = hwnd.map(ParentWindow) {
        dialog = dialog.set_parent(&parent);
    }
    dialog
}
