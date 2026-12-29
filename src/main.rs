//! Thin Windows binary entrypoint for Lite Editor.

// Hide the console window in release builds on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use lite_editor::app;
use lite_editor::config::{Settings, cli};

fn main() -> iced::Result {
    let settings = Settings::load();
    // CLI override wins for this run only; otherwise use the saved setting (CPU by default).
    let active = cli::renderer_from_args().unwrap_or(settings.renderer);

    // iced picks its renderer from ICED_BACKEND when the compositor is created.
    // SAFETY: set before iced starts, while the process is still single-threaded.
    unsafe { std::env::set_var("ICED_BACKEND", active.iced_backend()) };

    let options = app::LaunchOptions {
        settings,
        active_renderer: active,
        paths: cli::path_args(),
        restore_backups: !cli::no_restore_from_args(),
        backup_dir: cli::backup_dir_from_args(),
    };
    app::run(options)
}
