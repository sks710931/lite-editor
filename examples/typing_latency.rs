//! Headless frame-latency benchmark for typing and scrolling on a 10 MB Rust file (`R1.3.2` / `#51`).
//!
//! Run:
//!   `cargo run --release --example typing_latency`
//!   `cargo run --release --example typing_latency -- --assert`
//!
//! Measures the full per-keystroke editor pipeline on a ~10 MB (`~115k` lines) `.rs` buffer:
//! buffer mutation (`perform`), `cosmic-text` viewport shaping + off-screen pruning (`update`),
//! windowed Tree-sitter Rust parsing + highlight query + `AttrsList` spans (`highlight`),
//! and caret geometry layout (`selection`). Reports min / p50 / p95 / p99 / max in milliseconds.

use std::borrow::Cow;
use std::ops::Range;
use std::path::Path;
use std::time::Instant;

use iced_graphics::core::text::editor::{Action, Cursor, Edit, Editor as _, Position};
use iced_graphics::core::text::highlighter::{self, Highlighter};
use iced_graphics::core::text::{LineHeight, Wrapping};
use iced_graphics::core::{Color, Font, Pixels, Size};
use iced_graphics::text::Editor;
use iced_graphics::text::editor::{
    HIGHLIGHTER_CLEAN_SENTINEL, set_capture_highlight_window, set_viewport_only_highlight,
    with_highlight_window,
};

use lite_editor::plugins::LanguageRegistry;
use lite_editor::syntax::{SyntaxSession, SyntaxSnapshot, SyntaxToken};

const TARGET_P95_MS: f64 = 16.0;
const DEFAULT_BENCH_PATH: &str = "target/bench-data/10mb.rs";

struct BenchSyntaxHighlighter {
    snapshot: SyntaxSnapshot,
    cached_rev: u64,
    cached_start: usize,
    cached_lines: Vec<Vec<(Range<usize>, SyntaxToken)>>,
    dirty: usize,
    cursor: usize,
}

impl Highlighter for BenchSyntaxHighlighter {
    type Settings = SyntaxSnapshot;
    type Highlight = SyntaxToken;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, SyntaxToken)>;

    fn new(settings: &Self::Settings) -> Self {
        Self {
            snapshot: settings.clone(),
            cached_rev: 0,
            cached_start: 0,
            cached_lines: Vec::new(),
            dirty: if settings.is_active() { 0 } else { usize::MAX },
            cursor: 0,
        }
    }

    fn update(&mut self, new_settings: &Self::Settings) {
        if &self.snapshot != new_settings {
            self.snapshot = new_settings.clone();
            self.cached_rev = 0;
            self.cached_lines.clear();
            self.dirty = if self.snapshot.is_active() {
                0
            } else {
                usize::MAX
            };
            self.cursor = 0;
        }
    }

    fn change_line(&mut self, line: usize) {
        if !self.snapshot.is_active() {
            self.dirty = usize::MAX;
            return;
        }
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
        let target = self.cursor;
        self.cursor = self.cursor.saturating_add(1);
        if !self.snapshot.is_active() {
            return Vec::new().into_iter();
        }
        let rev = self.snapshot.revision();
        let in_cache = self.cached_rev == rev
            && target >= self.cached_start
            && target < self.cached_start + self.cached_lines.len();
        if !in_cache {
            let ok = with_highlight_window(|win| {
                if win.lines.is_empty()
                    || target < win.start_line
                    || target >= win.start_line + win.lines.len()
                {
                    return false;
                }
                let refs: Vec<&str> = win.lines.iter().map(String::as_str).collect();
                self.cached_start = win.start_line;
                self.cached_lines = self.snapshot.highlight_lines(win.start_line, &refs);
                self.cached_rev = rev;
                true
            });
            if !ok {
                self.cached_start = target;
                self.cached_lines = self.snapshot.highlight_lines(target, &[line]);
                self.cached_rev = 0;
            }
        }
        self.cached_lines
            .get(target.saturating_sub(self.cached_start))
            .cloned()
            .unwrap_or_default()
            .into_iter()
    }

    fn current_line(&self) -> usize {
        if self.snapshot.is_active() {
            self.dirty
        } else {
            usize::MAX
        }
    }
}

fn to_format(tok: &SyntaxToken) -> highlighter::Format<Font> {
    let style = tok.dark_style();
    let [r, g, b] = style.rgb;
    highlighter::Format {
        color: Some(Color::from_rgb8(r, g, b)),
        font: None,
    }
}

fn ensure_10mb_fixture(path: &Path) -> String {
    if let Ok(existing) = std::fs::read_to_string(path)
        && existing.len() >= 10 * 1024 * 1024
    {
        return existing;
    }
    let mut out = String::with_capacity(10 * 1024 * 1024 + 256);
    let mut i = 0usize;
    while out.len() < 10 * 1024 * 1024 {
        out.push_str(&format!(
            "    let value_{i} = compute(input[{i}], &config, Some(\"item-{i}\"))?; // sample line\r\n"
        ));
        i += 1;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
        let _ = std::fs::write(path, &out);
    }
    out
}

fn percentile_ms(sorted_us: &[u128], pct: usize) -> f64 {
    if sorted_us.is_empty() {
        return 0.0;
    }
    let idx = ((sorted_us.len() - 1) * pct) / 100;
    sorted_us[idx] as f64 / 1000.0
}

fn run_frame(
    editor: &mut Editor,
    session: &mut SyntaxSession,
    hl: &mut BenchSyntaxHighlighter,
    bounds: Size,
    action: Action,
) -> u128 {
    let is_edit = matches!(action, Action::Edit(_));
    let t0 = Instant::now();
    editor.perform(action);
    if is_edit {
        // Trigger windowed syntax revision bump just like `Editor::perform_edit_with_syntax`.
        session.apply_incremental_edit(
            lite_editor::syntax::EditDelta {
                start: tree_sitter::Point::new(0, 0),
                old_end: tree_sitter::Point::new(0, 0),
                new_end: tree_sitter::Point::new(0, 1),
                deleted_bytes: 0,
                inserted_bytes: 1,
            },
            editor.line_count(),
            |row| editor.line(row).map(|l| l.text),
        );
        hl.update(&session.snapshot());
    }
    editor.update(
        bounds,
        Font::MONOSPACE,
        Pixels(16.0),
        LineHeight::default(),
        Wrapping::Word,
        hl,
    );
    editor.highlight(Font::MONOSPACE, hl, to_format);
    let _ = editor.selection();
    t0.elapsed().as_micros()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let enforce = args.iter().any(|a| a == "--assert");
    let path_str = args
        .iter()
        .find(|a| !a.starts_with("--"))
        .map(String::as_str)
        .unwrap_or(DEFAULT_BENCH_PATH);

    set_viewport_only_highlight(true);
    set_capture_highlight_window(true);

    let text = ensure_10mb_fixture(Path::new(path_str));
    let bytes = text.len();
    let bounds = Size::new(840.0, 670.0);

    let mut editor = Editor::with_text(&text);
    drop(text);

    let languages = LanguageRegistry::discover();
    let rust_pack = languages.get("rust");
    let mut session = SyntaxSession::new();
    let line_count = editor.line_count();
    session.sync_document(rust_pack, true, line_count, |row| {
        editor.line(row).map(|l| Cow::Owned(l.text.into_owned()))
    });
    let mut hl = BenchSyntaxHighlighter::new(&session.snapshot());

    // Initial warm-up frame to settle font cache.
    editor.update(
        bounds,
        Font::MONOSPACE,
        Pixels(16.0),
        LineHeight::default(),
        Wrapping::Word,
        &mut hl,
    );
    editor.highlight(Font::MONOSPACE, &mut hl, to_format);

    let checkpoints = [10usize, line_count / 2, line_count.saturating_sub(25)];
    let mut inserts = Vec::with_capacity(180);
    let mut enters = Vec::with_capacity(60);
    let mut backspaces = Vec::with_capacity(180);
    let mut scrolls = Vec::with_capacity(120);

    for &target_line in &checkpoints {
        editor.move_to(Cursor {
            position: Position {
                line: target_line,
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
            &mut hl,
        );
        editor.highlight(Font::MONOSPACE, &mut hl, to_format);

        for ch in "let x_val = 42; // latency check typing burst 1234567890abcd".chars() {
            inserts.push(run_frame(
                &mut editor,
                &mut session,
                &mut hl,
                bounds,
                Action::Edit(Edit::Insert(ch)),
            ));
        }
        for _ in 0..20 {
            enters.push(run_frame(
                &mut editor,
                &mut session,
                &mut hl,
                bounds,
                Action::Edit(Edit::Enter),
            ));
        }
        for _ in 0..60 {
            backspaces.push(run_frame(
                &mut editor,
                &mut session,
                &mut hl,
                bounds,
                Action::Edit(Edit::Backspace),
            ));
        }
        for step in 0..40 {
            let delta = if step % 2 == 0 { 5 } else { -3 };
            scrolls.push(run_frame(
                &mut editor,
                &mut session,
                &mut hl,
                bounds,
                Action::Scroll { lines: delta },
            ));
        }
    }

    println!(
        "Typing & scroll latency on {path_str} ({:.1} MB, {line_count} lines, Tree-sitter Rust windowed={}):",
        bytes as f64 / (1024.0 * 1024.0),
        session.snapshot().is_windowed(),
    );
    println!(
        "| Operation | Samples | Min (ms) | p50 (ms) | p95 (ms) | p99 (ms) | Max (ms) | Budget (p95 <= 16 ms) |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---|");

    let mut failed = false;
    for (name, mut samples) in [
        ("Char Insert", inserts),
        ("Enter", enters),
        ("Backspace", backspaces),
        ("Scroll", scrolls),
    ] {
        samples.sort_unstable();
        let min = samples.first().copied().unwrap_or(0) as f64 / 1000.0;
        let p50 = percentile_ms(&samples, 50);
        let p95 = percentile_ms(&samples, 95);
        let p99 = percentile_ms(&samples, 99);
        let max = samples.last().copied().unwrap_or(0) as f64 / 1000.0;
        let ok = p95 <= TARGET_P95_MS;
        if !ok {
            failed = true;
        }
        println!(
            "| {name} | {} | {min:.2} | {p50:.2} | {p95:.2} | {p99:.2} | {max:.2} | {} |",
            samples.len(),
            if ok { "PASS" } else { "FAIL" }
        );
    }

    if enforce && failed {
        eprintln!(
            "FAIL: one or more operations exceeded R1.3.2 p95 <= {TARGET_P95_MS:.1} ms budget"
        );
        std::process::exit(1);
    }
}
