//! Regression tests for scrolling with pruned off-screen line layouts.

use iced_graphics::core::text::editor::{Action, Cursor, Editor as _, Position, Selection};
use iced_graphics::core::text::highlighter::{self, PlainText};
use iced_graphics::core::text::{LineHeight, Wrapping};
use iced_graphics::core::{Font, Pixels, Size};
use iced_graphics::text::Editor;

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
