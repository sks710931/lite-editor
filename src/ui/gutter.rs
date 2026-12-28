//! Stateless custom iced widgets for the line-number gutter (`F4.1`) and
//! behind-text current-line highlight (`F4.4`).
//!
//! Both widgets read the viewport-only [`iced_graphics::text::editor::ViewportMetrics`]
//! published during `TextEditor::layout()`, keeping work strictly O(visible lines)
//! with zero per-line widget allocations and zero 1-frame scroll lag.

use iced::{
    Background, Border, Color, Element, Font, Length, Pixels, Point, Rectangle, Size, Theme,
};
use iced_graphics::core::layout::{self, Layout};
use iced_graphics::core::renderer::{self, Quad};
use iced_graphics::core::text::{self, Renderer as TextRenderer};
use iced_graphics::core::widget::Tree;
use iced_graphics::core::{Renderer as CoreRenderer, Text, Widget};
use iced_graphics::text::editor as gfx_editor;

use crate::core::gutter;

/// Displays right-aligned 1-based line numbers aligned with the editor's visible lines.
pub struct LineGutter {
    line_count: usize,
    highlight_active_line: bool,
}

impl LineGutter {
    pub fn new(line_count: usize, highlight_active_line: bool) -> Self {
        Self {
            line_count,
            highlight_active_line,
        }
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for LineGutter {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let font_size = f32::from(renderer.default_size());
        let width = gutter::gutter_width(self.line_count, font_size);
        layout::atomic(limits, Length::Fixed(width), Length::Fill)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: iced::mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let palette = theme.extended_palette();

        // Subtle gutter background with border on top/left/bottom (TextEditor provides the divider).
        renderer.fill_quad(
            Quad {
                bounds,
                border: Border {
                    color: palette.background.strong.color,
                    width: 1.0,
                    radius: 0.0.into(),
                },
                ..Quad::default()
            },
            Background::Color(palette.background.weakest.color),
        );

        let metrics = gfx_editor::last_viewport_metrics();
        let font_size = if metrics.font_size > 0.0 {
            metrics.font_size
        } else {
            f32::from(renderer.default_size())
        };
        let inner_top = bounds.y + gutter::EDITOR_PADDING;
        let inner_height = (bounds.height - gutter::EDITOR_PADDING * 2.0).max(0.0);
        if inner_height <= 0.0 {
            return;
        }

        let clip_bounds = Rectangle {
            x: bounds.x + 1.0,
            y: inner_top,
            width: (bounds.width - 1.0).max(0.0),
            height: inner_height,
        };
        let text_width =
            (bounds.width - gutter::GUTTER_PADDING_LEFT - gutter::GUTTER_PADDING_RIGHT).max(1.0);
        let right_x = bounds.x + bounds.width - gutter::GUTTER_PADDING_RIGHT;

        let muted_color = Color {
            a: 0.45,
            ..palette.background.base.text
        };
        let active_color = palette.background.base.text;

        renderer.with_layer(clip_bounds, |renderer| {
            for row in &metrics.visible_lines {
                // Skip lines whose first visual row has scrolled completely above the viewport
                // (so wrapped continuation rows stay blank in the gutter).
                if row.y + row.first_row_height <= 0.0 || row.y >= inner_height {
                    continue;
                }

                let is_active = self.highlight_active_line && row.line == metrics.cursor_line;
                let color = if is_active { active_color } else { muted_color };

                renderer.fill_text(
                    Text {
                        content: gutter::format_line_number(row.line),
                        bounds: Size::new(text_width, row.first_row_height),
                        size: Pixels(font_size),
                        line_height: text::LineHeight::Absolute(Pixels(row.first_row_height)),
                        font: Font::MONOSPACE,
                        align_x: text::Alignment::Right,
                        align_y: iced::alignment::Vertical::Top,
                        shaping: text::Shaping::Basic,
                        wrapping: text::Wrapping::None,
                    },
                    Point::new(right_x, inner_top + row.y),
                    color,
                    clip_bounds,
                );
            }
        });
    }
}

impl<'a, Message: 'a> From<LineGutter> for Element<'a, Message> {
    fn from(widget: LineGutter) -> Self {
        Element::new(widget)
    }
}

/// Draws the editor canvas background and behind-text current-line highlight band.
///
/// Placed underneath a transparent-background `TextEditor` inside an `iced::widget::stack`
/// so text glyphs, selection rectangles, and the caret stay crisp and un-tinted.
pub struct CurrentLineUnderlay {
    highlight_enabled: bool,
}

impl CurrentLineUnderlay {
    pub fn new(highlight_enabled: bool) -> Self {
        Self { highlight_enabled }
    }
}

impl<Message> Widget<Message, Theme, iced::Renderer> for CurrentLineUnderlay {
    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &iced::Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut iced::Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: iced::mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let palette = theme.extended_palette();

        renderer.fill_quad(
            Quad {
                bounds,
                border: Border {
                    radius: 2.0.into(),
                    ..Border::default()
                },
                ..Quad::default()
            },
            Background::Color(palette.background.base.color),
        );

        let metrics = gfx_editor::last_viewport_metrics();
        if !gutter::should_highlight_current_line(
            self.highlight_enabled,
            metrics.is_empty,
            metrics.has_multiline_selection,
        ) {
            return;
        }

        let Some(active) = metrics
            .visible_lines
            .iter()
            .find(|row| row.line == metrics.cursor_line)
        else {
            return;
        };

        let inner_top = bounds.y + gutter::EDITOR_PADDING;
        let inner_height = (bounds.height - gutter::EDITOR_PADDING * 2.0).max(0.0);
        let Some((top, height)) = gutter::clip_vertical_band(active.y, active.height, inner_height)
        else {
            return;
        };

        let band_color = Color {
            a: 0.07,
            ..palette.background.base.text
        };

        renderer.fill_quad(
            Quad {
                bounds: Rectangle {
                    x: bounds.x + 1.0,
                    y: inner_top + top,
                    width: (bounds.width - 2.0).max(0.0),
                    height,
                },
                ..Quad::default()
            },
            Background::Color(band_color),
        );
    }
}

impl<'a, Message: 'a> From<CurrentLineUnderlay> for Element<'a, Message> {
    fn from(widget: CurrentLineUnderlay) -> Self {
        Element::new(widget)
    }
}
