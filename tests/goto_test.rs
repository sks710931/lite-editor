//! Tests for Go to Line (`Ctrl+G`) parsing, clamping, and UTF-8 column safety.

use lite_editor::core::goto::{GotoTarget, parse_target, placeholder, resolve_byte_column};

#[test]
fn parses_line_and_line_col_with_whitespace() {
    assert_eq!(
        parse_target("42", 100),
        Ok(GotoTarget {
            line: 41,
            column_chars: None
        })
    );
    assert_eq!(
        parse_target("  12 : 5  ", 100),
        Ok(GotoTarget {
            line: 11,
            column_chars: Some(4)
        })
    );
    assert_eq!(
        parse_target("10:", 100),
        Ok(GotoTarget {
            line: 9,
            column_chars: None
        })
    );
}

#[test]
fn clamps_line_and_handles_zero_col_gracefully() {
    assert_eq!(
        parse_target("0", 50),
        Ok(GotoTarget {
            line: 0,
            column_chars: None
        })
    );
    assert_eq!(
        parse_target("9999", 50),
        Ok(GotoTarget {
            line: 49,
            column_chars: None
        })
    );
    assert_eq!(
        parse_target("5:0", 50),
        Ok(GotoTarget {
            line: 4,
            column_chars: Some(0)
        })
    );
    // Empty buffer (0 reported lines) still clamps cleanly to line 0.
    assert_eq!(
        parse_target("3", 0),
        Ok(GotoTarget {
            line: 0,
            column_chars: None
        })
    );
}

#[test]
fn rejects_empty_and_malformed_input() {
    assert!(parse_target("", 50).is_err());
    assert!(parse_target("   ", 50).is_err());
    assert!(parse_target("abc", 50).is_err());
    assert!(parse_target("-5", 50).is_err());
    assert!(parse_target("10:abc", 50).is_err());
    assert!(parse_target("10:2:3", 50).is_err());
}

#[test]
fn resolves_utf8_char_columns_safely() {
    let line = "héllo 世界";
    assert_eq!(resolve_byte_column(line, None), 0);
    assert_eq!(resolve_byte_column(line, Some(0)), 0);
    // 'é' is 2 bytes, so char col 2 starts at byte 3 ('l').
    assert_eq!(resolve_byte_column(line, Some(2)), 3);
    assert!(line.is_char_boundary(resolve_byte_column(line, Some(7))));
    // Out-of-range column clamps to end of line.
    assert_eq!(resolve_byte_column(line, Some(999)), line.len());
}

#[test]
fn placeholder_formats_range() {
    assert_eq!(placeholder(240), "Line 1\u{2013}240 or line:col");
    assert_eq!(placeholder(0), "Line 1\u{2013}1 or line:col");
}
