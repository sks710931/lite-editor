//! Unit tests for pure line-number gutter (`F4.1`) and current-line highlight (`F4.4`) helpers.

use lite_editor::core::gutter::{
    MIN_GUTTER_DIGITS, clip_vertical_band, digit_count, format_line_number, gutter_width,
    should_highlight_current_line,
};

#[test]
fn digit_count_enforces_minimum_and_scales_on_powers_of_ten() {
    assert_eq!(digit_count(0), MIN_GUTTER_DIGITS);
    assert_eq!(digit_count(1), 3);
    assert_eq!(digit_count(9), 3);
    assert_eq!(digit_count(99), 3);
    assert_eq!(digit_count(999), 3);
    assert_eq!(digit_count(1_000), 4);
    assert_eq!(digit_count(9_999), 4);
    assert_eq!(digit_count(10_000), 5);
    assert_eq!(digit_count(100_000), 6);
    assert_eq!(digit_count(366_477), 6);
    assert_eq!(digit_count(1_000_000), 7);
}

#[test]
fn gutter_width_is_stable_below_1000_and_grows_for_large_files() {
    let w1 = gutter_width(1, 16.0);
    let w999 = gutter_width(999, 16.0);
    let w1000 = gutter_width(1_000, 16.0);
    let w366k = gutter_width(366_477, 16.0);

    assert_eq!(w1, w999);
    assert!(w1000 > w999);
    assert!(w366k > w1000);
    assert!(gutter_width(100, 20.0) > gutter_width(100, 14.0));
}

#[test]
fn current_line_highlight_visibility_rules() {
    assert!(should_highlight_current_line(true, false, false));
    assert!(!should_highlight_current_line(false, false, false));
    assert!(!should_highlight_current_line(true, true, false));
    assert!(!should_highlight_current_line(true, false, true));
    assert!(!should_highlight_current_line(true, true, true));
}

#[test]
fn clip_vertical_band_handles_partial_and_offscreen_ranges() {
    // Fully inside viewport.
    assert_eq!(clip_vertical_band(20.0, 20.8, 400.0), Some((20.0, 20.8)));
    // Partially scrolled above top (e.g. wrapped line whose first row scrolled off).
    assert_eq!(clip_vertical_band(-10.0, 40.0, 400.0), Some((0.0, 30.0)));
    // Partially clipped at bottom.
    assert_eq!(clip_vertical_band(390.0, 25.0, 400.0), Some((390.0, 10.0)));
    // Completely above or below viewport.
    assert_eq!(clip_vertical_band(-25.0, 20.0, 400.0), None);
    assert_eq!(clip_vertical_band(400.0, 20.0, 400.0), None);
    // Degenerate zero heights.
    assert_eq!(clip_vertical_band(10.0, 0.0, 400.0), None);
    assert_eq!(clip_vertical_band(10.0, 20.0, 0.0), None);
}

#[test]
fn format_line_number_is_one_based() {
    assert_eq!(format_line_number(0), "1");
    assert_eq!(format_line_number(484), "485");
    assert_eq!(format_line_number(366_476), "366477");
}
