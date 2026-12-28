//! Compact, horizontally scrollable tab bar above the editor pane (`F4.2`).

use std::path::Path;

use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::Wrapping;
use iced::widget::{button, container, mouse_area, row, scrollable, text};
use iced::{Background, Border, Color, Element, Fill, Theme};

use crate::app::{Editor, Message};
use crate::core::tabs;

/// Render the open-document tab strip with active highlight, dirty indicator (`●`),
/// middle-click close, and per-tab `×` close buttons.
pub fn view(editor: &Editor) -> Element<'_, Message> {
    let paths: Vec<Option<&Path>> = editor.tabs.iter().map(|t| t.doc.path.as_deref()).collect();
    let labels = tabs::display_labels(&paths);

    let mut strip = row![].spacing(2).align_y(iced::Center);
    for (idx, (tab, label)) in editor.tabs.iter().zip(labels).enumerate() {
        let is_active = idx == editor.active;
        let is_dirty = tab.is_modified();
        let tab_id = tab.id;

        let display = if is_dirty {
            format!("\u{25CF} {label}")
        } else {
            label
        };

        let label_btn = button(text(display).size(12).wrapping(Wrapping::None).style(
            move |theme: &Theme| {
                let base = theme.extended_palette().background.base.text;
                text::Style {
                    color: Some(if is_active {
                        base
                    } else {
                        Color { a: 0.72, ..base }
                    }),
                }
            },
        ))
        .padding([4, 6])
        .style(button::text)
        .on_press(Message::SelectTab(tab_id));

        let close_btn = button(text("\u{00D7}").size(12).wrapping(Wrapping::None).style(
            move |theme: &Theme| {
                let base = theme.extended_palette().background.base.text;
                text::Style {
                    color: Some(Color {
                        a: if is_active { 0.85 } else { 0.50 },
                        ..base
                    }),
                }
            },
        ))
        .padding([4, 5])
        .style(button::text)
        .on_press(Message::CloseTab(tab_id));

        let chip = container(row![label_btn, close_btn].spacing(0).align_y(iced::Center))
            .padding([0, 2])
            .style(move |theme: &Theme| tab_chip_style(theme, is_active));

        strip = strip.push(mouse_area(chip).on_middle_press(Message::CloseTab(tab_id)));
    }

    scrollable(strip)
        .direction(Direction::Horizontal(
            Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Fill)
        .into()
}

fn tab_chip_style(theme: &Theme, active: bool) -> container::Style {
    let palette = theme.extended_palette();
    if active {
        container::Style {
            background: Some(Background::Color(palette.background.weak.color)),
            border: Border {
                color: palette.primary.strong.color,
                width: 1.0,
                radius: 3.0.into(),
            },
            ..container::Style::default()
        }
    } else {
        container::Style {
            background: Some(Background::Color(palette.background.weakest.color)),
            border: Border {
                color: palette.background.strong.color,
                width: 1.0,
                radius: 3.0.into(),
            },
            ..container::Style::default()
        }
    }
}
