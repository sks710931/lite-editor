//! Tests for pure indentation, outdentation, and auto-indent logic.

use lite_editor::core::indent::{
    IndentConfig, TextPos, TextSelection, covered_lines, indent_text, leading_whitespace,
    strip_one_indent, unindent_text,
};

fn pos(line: usize, column: usize) -> TextPos {
    TextPos { line, column }
}

fn collapsed(line: usize, column: usize) -> TextSelection {
    TextSelection {
        position: pos(line, column),
        selection: None,
    }
}

fn select(l1: usize, c1: usize, l2: usize, c2: usize) -> TextSelection {
    TextSelection {
        position: pos(l2, c2),
        selection: Some(pos(l1, c1)),
    }
}

#[test]
fn leading_whitespace_respects_max_col_and_tabs() {
    assert_eq!(leading_whitespace("    fn main()", 10), "    ");
    assert_eq!(leading_whitespace("    fn main()", 2), "  ");
    assert_eq!(leading_whitespace("\t  let x = 1;", 10), "\t  ");
    assert_eq!(leading_whitespace("let x = 1;", 5), "");
    assert_eq!(leading_whitespace("  émoji", 4), "  ");
}

#[test]
fn collapsed_cursor_inserts_to_next_tab_stop_or_tab() {
    let spaces = IndentConfig {
        insert_spaces: true,
        width: 4,
    };
    let tabs = IndentConfig {
        insert_spaces: false,
        width: 4,
    };

    // From col 0 -> 4 spaces
    let r = indent_text("abc", collapsed(0, 0), spaces);
    assert!(r.changed);
    assert_eq!(r.text, "    abc");
    assert_eq!(r.cursor, collapsed(0, 4));

    // From col 1 -> 3 spaces (lands at col 4)
    let r = indent_text("aébc", collapsed(0, 1), spaces);
    assert_eq!(r.text, "a   ébc");
    assert_eq!(r.cursor, collapsed(0, 4));

    // Tab mode inserts literal '\t'
    let r = indent_text("abc", collapsed(0, 1), tabs);
    assert_eq!(r.text, "a\tbc");
    assert_eq!(r.cursor, collapsed(0, 2));
}

#[test]
fn single_line_selection_replaces_with_indent() {
    let spaces = IndentConfig {
        insert_spaces: true,
        width: 4,
    };
    // "hé|llo| world" -> start col 2, next tab stop adds 2 spaces
    let r = indent_text("héllo world", select(0, 2, 0, 5), spaces);
    assert_eq!(r.text, "hé   world");
    assert_eq!(r.cursor, collapsed(0, 4));
}

#[test]
fn multi_line_selection_indents_covered_lines_and_excludes_trailing_col_zero() {
    let spaces = IndentConfig {
        insert_spaces: true,
        width: 2,
    };
    let text = "line1\r\nline2\r\nline3\r\n";

    // Ends at col 0 of line 2 -> indents lines 0 and 1 only.
    assert_eq!(covered_lines(select(0, 0, 2, 0)), (0, 1));
    let r = indent_text(text, select(0, 0, 2, 0), spaces);
    assert_eq!(r.text, "  line1\r\n  line2\r\nline3\r\n");
    assert_eq!(r.cursor.selection, Some(pos(0, 2)));
    assert_eq!(r.cursor.position, pos(2, 0));

    // Reversed selection (anchor after position), non-zero end col -> indents all 3 lines.
    let rev = TextSelection {
        position: pos(0, 1),
        selection: Some(pos(2, 2)),
    };
    let r = indent_text(text, rev, spaces);
    assert_eq!(r.text, "  line1\r\n  line2\r\n  line3\r\n");
    assert_eq!(r.cursor.position, pos(0, 3));
    assert_eq!(r.cursor.selection, Some(pos(2, 4)));
}

#[test]
fn unindent_strips_tab_or_up_to_width_spaces_on_mixed_lines() {
    assert_eq!(strip_one_indent("\t  abc", 4), (1, 1));
    assert_eq!(strip_one_indent("      abc", 4), (4, 4));
    assert_eq!(strip_one_indent("  abc", 4), (2, 2));
    assert_eq!(strip_one_indent("abc", 4), (0, 0));

    let cfg = IndentConfig {
        insert_spaces: true,
        width: 4,
    };
    let text = "\thello\n  two\n      six\nplain";
    let r = unindent_text(text, select(0, 1, 3, 2), cfg);
    assert!(r.changed);
    assert_eq!(r.text, "hello\ntwo\n  six\nplain");
    assert_eq!(r.cursor.selection, Some(pos(0, 0)));
    assert_eq!(r.cursor.position, pos(3, 2));

    // No-op when nothing has leading whitespace.
    let r2 = unindent_text("abc\ndef", select(0, 0, 1, 3), cfg);
    assert!(!r2.changed);
    assert_eq!(r2.text, "abc\ndef");
}
