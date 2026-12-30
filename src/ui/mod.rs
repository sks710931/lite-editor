//! Stateless iced view builders for the editor shell.

mod editor_highlighter;
mod editor_pane;
mod find_bar;
mod gutter;
mod sidebar;
mod status_bar;
mod tab_bar;

use iced::widget::{column, row};
use iced::{Element, Fill};

use crate::app::{Editor, Message};

/// Render the full application window: explorer sidebar, active editor pane, and status bar.
pub fn view(editor: &Editor) -> Element<'_, Message> {
    column![
        row![sidebar::view(editor), editor_pane::view(editor)].height(Fill),
        status_bar::view(editor),
    ]
    .into()
}
