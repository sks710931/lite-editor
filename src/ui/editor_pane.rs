//! Active document path header, shared inline bar slot (Find/Replace or Go to Line),
//! and monospace text editor pane with viewport-only Tree-sitter + search highlighting.

use iced::keyboard::{self, key};
use iced::widget::{button, column, container, row, stack, text, text_editor, text_input};
use iced::{Background, Color, Element, Fill, Font};

use super::editor_highlighter::{EditorHighlightSettings, EditorHighlighter};
use super::find_bar;
use super::gutter::{CurrentLineUnderlay, LineGutter};
use super::tab_bar;
use crate::app::goto::{EDITOR_INPUT_ID, GOTO_INPUT_ID};
use crate::app::{Editor, Message};
use crate::core::commands::{self, Command};
use crate::core::goto;
use crate::core::gutter as gutter_core;

pub fn view(editor: &Editor) -> Element<'_, Message> {
    let path_label = match &editor.active_doc().path {
        Some(p) => p.display().to_string(),
        None => "Untitled".into(),
    };
    let mut pane = column![tab_bar::view(editor), text(path_label).size(12)].spacing(4);

    if editor.find.open {
        pane = pane.push(find_bar::view(editor));
    } else if editor.goto.open {
        pane = pane.push(goto_bar(editor));
    }

    let search =
        (editor.find.open && editor.find.error.is_none() && !editor.find.opts.query.is_empty())
            .then(|| editor.find.opts.clone());
    let hl_settings = EditorHighlightSettings {
        syntax: editor.syntax.snapshot(),
        search,
    };

    let widget = text_editor(&editor.content)
        .id(EDITOR_INPUT_ID)
        .placeholder("Ctrl+O open file \u{00B7} Ctrl+Shift+O open folder \u{00B7} Ctrl+N new file")
        .highlight_with::<EditorHighlighter>(hl_settings, EditorHighlighter::to_format)
        .on_action(Message::Edit)
        .key_binding(key_binding)
        .font(Font::MONOSPACE)
        .padding(gutter_core::EDITOR_PADDING)
        .style(|theme, status| text_editor::Style {
            background: Background::Color(Color::TRANSPARENT),
            ..text_editor::default(theme, status)
        })
        .height(Fill);

    let editor_stack = stack![
        CurrentLineUnderlay::new(editor.settings.highlight_current_line),
        widget
    ]
    .width(Fill)
    .height(Fill);

    let editor_body: Element<'_, Message> = if editor.settings.show_line_numbers {
        row![
            LineGutter::new(
                editor.content.line_count(),
                editor.settings.highlight_current_line,
            ),
            editor_stack
        ]
        .width(Fill)
        .height(Fill)
        .into()
    } else {
        editor_stack.into()
    };

    container(pane.push(editor_body))
        .padding(4)
        .width(Fill)
        .into()
}

fn goto_bar(editor: &Editor) -> Element<'_, Message> {
    let placeholder = goto::placeholder(editor.content.line_count());
    let input = text_input(&placeholder, &editor.goto.input)
        .id(GOTO_INPUT_ID)
        .on_input(Message::GotoChanged)
        .on_submit(Message::GotoSubmit)
        .size(13)
        .width(240);

    let mut bar = row![
        text("Go to:").size(12),
        input,
        button(text("Go").size(12))
            .padding([3, 10])
            .style(button::primary)
            .on_press(Message::GotoSubmit),
        button(text("\u{00D7}").size(12))
            .padding([3, 8])
            .style(button::text)
            .on_press(Message::GotoClose),
    ]
    .spacing(6)
    .align_y(iced::Center);

    if let Some(err) = editor.goto.error {
        bar = bar.push(text(err).size(12).style(text::danger));
    }

    container(bar)
        .padding([4, 8])
        .width(Fill)
        .style(container::bordered_box)
        .into()
}

fn key_binding(key_press: text_editor::KeyPress) -> Option<text_editor::Binding<Message>> {
    if matches!(key_press.status, text_editor::Status::Focused { .. }) {
        if let keyboard::Key::Named(key::Named::Tab) = key_press.key.as_ref()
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
        // Intercept Alt / Shift+Alt shortcuts (e.g. Shift+Alt+F for Format Document)
        // before iced's default handler inserts the WM_SYSCHAR character into the buffer.
        if key_press.modifiers.alt()
            && !key_press.modifiers.control()
            && let Some(c) = key_press.key.to_latin(key_press.physical_key)
            && let Some(cmd) = commands::match_key(c, false, key_press.modifiers.shift(), true)
        {
            return Some(text_editor::Binding::Custom(Message::Command(cmd)));
        }
    }
    text_editor::Binding::from_key_press(key_press)
}
