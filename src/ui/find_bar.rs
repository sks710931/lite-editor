//! Compact inline Find and Replace bar builder.

use iced::widget::{button, column, container, row, text, text_input};
use iced::{Element, Fill};

use crate::app::find::{FIND_INPUT_ID, REPLACE_INPUT_ID};
use crate::app::{Editor, Message};

/// Render the Find bar (with optional Replace row when `editor.find.replace_mode` is true).
pub fn view(editor: &Editor) -> Element<'_, Message> {
    let find = &editor.find;

    let query_input = text_input("Find", &find.opts.query)
        .id(FIND_INPUT_ID)
        .on_input(Message::FindQueryChanged)
        .on_submit(Message::FindSubmit)
        .size(13)
        .width(220);

    let count_text = match &find.error {
        Some(err) => text(err.as_str()).size(12).style(text::danger),
        None if find.opts.query.is_empty() => text("").size(12),
        None => text(find.results.count_label(find.active)).size(12),
    };

    let find_row = row![
        query_input,
        toggle_btn("Aa", find.opts.match_case, Message::FindToggleCase),
        toggle_btn("W", find.opts.whole_word, Message::FindToggleWholeWord),
        toggle_btn(".*", find.opts.use_regex, Message::FindToggleRegex),
        count_text,
        button(text("\u{2191}").size(12))
            .padding([3, 7])
            .style(button::secondary)
            .on_press(Message::FindPrev),
        button(text("\u{2193}").size(12))
            .padding([3, 7])
            .style(button::secondary)
            .on_press(Message::FindNext),
        button(text("\u{00D7}").size(12))
            .padding([3, 8])
            .style(button::text)
            .on_press(Message::FindClose),
    ]
    .spacing(6)
    .align_y(iced::Center);

    let mut content = column![find_row].spacing(4);

    if find.replace_mode {
        let replace_input = text_input("Replace", &find.replacement)
            .id(REPLACE_INPUT_ID)
            .on_input(Message::FindReplaceChanged)
            .on_submit(Message::ReplaceCurrent)
            .size(13)
            .width(220);

        let replace_row = row![
            replace_input,
            button(text("Replace").size(12))
                .padding([3, 10])
                .style(button::secondary)
                .on_press(Message::ReplaceCurrent),
            button(text("Replace All").size(12))
                .padding([3, 10])
                .style(button::secondary)
                .on_press(Message::ReplaceAll),
        ]
        .spacing(6)
        .align_y(iced::Center);

        content = content.push(replace_row);
    }

    container(content)
        .padding([4, 8])
        .width(Fill)
        .style(container::bordered_box)
        .into()
}

fn toggle_btn<'a>(label: &'static str, active: bool, msg: Message) -> Element<'a, Message> {
    button(text(label).size(12))
        .padding([3, 7])
        .style(if active {
            button::primary
        } else {
            button::secondary
        })
        .on_press(msg)
        .into()
}
