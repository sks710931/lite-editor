//! Active document path header and monospace text editor pane.

use iced::keyboard::{self, key};
use iced::widget::{column, container, text, text_editor};
use iced::{Element, Fill, Font};

use crate::app::{Editor, Message};
use crate::core::commands::Command;

pub fn view(editor: &Editor) -> Element<'_, Message> {
    let path_label = match &editor.doc.path {
        Some(p) => p.display().to_string(),
        None => "Untitled".into(),
    };
    let widget = text_editor(&editor.content)
        .placeholder("Ctrl+O open file \u{00B7} Ctrl+Shift+O open folder \u{00B7} Ctrl+N new file")
        .on_action(Message::Edit)
        .key_binding(key_binding)
        .font(Font::MONOSPACE)
        .height(Fill);

    container(column![text(path_label).size(12), widget].spacing(4))
        .padding(4)
        .width(Fill)
        .into()
}

fn key_binding(key_press: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    if matches!(key_press.status, text_editor::Status::Focused { .. })
        && let keyboard::Key::Named(key::Named::Tab) = key_press.key.as_ref()
        && !key_press.modifiers.control()
        && !key_press.modifiers.alt()
    {
        let cmd = if key_press.modifiers.shift() {
            Command::Unindent
        } else {
            Command::Indent
        };
        return Some(text_editor::Binding::Custom(Message::Command(cmd)));
    }
    text_editor::Binding::from_key_press(key_press)
}
