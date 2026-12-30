//! OS-specific integrations (Windows).
//!
//! All Win32 FFI, native dialogs, menu bars, and process relaunching live here so the
//! rest of the codebase remains platform-neutral.

pub mod dialogs;
pub mod dynlib;
pub mod format;
pub mod menu;
pub mod process;
