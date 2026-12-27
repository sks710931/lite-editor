//! Headless check of the text editor's memory while opening and scrolling a large file.
//!
//! Run: `cargo run --release --example editor_memory -- [path] [--wrap]`
//! (defaults to target/bench-data/10mb.rs, created by scripts/bench.ps1)
//!
//! Reports live heap bytes (via a counting allocator) and how many lines cosmic-text
//! currently holds shaping data for. With the vendored iced_graphics patch, shaped lines
//! stay around one screenful no matter how far you scroll.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use iced_graphics::core::text::editor::{Action, Editor as _, Motion};
use iced_graphics::core::text::highlighter::PlainText;
use iced_graphics::core::text::{LineHeight, Wrapping};
use iced_graphics::core::{Font, Pixels, Size};
use iced_graphics::text::Editor;

struct Counting;
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if !p.is_null() {
            let now = LIVE.fetch_add(l.size(), Relaxed) + l.size();
            PEAK.fetch_max(now, Relaxed);
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) };
        LIVE.fetch_sub(l.size(), Relaxed);
    }
}

#[global_allocator]
static A: Counting = Counting;

fn mb(n: usize) -> String {
    format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
}

fn shaped(editor: &Editor) -> usize {
    editor
        .buffer()
        .lines
        .iter()
        .filter(|l| l.shape_opt().is_some())
        .count()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let wrap = args.iter().any(|a| a == "--wrap");
    let path = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .cloned()
        .unwrap_or_else(|| "target/bench-data/10mb.rs".into());
    let text = std::fs::read_to_string(&path).expect("read file");
    let file_bytes = text.len();

    let bounds = Size::new(840.0, 670.0); // editor area of the 1100x720 window
    let wrapping = if wrap {
        Wrapping::WordOrGlyph
    } else {
        Wrapping::Word
    };
    let mut hl = PlainText;
    let update = |e: &mut Editor, hl: &mut PlainText| {
        e.update(
            bounds,
            Font::MONOSPACE,
            Pixels(16.0),
            LineHeight::default(),
            wrapping,
            hl,
        )
    };

    let base = LIVE.load(Relaxed);
    let mut editor = Editor::with_text(&text);
    update(&mut editor, &mut hl);
    let lines = editor.buffer().lines.len();
    drop(text);
    println!("file: {path} ({}, {lines} lines)", mb(file_bytes));
    println!(
        "after open:        live {:>9}  shaped lines {}",
        mb(LIVE.load(Relaxed) - base),
        shaped(&editor)
    );

    // Scroll through the whole document one screen (~30 lines) at a time.
    PEAK.store(LIVE.load(Relaxed), Relaxed);
    let steps = lines / 30;
    for i in 1..=steps {
        editor.perform(Action::Scroll { lines: 30 });
        update(&mut editor, &mut hl);
        if i % (steps / 4).max(1) == 0 {
            println!(
                "scrolled {:>3}%:     live {:>9}  shaped lines {}",
                i * 100 / steps,
                mb(LIVE.load(Relaxed) - base),
                shaped(&editor)
            );
        }
    }
    println!("peak while scrolling: {}", mb(PEAK.load(Relaxed) - base));

    // Jump to end and back (Ctrl+End / Ctrl+Home).
    editor.perform(Action::Move(Motion::DocumentEnd));
    update(&mut editor, &mut hl);
    println!(
        "after Ctrl+End:    live {:>9}  shaped lines {}",
        mb(LIVE.load(Relaxed) - base),
        shaped(&editor)
    );
    editor.perform(Action::Move(Motion::DocumentStart));
    update(&mut editor, &mut hl);
    println!(
        "after Ctrl+Home:   live {:>9}  shaped lines {}",
        mb(LIVE.load(Relaxed) - base),
        shaped(&editor)
    );

    // Sanity: editing still works with the patched cache reset.
    use iced_graphics::core::text::editor::Edit;
    for c in "hi".chars() {
        editor.perform(Action::Edit(Edit::Insert(c)));
    }
    editor.perform(Action::Edit(Edit::Enter));
    editor.perform(Action::Edit(Edit::Backspace));
    editor.perform(Action::Edit(Edit::Enter));
    update(&mut editor, &mut hl);
    let l0 = editor.buffer().lines[0].text().to_owned();
    let l1 = editor.buffer().lines[1].text().to_owned();
    assert_eq!(l0, "hi");
    assert!(l1.starts_with("    let value_0 ="), "line 1 was {l1:?}");
    assert_eq!(editor.buffer().lines.len(), lines + 1);
    println!(
        "edit check:        ok (line 0 = {l0:?}, {} lines)",
        editor.buffer().lines.len()
    );
}
