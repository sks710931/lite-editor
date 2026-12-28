//! Pure geometry and visibility rules for the line-number gutter (`F4.1`)
//! and current-line highlight (`F4.4`).

/// Minimum number of digit columns reserved in the gutter (`1`..`999`) so
/// typical files do not shift horizontally as lines are added.
pub const MIN_GUTTER_DIGITS: usize = 3;

/// Left padding inside the gutter in logical pixels.
pub const GUTTER_PADDING_LEFT: f32 = 8.0;

/// Right padding between line numbers and the gutter divider in logical pixels.
pub const GUTTER_PADDING_RIGHT: f32 = 10.0;

/// Approximate monospace glyph advance relative to font size, with small safety margin
/// so right-aligned digits never clip at any DPI scale.
pub const GUTTER_CHAR_WIDTH_RATIO: f32 = 0.62;

/// Inner padding applied to `iced::widget::text_editor` and mirrored by the gutter/underlay.
pub const EDITOR_PADDING: f32 = 5.0;

/// Number of digit columns to reserve for `line_count` total lines (minimum [`MIN_GUTTER_DIGITS`]).
pub fn digit_count(line_count: usize) -> usize {
    let digits = (line_count.max(1).ilog10() as usize) + 1;
    digits.max(MIN_GUTTER_DIGITS)
}

/// Logical pixel width of the line-number gutter for a document with `line_count` lines.
pub fn gutter_width(line_count: usize, font_size: f32) -> f32 {
    let digits = digit_count(line_count) as f32;
    let char_w = font_size.max(1.0) * GUTTER_CHAR_WIDTH_RATIO;
    (digits * char_w + GUTTER_PADDING_LEFT + GUTTER_PADDING_RIGHT).ceil()
}

/// Whether the behind-text current-line highlight band should be drawn for the current state.
pub fn should_highlight_current_line(
    enabled: bool,
    is_empty: bool,
    has_multiline_selection: bool,
) -> bool {
    enabled && !is_empty && !has_multiline_selection
}

/// Clip a vertical band `[y, y + height]` to `[0.0, viewport_height]`.
///
/// Returns `Some((clipped_top, clipped_height))` when a positive-height slice
/// intersects the viewport, or `None` when completely off-screen.
pub fn clip_vertical_band(y: f32, height: f32, viewport_height: f32) -> Option<(f32, f32)> {
    if height <= 0.0 || viewport_height <= 0.0 {
        return None;
    }
    let top = y.max(0.0);
    let bottom = (y + height).min(viewport_height);
    let clipped = bottom - top;
    (clipped > 0.0).then_some((top, clipped))
}

/// Convert a zero-based logical line index to its 1-based display string.
pub fn format_line_number(line_index: usize) -> String {
    line_index.saturating_add(1).to_string()
}
