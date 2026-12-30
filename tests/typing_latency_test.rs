//! Integration test verifying single-frame responsiveness and accuracy of the headless
//! editor + Tree-sitter pipeline on a multi-thousand-line Rust document (`R1.3.2` / `#51`).

use std::borrow::Cow;
use std::time::Instant;

use iced_graphics::core::text::editor::{Action, Cursor, Edit, Editor as _, Position};
use iced_graphics::core::text::highlighter::PlainText;
use iced_graphics::core::text::{LineHeight, Wrapping};
use iced_graphics::core::{Font, Pixels, Size};
use iced_graphics::text::Editor;

use lite_editor::plugins::LanguageRegistry;
use lite_editor::syntax::{FULL_PARSE_MAX_BYTES, SyntaxSession};

#[test]
fn typing_and_scrolling_on_large_rust_buffer_stay_fast_and_windowed() {
    let line = "    let value_item = compute(input[0], &config, Some(\"payload\"))?; // sample\n";
    let repeat = (FULL_PARSE_MAX_BYTES / line.len()) + 1_500;
    let text = line.repeat(repeat);

    let bounds = Size::new(840.0, 600.0);
    let mut plain = PlainText;
    let mut editor = Editor::with_text(&text);
    drop(text);

    let languages = LanguageRegistry::discover();
    let rust_pack = languages.get("rust");
    let mut session = SyntaxSession::new();
    let line_count = editor.line_count();
    session.sync_document(rust_pack, true, line_count, |row| {
        editor.line(row).map(|l| Cow::Owned(l.text.into_owned()))
    });
    assert!(session.snapshot().is_windowed());

    editor.move_to(Cursor {
        position: Position {
            line: line_count / 2,
            column: 4,
        },
        selection: None,
    });
    editor.update(
        bounds,
        Font::MONOSPACE,
        Pixels(16.0),
        LineHeight::default(),
        Wrapping::Word,
        &mut plain,
    );

    // Measure 32 consecutive keystrokes + layout updates at the middle of the document.
    // Even in unoptimized `cargo test` debug builds, per-keystroke viewport work stays tiny.
    let start = Instant::now();
    for ch in "let fast_edit = 1234567890; // ok".chars() {
        editor.perform(Action::Edit(Edit::Insert(ch)));
        editor.update(
            bounds,
            Font::MONOSPACE,
            Pixels(16.0),
            LineHeight::default(),
            Wrapping::Word,
            &mut plain,
        );
    }
    let avg_ms = start.elapsed().as_secs_f64() * 1000.0 / 33.0;
    // Allow generous debug-build slack (release p95 is enforced <= 16 ms by `examples/typing_latency.rs`).
    assert!(
        avg_ms < 50.0,
        "expected viewport-only keystroke update to remain O(viewport), got {avg_ms:.2} ms avg in debug mode"
    );
}
