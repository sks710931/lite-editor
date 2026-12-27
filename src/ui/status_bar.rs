//! Bottom status bar: cursor position, file info, transient messages, and renderer switch.

use iced::widget::{button, container, row, space, text};
use iced::{Element, Fill};

use crate::app::{Editor, Message};
use crate::core::file_io;

pub fn view(editor: &Editor) -> Element<'_, Message> {
    let cursor = editor.content.cursor().position;
    let file_info = if editor.doc.path.is_some() {
        format!(
            "{} lines, {}",
            editor.content.line_count(),
            file_io::human_bytes(editor.doc.bytes),
        )
    } else {
        String::new()
    };

    let renderer_button = button(
        text(format!(
            "Renderer: {}  \u{2192} switch to {}",
            editor.active_renderer.label(),
            editor.active_renderer.toggled().label(),
        ))
        .size(12),
    )
    .padding([1, 8])
    .style(button::text)
    .on_press(Message::SwitchRenderer);

    container(
        row![
            text(format!("Ln {}, Col {}", cursor.line + 1, cursor.column + 1)).size(12),
            text(file_info).size(12),
            text(editor.status.as_deref().unwrap_or("")).size(12),
            space::horizontal(),
            renderer_button,
        ]
        .spacing(16)
        .align_y(iced::Center),
    )
    .padding([0, 10])
    .width(Fill)
    .into()
}
