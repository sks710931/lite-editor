//! Regression tests for scrolling with pruned off-screen line layouts.

use std::sync::Mutex;

use iced_graphics::core::text::editor::{Action, Cursor, Editor as _, Position, Selection};
use iced_graphics::core::text::highlighter::{self, PlainText};
use iced_graphics::core::text::{LineHeight, Wrapping};
use iced_graphics::core::{Font, Pixels, Size};
use iced_graphics::text::Editor;

static GLOBAL_EDITOR_LOCK: Mutex<()> = Mutex::new(());

fn update_editor(editor: &mut Editor, bounds: Size, hl: &mut PlainText) {
    editor.update(
        bounds,
        Font::MONOSPACE,
        Pixels(16.0),
        LineHeight::default(),
        Wrapping::Word,
        hl,
    );
}

#[test]
fn selection_and_highlight_handle_pruned_cursor_lines() {
    let _guard = GLOBAL_EDITOR_LOCK.lock().unwrap();
    let mut text = String::new();
    for i in 0..300 {
        text.push_str(&format!("line {i} status ✅ info 🌐 data 📊\n"));
    }

    let bounds = Size::new(840.0, 400.0);
    let mut hl = PlainText;
    let mut editor = Editor::with_text(&text);

    // Before the first update, lines are intentionally unshaped (zero height).
    editor.highlight(Font::MONOSPACE, &mut hl, |_| highlighter::Format::default());
    assert!(matches!(editor.selection(), Selection::Caret(_)));

    update_editor(&mut editor, bounds, &mut hl);

    // Scroll far past line 0; cosmic-text advances scroll.line on the first update
    // and prunes newly off-screen lines on the subsequent update pass.
    editor.perform(Action::Scroll { lines: 120 });
    update_editor(&mut editor, bounds, &mut hl);
    update_editor(&mut editor, bounds, &mut hl);
    assert!(
        editor.buffer().lines[0].layout_opt().is_none(),
        "expected line 0 layout to be pruned after scrolling down"
    );

    match editor.selection() {
        Selection::Caret(point) => {
            assert!(
                point.y < 0.0,
                "expected pruned cursor above viewport to have negative y, got {point:?}"
            );
        }
        other => panic!("expected caret selection, got {other:?}"),
    }
    editor.highlight(Font::MONOSPACE, &mut hl, |_| highlighter::Format::default());

    // Jump to middle line (mirroring the librechatlog.txt scenario), then scroll past it.
    editor.move_to(Cursor {
        position: Position {
            line: 120,
            column: 0,
        },
        selection: None,
    });
    update_editor(&mut editor, bounds, &mut hl);
    assert!(editor.buffer().lines[120].layout_opt().is_some());

    // Scroll down until line 120 is pruned.
    editor.perform(Action::Scroll { lines: 100 });
    update_editor(&mut editor, bounds, &mut hl);
    update_editor(&mut editor, bounds, &mut hl);
    assert!(editor.buffer().lines[120].layout_opt().is_none());
    match editor.selection() {
        Selection::Caret(point) => assert!(point.y < 0.0),
        other => panic!("expected caret selection, got {other:?}"),
    }
    editor.highlight(Font::MONOSPACE, &mut hl, |_| highlighter::Format::default());

    // Scroll far above line 120 until it is pruned below the viewport.
    editor.perform(Action::Scroll { lines: -200 });
    update_editor(&mut editor, bounds, &mut hl);
    update_editor(&mut editor, bounds, &mut hl);
    assert!(editor.buffer().lines[120].layout_opt().is_none());
    match editor.selection() {
        Selection::Caret(point) => assert!(
            point.y > bounds.height,
            "expected pruned cursor below viewport to have y > height, got {point:?}"
        ),
        other => panic!("expected caret selection, got {other:?}"),
    }
    editor.highlight(Font::MONOSPACE, &mut hl, |_| highlighter::Format::default());

    // Multi-line selection scrolled off-screen should also never panic.
    editor.move_to(Cursor {
        position: Position {
            line: 130,
            column: 5,
        },
        selection: Some(Position {
            line: 110,
            column: 0,
        }),
    });
    update_editor(&mut editor, bounds, &mut hl);
    editor.perform(Action::Scroll { lines: 120 });
    update_editor(&mut editor, bounds, &mut hl);
    update_editor(&mut editor, bounds, &mut hl);
    let _ = editor.selection();
    editor.highlight(Font::MONOSPACE, &mut hl, |_| highlighter::Format::default());
}

#[test]
fn viewport_only_highlight_skips_offscreen_lines() {
    let _guard = GLOBAL_EDITOR_LOCK.lock().unwrap();
    use std::ops::Range;

    struct RecordingHighlighter {
        current_line: usize,
        seen: Vec<String>,
    }

    impl iced_graphics::core::text::highlighter::Highlighter for RecordingHighlighter {
        type Settings = ();
        type Highlight = ();
        type Iterator<'a> = std::vec::IntoIter<(Range<usize>, ())>;

        fn new(_settings: &()) -> Self {
            Self {
                current_line: 0,
                seen: Vec::new(),
            }
        }

        fn update(&mut self, _new_settings: &()) {}

        fn change_line(&mut self, line: usize) {
            if line < self.current_line {
                self.current_line = line;
            }
        }

        fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
            self.current_line = self.current_line.saturating_add(1);
            self.seen.push(line.to_owned());
            Vec::new().into_iter()
        }

        fn current_line(&self) -> usize {
            self.current_line
        }
    }

    iced_graphics::text::editor::set_viewport_only_highlight(true);

    let mut text = String::new();
    for i in 0..300 {
        text.push_str(&format!("line_{i:04} error payload\n"));
    }

    let bounds = Size::new(840.0, 320.0);
    let mut plain = PlainText;
    let mut editor = Editor::with_text(&text);
    update_editor(&mut editor, bounds, &mut plain);

    // Jump near the end of the buffer.
    editor.move_to(Cursor {
        position: Position {
            line: 250,
            column: 0,
        },
        selection: None,
    });
    update_editor(&mut editor, bounds, &mut plain);
    let scroll_line = editor.buffer().scroll().line;
    assert!(
        scroll_line > 200,
        "expected scrolled viewport, got {scroll_line}"
    );

    let mut rec = RecordingHighlighter {
        current_line: 0,
        seen: Vec::new(),
    };
    editor.highlight(Font::MONOSPACE, &mut rec, |_| {
        highlighter::Format::default()
    });

    assert!(
        !rec.seen.is_empty(),
        "expected visible lines to be highlighted"
    );
    assert!(
        rec.seen.len() < 40,
        "expected only visible viewport lines to be scanned, saw {}",
        rec.seen.len()
    );
    assert!(
        !rec.seen.iter().any(|l| l.starts_with("line_0000")),
        "expected off-screen line 0 to be skipped"
    );
    assert!(
        editor.buffer().lines[0].layout_opt().is_none(),
        "expected off-screen line 0 to remain unshaped/pruned after highlight()"
    );
}

#[test]
fn viewport_metrics_track_visible_lines_wrapping_and_selection() {
    let _guard = GLOBAL_EDITOR_LOCK.lock().unwrap();
    let bounds = Size::new(260.0, 220.0);
    let mut hl = PlainText;

    // Empty buffer reports line 1 geometry and `is_empty = true`.
    let mut empty = Editor::with_text("");
    update_editor(&mut empty, bounds, &mut hl);
    let m_empty = iced_graphics::text::editor::last_viewport_metrics();
    assert!(m_empty.is_empty);
    assert_eq!(m_empty.line_count, 1);
    assert_eq!(m_empty.cursor_line, 0);
    assert!(!m_empty.has_multiline_selection);
    assert_eq!(m_empty.visible_lines.len(), 1);
    assert_eq!(m_empty.visible_lines[0].line, 0);

    // Document with a long wrapped line at index 0 plus 200 trailing lines.
    let mut text = String::from(
        "this is a deliberately long line that wraps across multiple visual rows in a narrow viewport\n",
    );
    for i in 1..200 {
        text.push_str(&format!("line {i}\n"));
    }

    let mut editor = Editor::with_text(&text);
    update_editor(&mut editor, bounds, &mut hl);
    let m = iced_graphics::text::editor::last_viewport_metrics();
    assert!(!m.is_empty);
    assert_eq!(m.line_count, editor.buffer().lines.len());
    assert!(
        m.visible_lines.len() < 25,
        "viewport metrics should stay bounded to visible rows, got {}",
        m.visible_lines.len()
    );
    assert_eq!(m.visible_lines[0].line, 0);
    assert!(
        m.visible_lines[0].height > m.visible_lines[0].first_row_height,
        "expected wrapped line 0 total height ({}) > first row height ({})",
        m.visible_lines[0].height,
        m.visible_lines[0].first_row_height
    );

    // Single-line selection does not set `has_multiline_selection`.
    editor.move_to(Cursor {
        position: Position { line: 5, column: 6 },
        selection: Some(Position { line: 5, column: 0 }),
    });
    update_editor(&mut editor, bounds, &mut hl);
    let m_single = iced_graphics::text::editor::last_viewport_metrics();
    assert_eq!(m_single.cursor_line, 5);
    assert!(!m_single.has_multiline_selection);

    // Multi-line selection sets `has_multiline_selection = true`.
    editor.move_to(Cursor {
        position: Position { line: 8, column: 3 },
        selection: Some(Position { line: 5, column: 0 }),
    });
    update_editor(&mut editor, bounds, &mut hl);
    let m_multi = iced_graphics::text::editor::last_viewport_metrics();
    assert_eq!(m_multi.cursor_line, 8);
    assert!(m_multi.has_multiline_selection);
}

#[test]
fn set_next_scroll_line_preserves_top_line_on_rebuilt_buffer() {
    let _guard = GLOBAL_EDITOR_LOCK.lock().unwrap();
    let mut text = String::new();
    for i in 0..200 {
        text.push_str(&format!("line {i}\n"));
    }

    let bounds = Size::new(840.0, 400.0);
    let mut hl = PlainText;
    let mut editor = Editor::with_text(&text);

    // Simulate a buffer rebuild (e.g. Indent/Outdent, Undo/Redo, Format) where the
    // viewport was scrolled to line 82 and the cursor sits on the 2nd visible row (line 83).
    iced_graphics::text::editor::set_next_scroll_line(Some(81));
    editor.move_to(Cursor {
        position: Position {
            line: 82,
            column: 4,
        },
        selection: None,
    });
    update_editor(&mut editor, bounds, &mut hl);

    assert_eq!(
        editor.buffer().scroll().line,
        81,
        "expected viewport top line to stay at 81 instead of scrolling cursor to the bottom"
    );
}

#[test]
fn viewport_highlight_handles_upward_scroll_jumps_and_prunes_offscreen_spans() {
    let _guard = GLOBAL_EDITOR_LOCK.lock().unwrap();
    use iced_graphics::core::Color;
    use iced_graphics::core::text::highlighter::Highlighter as _;
    use iced_graphics::text::editor::HIGHLIGHTER_CLEAN_SENTINEL;
    use std::ops::Range;

    struct SpanHighlighter {
        dirty: usize,
        cursor: usize,
        highlighted_indices: Vec<usize>,
    }

    impl iced_graphics::core::text::highlighter::Highlighter for SpanHighlighter {
        type Settings = ();
        type Highlight = Color;
        type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Color)>;

        fn new(_settings: &()) -> Self {
            Self {
                dirty: 0,
                cursor: 0,
                highlighted_indices: Vec::new(),
            }
        }

        fn update(&mut self, _new_settings: &()) {}

        fn change_line(&mut self, line: usize) {
            if line == HIGHLIGHTER_CLEAN_SENTINEL {
                self.dirty = HIGHLIGHTER_CLEAN_SENTINEL;
                return;
            }
            self.cursor = line;
            if line < self.dirty {
                self.dirty = line;
            }
        }

        fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
            let idx = self.cursor;
            self.cursor += 1;
            self.highlighted_indices.push(idx);
            let span = if line.len() >= 4 { 0..4 } else { 0..line.len() };
            vec![(span, Color::from_rgb8(0xCE, 0x91, 0x78))].into_iter()
        }

        fn current_line(&self) -> usize {
            self.dirty
        }
    }

    iced_graphics::text::editor::set_viewport_only_highlight(true);

    let mut text = String::new();
    for i in 0..300 {
        text.push_str(&format!("line_{i:04} fn sample()\n"));
    }

    let bounds = Size::new(840.0, 240.0);
    let mut plain = PlainText;
    let mut editor = Editor::with_text(&text);
    update_editor(&mut editor, bounds, &mut plain);

    // 1. Jump to line 200 and highlight visible viewport.
    editor.move_to(Cursor {
        position: Position {
            line: 200,
            column: 0,
        },
        selection: None,
    });
    update_editor(&mut editor, bounds, &mut plain);
    let initial_top = editor.buffer().scroll().line;
    let mut hl = SpanHighlighter::new(&());
    let fmt = |c: &Color| highlighter::Format {
        color: Some(*c),
        font: None,
    };
    editor.highlight(Font::MONOSPACE, &mut hl, fmt);
    assert!(!hl.highlighted_indices.is_empty());
    assert!(
        !editor.buffer().lines[initial_top]
            .attrs_list()
            .spans()
            .is_empty()
    );

    // 2. Scroll UP by 6 lines: newly exposed upper lines must be highlighted!
    hl.highlighted_indices.clear();
    editor.perform(Action::Scroll { lines: -6 });
    update_editor(&mut editor, bounds, &mut plain);
    let up_top = editor.buffer().scroll().line;
    assert!(up_top < initial_top);
    editor.highlight(Font::MONOSPACE, &mut hl, fmt);
    assert!(
        hl.highlighted_indices.contains(&up_top),
        "expected upward-scrolled line {up_top} to be highlighted, saw {:?}",
        hl.highlighted_indices
    );

    // 3. Jump far back to line 10: lines near 200 (> 32 margin away) must have AttrsList spans pruned.
    editor.move_to(Cursor {
        position: Position {
            line: 10,
            column: 0,
        },
        selection: None,
    });
    update_editor(&mut editor, bounds, &mut plain);
    editor.highlight(Font::MONOSPACE, &mut hl, fmt);
    assert!(
        editor.buffer().lines[initial_top]
            .attrs_list()
            .spans()
            .is_empty()
            || editor.buffer().lines[initial_top]
                .attrs_list()
                .spans()
                .len()
                == 1,
        "expected off-screen line {initial_top} spans to be reset to plain default attrs"
    );
}
