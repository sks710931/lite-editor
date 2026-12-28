//! Virtualized explorer sidebar view.
//!
//! Only rows visible inside the scroll viewport become widgets; top and bottom spacers
//! represent the rest so folders with thousands of entries stay low-memory.

use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, scrollable, space, text};
use iced::{Element, Fill};

use crate::app::{Editor, Message};

/// Fixed pixel height of one explorer row, used for virtualization math.
const TREE_ROW_H: f32 = 22.0;

pub fn view(editor: &Editor) -> Element<'_, Message> {
    let body: Element<'_, Message> = match &editor.explorer {
        None => column![
            text("No folder open").size(13),
            text("File \u{203A} Open Folder (Ctrl+Shift+O)").size(12),
        ]
        .spacing(6)
        .into(),
        Some(ex) => {
            let selected = editor.active_doc().path.as_deref();
            let all = ex.rows();
            let first = ((editor.tree_scroll / TREE_ROW_H).floor() as usize).min(all.len());
            let visible = (editor.tree_view_h / TREE_ROW_H).ceil() as usize + 2;
            let end = (first + visible).min(all.len());

            let mut rows = column![space().height(first as f32 * TREE_ROW_H)];
            for r in &all[first..end] {
                let icon = match (r.entry.is_dir, r.expanded) {
                    (true, true) => "\u{25BE} ",
                    (true, false) => "\u{25B8} ",
                    _ => "   ",
                };
                let label = text(format!("{icon}{}", r.entry.name))
                    .size(13)
                    .wrapping(Wrapping::None);
                let msg = if r.entry.is_dir {
                    Message::ToggleDir(r.entry.path.clone())
                } else {
                    Message::TreeOpen(r.entry.path.clone())
                };
                let style = if selected == Some(r.entry.path.as_path()) {
                    button::secondary
                } else {
                    button::text
                };
                rows = rows.push(
                    button(label)
                        .padding(iced::Padding {
                            left: 4.0 + 12.0 * r.depth as f32,
                            ..iced::Padding::from([1, 4])
                        })
                        .width(Fill)
                        .height(TREE_ROW_H)
                        .style(style)
                        .on_press(msg),
                );
            }
            rows = rows.push(space().height((all.len() - end) as f32 * TREE_ROW_H));

            column![
                text(ex.root_name().to_uppercase()).size(12),
                scrollable(rows).height(Fill).on_scroll(|vp| {
                    Message::TreeScrolled(vp.absolute_offset().y, vp.bounds().height)
                }),
            ]
            .spacing(4)
            .into()
        }
    };

    container(column![text("EXPLORER").size(12), body].spacing(8))
        .padding(8)
        .width(250)
        .height(Fill)
        .style(container::bordered_box)
        .into()
}
