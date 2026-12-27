//! Active document path header and monospace text editor pane.

use iced::widget::{column, container, text, text_editor};
use iced::{Element, Fill, Font};

use crate::app::{Editor, Message};

pub fn view(editor: &Editor) -> Element<'_, Message> {
    let path_label = match &editor.doc.path {
        Some(p) => p.display().to_string(),
        None => "Untitled".into(),
    };
    let widget = text_editor(&editor.content)
        .placeholder("Ctrl+O open file \u{00B7} Ctrl+Shift+O open folder \u{00B7} Ctrl+N new file")
        .on_action(Message::Edit)
        .font(Font::MONOSPACE)
        .height(Fill);

    container(column![text(path_label).size(12), widget].spacing(4))
        .padding(4)
        .width(Fill)
        .into()
}
