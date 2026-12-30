//! Draw and edit text.
use crate::core::text::editor::{
    self, Action, Cursor, Direction, Edit, Motion, Position, Selection,
};
use crate::core::text::highlighter::{self, Highlighter};
use crate::core::text::{LineHeight, Wrapping};
use crate::core::{Font, Pixels, Point, Rectangle, Size};
use crate::text;

use cosmic_text::Edit as _;

use std::borrow::Cow;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicUsize, Ordering};
use std::sync::{self, Arc, OnceLock, RwLock};

/// lite-editor patch: configurable visual tab width applied to editor buffers.
static DEFAULT_TAB_WIDTH: AtomicU16 = AtomicU16::new(4);

/// lite-editor patch: set the visual tab width (in monospace columns, clamped to >= 1)
/// used when shaping `\t` characters in editor buffers.
pub fn set_default_tab_width(tab_width: u16) {
    DEFAULT_TAB_WIDTH.store(tab_width.max(1), Ordering::Relaxed);
}

fn default_tab_width() -> u16 {
    DEFAULT_TAB_WIDTH.load(Ordering::Relaxed).max(1)
}

/// lite-editor patch: when true, `highlight()` only visits visible lines
/// (`scroll.line..=last_visible_line`) so stateless highlighters never allocate
/// `AttrsList` spans across off-screen lines on large files.
static VIEWPORT_ONLY_HIGHLIGHT: AtomicBool = AtomicBool::new(false);

/// lite-editor patch: enable or disable viewport-only highlighting in [`Editor::highlight`].
pub fn set_viewport_only_highlight(enabled: bool) {
    VIEWPORT_ONLY_HIGHLIGHT.store(enabled, Ordering::Relaxed);
}

fn viewport_only_highlight() -> bool {
    VIEWPORT_ONLY_HIGHLIGHT.load(Ordering::Relaxed)
}

/// lite-editor patch: extra context lines kept around the visible viewport when pruning
/// off-screen `AttrsList` spans and snapshotting windowed Tree-sitter input (`F5.2`, `F5.5`).
const HIGHLIGHT_MARGIN_LINES: usize = 32;

/// lite-editor patch: sentinel returned by `Highlighter::current_line()` when an active
/// viewport highlighter is clean for already-highlighted lines and only needs newly
/// scrolled-in visible lines highlighted.
pub const HIGHLIGHTER_CLEAN_SENTINEL: usize = usize::MAX - 1;

/// lite-editor patch: when true, `Editor::highlight` snapshots `[scroll - 32 ..= last_vis + 32]`
/// into [`HighlightWindow`] before invoking the active viewport highlighter.
static CAPTURE_HIGHLIGHT_WINDOW: AtomicBool = AtomicBool::new(false);

/// lite-editor patch: enable or disable bounded viewport text capture for syntax highlighting.
pub fn set_capture_highlight_window(enabled: bool) {
    CAPTURE_HIGHLIGHT_WINDOW.store(enabled, Ordering::Relaxed);
    if !enabled
        && let Ok(mut guard) = highlight_window_lock().write()
    {
        guard.start_line = 0;
        guard.lines.clear();
        guard.lines.shrink_to_fit();
    }
}

fn capture_highlight_window() -> bool {
    CAPTURE_HIGHLIGHT_WINDOW.load(Ordering::Relaxed)
}

/// lite-editor patch: bounded snapshot of `[start_line .. start_line + lines.len())`
/// around the visible viewport for `O(viewport)` Tree-sitter highlighting.
#[derive(Debug, Clone, Default)]
pub struct HighlightWindow {
    /// Zero-based logical line index of `lines[0]`.
    pub start_line: usize,
    /// Logical line texts covering `viewport ± HIGHLIGHT_MARGIN_LINES`.
    pub lines: Vec<String>,
}

static LAST_HIGHLIGHT_WINDOW: OnceLock<RwLock<HighlightWindow>> = OnceLock::new();

fn highlight_window_lock() -> &'static RwLock<HighlightWindow> {
    LAST_HIGHLIGHT_WINDOW.get_or_init(|| RwLock::new(HighlightWindow::default()))
}

/// lite-editor patch: borrow the most recently captured [`HighlightWindow`] without cloning.
pub fn with_highlight_window<R>(f: impl FnOnce(&HighlightWindow) -> R) -> R {
    match highlight_window_lock().read() {
        Ok(guard) => f(&guard),
        Err(_) => f(&HighlightWindow::default()),
    }
}

/// lite-editor patch: optional one-shot `scroll.line` override consumed by the next
/// [`Editor::move_to`] call so rebuilding a buffer (Indent/Outdent, Undo/Redo, Format)
/// preserves the viewport top line instead of jumping the cursor to the bottom.
static NEXT_SCROLL_LINE: AtomicUsize = AtomicUsize::new(usize::MAX);

/// lite-editor patch: preserve `line` as the top scroll line on the next `move_to`.
pub fn set_next_scroll_line(line: Option<usize>) {
    NEXT_SCROLL_LINE.store(line.unwrap_or(usize::MAX), Ordering::Relaxed);
}

/// lite-editor patch: one visible logical line's vertical geometry inside the editor viewport.
#[derive(Debug, Clone, PartialEq)]
pub struct VisibleLine {
    /// Zero-based logical line index.
    pub line: usize,
    /// Top offset in pixels relative to the editor text bounds (may be negative when partially scrolled).
    pub y: f32,
    /// Total height in pixels across all wrapped visual rows of this logical line.
    pub height: f32,
    /// Height in pixels of the first visual row of this logical line.
    pub first_row_height: f32,
}

/// lite-editor patch: viewport-only metrics published during [`Editor::update`]
/// for aligned line-number gutter and behind-text current-line highlighting.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ViewportMetrics {
    /// Total logical line count in the buffer.
    pub line_count: usize,
    /// Default line height in pixels.
    pub line_height: f32,
    /// Font size in pixels.
    pub font_size: f32,
    /// Zero-based logical line index of the active cursor.
    pub cursor_line: usize,
    /// True when an active selection spans more than one logical line.
    pub has_multiline_selection: bool,
    /// True when the buffer is empty (placeholder text is shown).
    pub is_empty: bool,
    /// Logical lines currently intersecting the viewport.
    pub visible_lines: Vec<VisibleLine>,
}

static LAST_VIEWPORT: OnceLock<RwLock<ViewportMetrics>> = OnceLock::new();

fn viewport_lock() -> &'static RwLock<ViewportMetrics> {
    LAST_VIEWPORT.get_or_init(|| RwLock::new(ViewportMetrics::default()))
}

/// lite-editor patch: return a clone of the most recently laid-out viewport metrics.
pub fn last_viewport_metrics() -> ViewportMetrics {
    viewport_lock()
        .read()
        .map(|guard| guard.clone())
        .unwrap_or_default()
}

fn publish_viewport_metrics(internal: &Internal) {
    let buffer = buffer_from_editor(&internal.editor);
    let metrics = buffer.metrics();
    let default_lh = metrics.line_height.max(1.0);
    let scroll = buffer.scroll();
    let view_height = internal.bounds.height;
    let cursor_line = internal.editor.cursor().line;
    let has_multiline_selection = internal
        .editor
        .selection_bounds()
        .is_some_and(|(start, end)| start.line != end.line);
    let is_empty = buffer.lines.is_empty()
        || (buffer.lines.len() == 1 && buffer.lines[0].text().is_empty());

    let Ok(mut guard) = viewport_lock().write() else {
        return;
    };
    guard.line_count = buffer.lines.len();
    guard.line_height = default_lh;
    guard.font_size = metrics.font_size;
    guard.cursor_line = cursor_line;
    guard.has_multiline_selection = has_multiline_selection;
    guard.is_empty = is_empty;
    guard.visible_lines.clear();

    if let Some(slice) = buffer.lines.get(scroll.line..) {
        let mut line_top = -scroll.vertical;
        for (i, line) in slice.iter().enumerate() {
            let Some(layout) = line.layout_opt() else {
                break;
            };
            let first_row_height = layout
                .first()
                .and_then(|l| l.line_height_opt)
                .unwrap_or(default_lh);
            let total_height = if layout.is_empty() {
                default_lh
            } else {
                layout
                    .iter()
                    .map(|l| l.line_height_opt.unwrap_or(default_lh))
                    .sum()
            };
            let start_y = line_top;
            line_top += total_height;

            // Match cosmic-text `LayoutRunIter`'s exact bottom cutoff so gutter numbers
            // are never emitted for a trailing line whose glyphs fall below the viewport.
            let first_glyph_top = layout
                .first()
                .map(|l| {
                    let lh = l.line_height_opt.unwrap_or(default_lh);
                    let glyph_h = l.max_ascent + l.max_descent;
                    start_y + (lh - glyph_h) / 2.0
                })
                .unwrap_or(start_y);
            if view_height > 0.0 && first_glyph_top > view_height {
                break;
            }
            if start_y + total_height > 0.0 {
                guard.visible_lines.push(VisibleLine {
                    line: scroll.line + i,
                    y: start_y,
                    height: total_height,
                    first_row_height,
                });
            }
        }
    }
}

/// A multi-line text editor.
#[derive(Debug, PartialEq)]
pub struct Editor(Option<Arc<Internal>>);

struct Internal {
    editor: cosmic_text::Editor<'static>,
    selection: RwLock<Option<Selection>>,
    font: Font,
    bounds: Size,
    topmost_line_changed: Option<usize>,
    /// lite-editor patch: contiguous inclusive range of lines holding active highlight spans.
    highlighted_range: Option<(usize, usize)>,
    version: text::Version,
}

impl Editor {
    /// Creates a new empty [`Editor`].
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the buffer of the [`Editor`].
    pub fn buffer(&self) -> &cosmic_text::Buffer {
        buffer_from_editor(&self.internal().editor)
    }

    /// Creates a [`Weak`] reference to the [`Editor`].
    ///
    /// This is useful to avoid cloning the [`Editor`] when
    /// referential guarantees are unnecessary. For instance,
    /// when creating a rendering tree.
    pub fn downgrade(&self) -> Weak {
        let editor = self.internal();

        Weak {
            raw: Arc::downgrade(editor),
            bounds: editor.bounds,
        }
    }

    fn internal(&self) -> &Arc<Internal> {
        self.0
            .as_ref()
            .expect("Editor should always be initialized")
    }

    fn with_internal_mut<T>(
        &mut self,
        f: impl FnOnce(&mut Internal) -> T,
    ) -> T {
        let editor =
            self.0.take().expect("Editor should always be initialized");

        // TODO: Handle multiple strong references somehow
        let mut internal = Arc::try_unwrap(editor)
            .expect("Editor cannot have multiple strong references");

        // Clear cursor cache
        let _ = internal
            .selection
            .write()
            .expect("Write to cursor cache")
            .take();

        let result = f(&mut internal);

        self.0 = Some(Arc::new(internal));

        result
    }
}

impl editor::Editor for Editor {
    type Font = Font;

    fn with_text(text: &str) -> Self {
        let mut buffer = cosmic_text::Buffer::new_empty(cosmic_text::Metrics {
            font_size: 1.0,
            line_height: 1.0,
        });

        let mut font_system =
            text::font_system().write().expect("Write font system");

        // lite-editor patch: give the buffer a zero height before setting the text so
        // cosmic-text shapes only the first line instead of the whole document.
        // The real size is applied on the first `update`.
        buffer.set_size(font_system.raw(), None, Some(0.0));
        buffer.set_tab_width(font_system.raw(), default_tab_width());

        buffer.set_text(
            font_system.raw(),
            text,
            &cosmic_text::Attrs::new(),
            cosmic_text::Shaping::Advanced,
            None,
        );

        Editor(Some(Arc::new(Internal {
            editor: cosmic_text::Editor::new(buffer),
            version: font_system.version(),
            ..Default::default()
        })))
    }

    fn is_empty(&self) -> bool {
        let buffer = self.buffer();

        buffer.lines.is_empty()
            || (buffer.lines.len() == 1 && buffer.lines[0].text().is_empty())
    }

    fn line(&self, index: usize) -> Option<editor::Line<'_>> {
        self.buffer().lines.get(index).map(|line| editor::Line {
            text: Cow::Borrowed(line.text()),
            ending: match line.ending() {
                cosmic_text::LineEnding::Lf => editor::LineEnding::Lf,
                cosmic_text::LineEnding::CrLf => editor::LineEnding::CrLf,
                cosmic_text::LineEnding::Cr => editor::LineEnding::Cr,
                cosmic_text::LineEnding::LfCr => editor::LineEnding::LfCr,
                cosmic_text::LineEnding::None => editor::LineEnding::None,
            },
        })
    }

    fn line_count(&self) -> usize {
        self.buffer().lines.len()
    }

    fn copy(&self) -> Option<String> {
        self.internal().editor.copy_selection()
    }

    fn selection(&self) -> editor::Selection {
        let internal = self.internal();

        if let Ok(Some(cursor)) = internal.selection.read().as_deref() {
            return cursor.clone();
        }

        let cursor = internal.editor.cursor();
        let buffer = buffer_from_editor(&internal.editor);

        let cursor = match internal.editor.selection_bounds() {
            Some((start, end)) => {
                let line_height = buffer.metrics().line_height;
                let selected_lines = end.line - start.line + 1;

                let visual_lines_offset =
                    visual_lines_offset(start.line, buffer);

                let regions = buffer
                    .lines
                    .iter()
                    .skip(start.line)
                    .take(selected_lines)
                    .enumerate()
                    .flat_map(|(i, line)| {
                        highlight_line(
                            line,
                            if i == 0 { start.index } else { 0 },
                            if i == selected_lines - 1 {
                                end.index
                            } else {
                                line.text().len()
                            },
                        )
                    })
                    .enumerate()
                    .filter_map(|(visual_line, (x, width))| {
                        if width > 0.0 {
                            Some(Rectangle {
                                x,
                                width,
                                y: (visual_line as i32 + visual_lines_offset)
                                    as f32
                                    * line_height
                                    - buffer.scroll().vertical,
                                height: line_height,
                            })
                        } else {
                            None
                        }
                    })
                    .collect();

                Selection::Range(regions)
            }
            _ => {
                let line_height = buffer.metrics().line_height;

                let visual_lines_offset =
                    visual_lines_offset(cursor.line, buffer);

                // lite-editor patch: off-screen cursor lines are pruned to keep memory
                // viewport-proportional, so their layout may be `None` when scrolled away.
                let Some(layout) = buffer
                    .lines
                    .get(cursor.line)
                    .and_then(|line| line.layout_opt())
                else {
                    let y = if cursor.line < buffer.scroll().line {
                        -line_height
                    } else {
                        internal.bounds.height + line_height
                    };

                    return Selection::Caret(Point::new(0.0, y));
                };

                let mut lines = layout.iter().enumerate();

                let (visual_line, offset) = lines
                    .find_map(|(i, line)| {
                        let start = line
                            .glyphs
                            .first()
                            .map(|glyph| glyph.start)
                            .unwrap_or(0);
                        let end = line
                            .glyphs
                            .last()
                            .map(|glyph| glyph.end)
                            .unwrap_or(0);

                        let is_cursor_before_start = start > cursor.index;

                        let is_cursor_before_end = match cursor.affinity {
                            cosmic_text::Affinity::Before => {
                                cursor.index <= end
                            }
                            cosmic_text::Affinity::After => cursor.index < end,
                        };

                        if is_cursor_before_start {
                            // Sometimes, the glyph we are looking for is right
                            // between lines. This can happen when a line wraps
                            // on a space.
                            // In that case, we can assume the cursor is at the
                            // end of the previous line.
                            // i is guaranteed to be > 0 because `start` is always
                            // 0 for the first line, so there is no way for the
                            // cursor to be before it.
                            Some((i - 1, layout[i - 1].w))
                        } else if is_cursor_before_end {
                            let offset = line
                                .glyphs
                                .iter()
                                .take_while(|glyph| cursor.index > glyph.start)
                                .map(|glyph| glyph.w)
                                .sum();

                            Some((i, offset))
                        } else {
                            None
                        }
                    })
                    .unwrap_or((
                        layout.len().saturating_sub(1),
                        layout.last().map(|line| line.w).unwrap_or(0.0),
                    ));

                Selection::Caret(Point::new(
                    offset,
                    (visual_lines_offset + visual_line as i32) as f32
                        * line_height
                        - buffer.scroll().vertical,
                ))
            }
        };

        *internal.selection.write().expect("Write to cursor cache") =
            Some(cursor.clone());

        cursor
    }

    fn cursor(&self) -> Cursor {
        let editor = &self.internal().editor;

        let position = {
            let cursor = editor.cursor();

            Position {
                line: cursor.line,
                column: cursor.index,
            }
        };

        let selection = match editor.selection() {
            cosmic_text::Selection::None => None,
            cosmic_text::Selection::Normal(cursor)
            | cosmic_text::Selection::Line(cursor)
            | cosmic_text::Selection::Word(cursor) => Some(Position {
                line: cursor.line,
                column: cursor.index,
            }),
        };

        Cursor {
            position,
            selection,
        }
    }

    fn perform(&mut self, action: Action) {
        let mut font_system =
            text::font_system().write().expect("Write font system");

        self.with_internal_mut(|internal| {
            let editor = &mut internal.editor;

            match action {
                // Motion events
                Action::Move(motion) => {
                    if let Some((start, end)) = editor.selection_bounds() {
                        editor.set_selection(cosmic_text::Selection::None);

                        match motion {
                            // These motions are performed as-is even when a selection
                            // is present
                            Motion::Home
                            | Motion::End
                            | Motion::DocumentStart
                            | Motion::DocumentEnd => {
                                editor.action(
                                    font_system.raw(),
                                    cosmic_text::Action::Motion(to_motion(
                                        motion,
                                    )),
                                );
                            }
                            // Other motions simply move the cursor to one end of the selection
                            _ => editor.set_cursor(match motion.direction() {
                                Direction::Left => start,
                                Direction::Right => end,
                            }),
                        }
                    } else {
                        editor.action(
                            font_system.raw(),
                            cosmic_text::Action::Motion(to_motion(motion)),
                        );
                    }
                }

                // Selection events
                Action::Select(motion) => {
                    let cursor = editor.cursor();

                    if editor.selection_bounds().is_none() {
                        editor.set_selection(cosmic_text::Selection::Normal(
                            cursor,
                        ));
                    }

                    editor.action(
                        font_system.raw(),
                        cosmic_text::Action::Motion(to_motion(motion)),
                    );

                    // Deselect if selection matches cursor position
                    if let Some((start, end)) = editor.selection_bounds()
                        && start.line == end.line
                        && start.index == end.index
                    {
                        editor.set_selection(cosmic_text::Selection::None);
                    }
                }
                Action::SelectWord => {
                    let cursor = editor.cursor();

                    editor.set_selection(cosmic_text::Selection::Word(cursor));
                }
                Action::SelectLine => {
                    let cursor = editor.cursor();

                    editor.set_selection(cosmic_text::Selection::Line(cursor));
                }
                Action::SelectAll => {
                    let buffer = buffer_from_editor(editor);

                    if buffer.lines.len() > 1
                        || buffer
                            .lines
                            .first()
                            .is_some_and(|line| !line.text().is_empty())
                    {
                        let cursor = editor.cursor();

                        editor.set_selection(cosmic_text::Selection::Normal(
                            cosmic_text::Cursor {
                                line: 0,
                                index: 0,
                                ..cursor
                            },
                        ));

                        editor.action(
                            font_system.raw(),
                            cosmic_text::Action::Motion(
                                cosmic_text::Motion::BufferEnd,
                            ),
                        );
                    }
                }

                // Editing events
                Action::Edit(edit) => {
                    let topmost_line_before_edit = editor
                        .selection_bounds()
                        .map(|(start, _)| start)
                        .unwrap_or_else(|| editor.cursor())
                        .line;

                    match edit {
                        Edit::Insert(c) => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Insert(c),
                            );
                        }
                        Edit::Paste(text) => {
                            editor.insert_string(&text, None);
                        }
                        Edit::Indent => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Indent,
                            );
                        }
                        Edit::Unindent => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Unindent,
                            );
                        }
                        Edit::Enter => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Enter,
                            );
                        }
                        Edit::Backspace => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Backspace,
                            );
                        }
                        Edit::Delete => {
                            editor.action(
                                font_system.raw(),
                                cosmic_text::Action::Delete,
                            );
                        }
                    }

                    let cursor = editor.cursor();
                    let selection_start = editor
                        .selection_bounds()
                        .map(|(start, _)| start)
                        .unwrap_or(cursor);

                    internal.topmost_line_changed = Some(
                        selection_start.line.min(topmost_line_before_edit),
                    );
                }

                // Mouse events
                Action::Click(position) => {
                    editor.action(
                        font_system.raw(),
                        cosmic_text::Action::Click {
                            x: position.x as i32,
                            y: position.y as i32,
                        },
                    );
                }
                Action::Drag(position) => {
                    editor.action(
                        font_system.raw(),
                        cosmic_text::Action::Drag {
                            x: position.x as i32,
                            y: position.y as i32,
                        },
                    );

                    // Deselect if selection matches cursor position
                    if let Some((start, end)) = editor.selection_bounds()
                        && start.line == end.line
                        && start.index == end.index
                    {
                        editor.set_selection(cosmic_text::Selection::None);
                    }
                }
                Action::Scroll { lines } => {
                    editor.action(
                        font_system.raw(),
                        cosmic_text::Action::Scroll {
                            pixels: lines as f32
                                * buffer_from_editor(editor)
                                    .metrics()
                                    .line_height,
                        },
                    );
                }
            }
        });
    }

    fn move_to(&mut self, cursor: Cursor) {
        self.with_internal_mut(|internal| {
            // TODO: Expose `Affinity`
            let target_line = cursor.position.line;
            internal.editor.set_cursor(cosmic_text::Cursor {
                line: target_line,
                index: cursor.position.column,
                affinity: cosmic_text::Affinity::Before,
            });

            // lite-editor patch: clear selection when caller passes `None`.
            match cursor.selection {
                Some(selection) => {
                    internal
                        .editor
                        .set_selection(cosmic_text::Selection::Normal(
                            cosmic_text::Cursor {
                                line: selection.line,
                                index: selection.column,
                                affinity: cosmic_text::Affinity::Before,
                            },
                        ));
                }
                None => {
                    internal
                        .editor
                        .set_selection(cosmic_text::Selection::None);
                }
            }

            // lite-editor patch: when jumping outside the current viewport, move
            // `scroll.line` directly near the target (roughly centered) so cosmic-text's
            // `shape_until_cursor` does not shape every intermediate line on huge files.
            // If the caller supplied a preserved top line (after rebuilding the buffer),
            // apply it directly so the viewport never jumps to put the cursor at the bottom.
            let buffer = buffer_mut_from_editor(&mut internal.editor);
            let preserved = NEXT_SCROLL_LINE.swap(usize::MAX, Ordering::Relaxed);
            if preserved != usize::MAX {
                buffer.set_scroll(cosmic_text::Scroll {
                    line: preserved.min(buffer.lines.len().saturating_sub(1)),
                    vertical: 0.0,
                    horizontal: 0.0,
                });
            } else {
                let line_h = buffer.metrics().line_height.max(1.0);
                let view_h = if internal.bounds.height > 0.0 {
                    internal.bounds.height
                } else {
                    0.0
                };
                if view_h > 0.0 {
                    let visible = (view_h / line_h).ceil().max(1.0) as usize;
                    let scroll = buffer.scroll();
                    if target_line < scroll.line || target_line >= scroll.line.saturating_add(visible) {
                        buffer.set_scroll(cosmic_text::Scroll {
                            line: target_line.saturating_sub(visible / 2),
                            vertical: 0.0,
                            horizontal: 0.0,
                        });
                    }
                }
            }
        });
    }

    fn bounds(&self) -> Size {
        self.internal().bounds
    }

    fn min_bounds(&self) -> Size {
        let internal = self.internal();

        let (bounds, _has_rtl) =
            text::measure(buffer_from_editor(&internal.editor));

        bounds
    }

    fn update(
        &mut self,
        new_bounds: Size,
        new_font: Font,
        new_size: Pixels,
        new_line_height: LineHeight,
        new_wrapping: Wrapping,
        new_highlighter: &mut impl Highlighter,
    ) {
        self.with_internal_mut(|internal| {
            let mut font_system =
                text::font_system().write().expect("Write font system");

            let buffer = buffer_mut_from_editor(&mut internal.editor);

            if font_system.version() != internal.version {
                log::trace!("Updating `FontSystem` of `Editor`...");

                for line in buffer.lines.iter_mut() {
                    line.reset();
                }

                internal.version = font_system.version();
                internal.topmost_line_changed = Some(0);
                internal.highlighted_range = None;
            }

            if new_font != internal.font {
                log::trace!("Updating font of `Editor`...");

                for line in buffer.lines.iter_mut() {
                    let _ = line.set_attrs_list(cosmic_text::AttrsList::new(
                        &text::to_attributes(new_font),
                    ));
                }

                internal.font = new_font;
                internal.topmost_line_changed = Some(0);
                internal.highlighted_range = None;
            }

            let metrics = buffer.metrics();
            let new_line_height = new_line_height.to_absolute(new_size);

            if new_size.0 != metrics.font_size
                || new_line_height.0 != metrics.line_height
            {
                log::trace!("Updating `Metrics` of `Editor`...");

                buffer.set_metrics(
                    font_system.raw(),
                    cosmic_text::Metrics::new(new_size.0, new_line_height.0),
                );
            }

            let new_wrap = text::to_wrap(new_wrapping);

            if new_wrap != buffer.wrap() {
                log::trace!("Updating `Wrap` strategy of `Editor`...");

                buffer.set_wrap(font_system.raw(), new_wrap);
            }

            // lite-editor patch: keep visual tab width in sync with editor settings.
            let desired_tab_width = default_tab_width();
            if desired_tab_width != buffer.tab_width() {
                buffer.set_tab_width(font_system.raw(), desired_tab_width);
            }

            if new_bounds != internal.bounds {
                log::trace!("Updating size of `Editor`...");

                buffer.set_size(
                    font_system.raw(),
                    Some(new_bounds.width),
                    Some(new_bounds.height),
                );

                internal.bounds = new_bounds;
            }

            if let Some(topmost_line_changed) =
                internal.topmost_line_changed.take()
            {
                log::trace!(
                    "Notifying highlighter of line \
                    change: {topmost_line_changed}"
                );

                new_highlighter.change_line(topmost_line_changed);
            }

            // lite-editor patch: prune shaping of lines outside the viewport so memory
            // stays proportional to what is visible, not to the file size.
            internal.editor.shape_as_needed(font_system.raw(), true);

            // lite-editor patch: publish viewport-only line geometry for gutter and
            // current-line highlight rendering on the same frame.
            publish_viewport_metrics(internal);
        });
    }

    fn highlight<H: Highlighter>(
        &mut self,
        font: Self::Font,
        highlighter: &mut H,
        format_highlight: impl Fn(&H::Highlight) -> highlighter::Format<Self::Font>,
    ) {
        let internal = self.internal();
        let buffer = buffer_from_editor(&internal.editor);

        let scroll = buffer.scroll();
        let mut window = (internal.bounds.height / buffer.metrics().line_height)
            .ceil() as i32;

        // lite-editor patch: stop cleanly if a visible line is unshaped/pruned or
        // `scroll.line` is past the end of the buffer.
        let Some(visible_slice) = buffer.lines.get(scroll.line..) else {
            return;
        };

        let mut last_visible_line = scroll.line;
        let mut found_any = false;

        for (i, line) in visible_slice.iter().enumerate() {
            let Some(layout) = line.layout_opt() else {
                break;
            };

            let visible_lines = layout.len() as i32;
            last_visible_line = scroll.line + i;
            found_any = true;

            if window > visible_lines {
                window -= visible_lines;
            } else {
                break;
            }
        }

        if !found_any {
            return;
        }

        let current_line = highlighter.current_line();
        if !viewport_only_highlight() {
            if current_line > last_visible_line {
                return;
            }

            let editor =
                self.0.take().expect("Editor should always be initialized");
            let mut internal = Arc::try_unwrap(editor)
                .expect("Editor cannot have multiple strong references");
            let mut font_system =
                text::font_system().write().expect("Write font system");
            let attributes = text::to_attributes(font);

            for line in &mut buffer_mut_from_editor(&mut internal.editor).lines
                [current_line..=last_visible_line]
            {
                apply_line_highlights(
                    line,
                    &attributes,
                    highlighter,
                    &format_highlight,
                );
            }

            internal.editor.shape_as_needed(font_system.raw(), true);
            self.0 = Some(Arc::new(internal));
            return;
        }

        // lite-editor patch: bidirectional O(viewport) highlighting with off-screen AttrsList pruning.
        let vis_start = scroll.line;
        let vis_end = last_visible_line;
        let max_line = buffer.lines.len().saturating_sub(1);
        let keep_start = vis_start.saturating_sub(HIGHLIGHT_MARGIN_LINES);
        let keep_end = (vis_end + HIGHLIGHT_MARGIN_LINES).min(max_line);

        if current_line == usize::MAX && internal.highlighted_range.is_none() {
            return;
        }
        if current_line > vis_end
            && current_line != usize::MAX
            && internal.highlighted_range.is_some_and(|(hs, he)| {
                hs <= vis_start
                    && vis_end <= he
                    && hs >= keep_start
                    && he <= keep_end
            })
        {
            return;
        }

        let editor =
            self.0.take().expect("Editor should always be initialized");
        let mut internal = Arc::try_unwrap(editor)
            .expect("Editor cannot have multiple strong references");
        let mut font_system =
            text::font_system().write().expect("Write font system");
        let attributes = text::to_attributes(font);

        {
            let lines = &mut buffer_mut_from_editor(&mut internal.editor).lines;

            // Highlighter deactivated: clear any previously applied spans and return.
            if current_line == usize::MAX {
                if let Some((hs, he)) = internal.highlighted_range.take() {
                    reset_attrs_range(lines, hs, he.min(max_line), &attributes);
                }
                internal.editor.shape_as_needed(font_system.raw(), true);
                self.0 = Some(Arc::new(internal));
                return;
            }

            // Invalidate dirty tail when settings changed (`0`) or an edit occurred (`edited`).
            if current_line == 0 {
                if let Some((hs, he)) = internal.highlighted_range.take() {
                    for (idx, line) in lines
                        .iter_mut()
                        .enumerate()
                        .take(he.min(max_line) + 1)
                        .skip(hs)
                    {
                        if idx < vis_start || idx > vis_end {
                            let _ = line.set_attrs_list(
                                cosmic_text::AttrsList::new(&attributes),
                            );
                        }
                    }
                }
            } else if current_line < HIGHLIGHTER_CLEAN_SENTINEL
                && let Some((hs, he)) = internal.highlighted_range
            {
                let he_clamped = he.min(max_line);
                for (idx, line) in lines
                    .iter_mut()
                    .enumerate()
                    .take(he_clamped + 1)
                    .skip(hs.max(current_line))
                {
                    if idx < vis_start || idx > vis_end {
                        let _ = line.set_attrs_list(
                            cosmic_text::AttrsList::new(&attributes),
                        );
                    }
                }
                internal.highlighted_range = (hs < current_line)
                    .then(|| (hs, he_clamped.min(current_line - 1)));
            }

            // Prune off-screen AttrsList allocations outside `keep_start..=keep_end`.
            if let Some((hs, he)) = internal.highlighted_range {
                let he_clamped = he.min(max_line);
                if hs < keep_start {
                    reset_attrs_range(
                        lines,
                        hs,
                        (keep_start - 1).min(he_clamped),
                        &attributes,
                    );
                }
                if he_clamped > keep_end {
                    reset_attrs_range(
                        lines,
                        (keep_end + 1).max(hs),
                        he_clamped,
                        &attributes,
                    );
                }
                let nhs = hs.max(keep_start);
                let nhe = he_clamped.min(keep_end);
                internal.highlighted_range =
                    (nhs <= nhe).then_some((nhs, nhe));
            }

            // If a short jump left a gap between the kept range and the visible range,
            // drop the old range so `highlighted_range` always stays contiguous.
            if let Some((hs, he)) = internal.highlighted_range
                && (he.saturating_add(1) < vis_start
                    || vis_end.saturating_add(1) < hs)
            {
                reset_attrs_range(lines, hs, he.min(max_line), &attributes);
                internal.highlighted_range = None;
            }

            let mut missing: [(usize, usize); 2] = [(0, 0); 2];
            let mut missing_len = 0usize;
            let new_range = match internal.highlighted_range {
                None => {
                    missing[0] = (vis_start, vis_end);
                    missing_len = 1;
                    (vis_start, vis_end)
                }
                Some((hs, he)) => {
                    if vis_start < hs {
                        missing[missing_len] = (vis_start, hs - 1);
                        missing_len += 1;
                    }
                    if he < vis_end {
                        missing[missing_len] = (he + 1, vis_end);
                        missing_len += 1;
                    }
                    (hs.min(vis_start), he.max(vis_end))
                }
            };

            if missing_len > 0 {
                if capture_highlight_window()
                    && let Ok(mut guard) = highlight_window_lock().write()
                {
                    guard.start_line = keep_start;
                    guard.lines.clear();
                    guard.lines.extend(
                        lines[keep_start..=keep_end]
                            .iter()
                            .map(|l| l.text().to_owned()),
                    );
                }

                for &(r_start, r_end) in &missing[..missing_len] {
                    highlighter.change_line(r_start);
                    for line in &mut lines[r_start..=r_end] {
                        apply_line_highlights(
                            line,
                            &attributes,
                            highlighter,
                            &format_highlight,
                        );
                    }
                }
                highlighter.change_line(HIGHLIGHTER_CLEAN_SENTINEL);
                internal.highlighted_range = Some(new_range);
            }
        }

        // lite-editor patch: prune shaping outside the viewport after highlighting too.
        internal.editor.shape_as_needed(font_system.raw(), true);

        self.0 = Some(Arc::new(internal));
    }
}

fn reset_attrs_range(
    lines: &mut [cosmic_text::BufferLine],
    start: usize,
    end_inclusive: usize,
    attributes: &cosmic_text::Attrs<'_>,
) {
    if start > end_inclusive || start >= lines.len() {
        return;
    }
    let end = end_inclusive.min(lines.len() - 1);
    for line in &mut lines[start..=end] {
        let _ = line.set_attrs_list(cosmic_text::AttrsList::new(attributes));
    }
}

fn apply_line_highlights<H: Highlighter>(
    line: &mut cosmic_text::BufferLine,
    attributes: &cosmic_text::Attrs<'_>,
    highlighter: &mut H,
    format_highlight: &impl Fn(&H::Highlight) -> highlighter::Format<Font>,
) {
    let mut list = cosmic_text::AttrsList::new(attributes);

    for (range, highlight) in highlighter.highlight_line(line.text()) {
        let format = format_highlight(&highlight);

        if format.color.is_some() || format.font.is_some() {
            list.add_span(
                range,
                &cosmic_text::Attrs {
                    color_opt: format.color.map(text::to_color),
                    ..if let Some(font) = format.font {
                        text::to_attributes(font)
                    } else {
                        attributes.clone()
                    }
                },
            );
        }
    }

    let _ = line.set_attrs_list(list);
}

impl Default for Editor {
    fn default() -> Self {
        Self(Some(Arc::new(Internal::default())))
    }
}

impl PartialEq for Internal {
    fn eq(&self, other: &Self) -> bool {
        self.font == other.font
            && self.bounds == other.bounds
            && buffer_from_editor(&self.editor).metrics()
                == buffer_from_editor(&other.editor).metrics()
    }
}

impl Default for Internal {
    fn default() -> Self {
        Self {
            editor: cosmic_text::Editor::new(cosmic_text::Buffer::new_empty(
                cosmic_text::Metrics {
                    font_size: 1.0,
                    line_height: 1.0,
                },
            )),
            selection: RwLock::new(None),
            font: Font::default(),
            bounds: Size::ZERO,
            topmost_line_changed: None,
            highlighted_range: None,
            version: text::Version::default(),
        }
    }
}

impl fmt::Debug for Internal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Internal")
            .field("font", &self.font)
            .field("bounds", &self.bounds)
            .finish()
    }
}

/// A weak reference to an [`Editor`].
#[derive(Debug, Clone)]
pub struct Weak {
    raw: sync::Weak<Internal>,
    /// The bounds of the [`Editor`].
    pub bounds: Size,
}

impl Weak {
    /// Tries to update the reference into an [`Editor`].
    pub fn upgrade(&self) -> Option<Editor> {
        self.raw.upgrade().map(Some).map(Editor)
    }
}

impl PartialEq for Weak {
    fn eq(&self, other: &Self) -> bool {
        match (self.raw.upgrade(), other.raw.upgrade()) {
            (Some(p1), Some(p2)) => p1 == p2,
            _ => false,
        }
    }
}

fn highlight_line(
    line: &cosmic_text::BufferLine,
    from: usize,
    to: usize,
) -> impl Iterator<Item = (f32, f32)> + '_ {
    let layout = line.layout_opt().map(Vec::as_slice).unwrap_or_default();

    layout.iter().map(move |visual_line| {
        let start = visual_line
            .glyphs
            .first()
            .map(|glyph| glyph.start)
            .unwrap_or(0);
        let end = visual_line
            .glyphs
            .last()
            .map(|glyph| glyph.end)
            .unwrap_or(0);

        let range = start.max(from)..end.min(to);

        if range.is_empty() {
            (0.0, 0.0)
        } else if range.start == start && range.end == end {
            (0.0, visual_line.w)
        } else {
            let first_glyph = visual_line
                .glyphs
                .iter()
                .position(|glyph| range.start <= glyph.start)
                .unwrap_or(0);

            let mut glyphs = visual_line.glyphs.iter();

            let x =
                glyphs.by_ref().take(first_glyph).map(|glyph| glyph.w).sum();

            let width: f32 = glyphs
                .take_while(|glyph| range.end > glyph.start)
                .map(|glyph| glyph.w)
                .sum();

            (x, width)
        }
    })
}

fn visual_lines_offset(line: usize, buffer: &cosmic_text::Buffer) -> i32 {
    let scroll = buffer.scroll();

    let start = scroll.line.min(line);
    let end = scroll.line.max(line);

    let visual_lines_offset: usize = buffer.lines[start..]
        .iter()
        .take(end - start)
        .map(|line| line.layout_opt().map(Vec::len).unwrap_or_default())
        .sum();

    visual_lines_offset as i32 * if scroll.line < line { 1 } else { -1 }
}

fn to_motion(motion: Motion) -> cosmic_text::Motion {
    match motion {
        Motion::Left => cosmic_text::Motion::Left,
        Motion::Right => cosmic_text::Motion::Right,
        Motion::Up => cosmic_text::Motion::Up,
        Motion::Down => cosmic_text::Motion::Down,
        Motion::WordLeft => cosmic_text::Motion::LeftWord,
        Motion::WordRight => cosmic_text::Motion::RightWord,
        Motion::Home => cosmic_text::Motion::Home,
        Motion::End => cosmic_text::Motion::End,
        Motion::PageUp => cosmic_text::Motion::PageUp,
        Motion::PageDown => cosmic_text::Motion::PageDown,
        Motion::DocumentStart => cosmic_text::Motion::BufferStart,
        Motion::DocumentEnd => cosmic_text::Motion::BufferEnd,
    }
}

fn buffer_from_editor<'a, 'b>(
    editor: &'a impl cosmic_text::Edit<'b>,
) -> &'a cosmic_text::Buffer
where
    'b: 'a,
{
    match editor.buffer_ref() {
        cosmic_text::BufferRef::Owned(buffer) => buffer,
        cosmic_text::BufferRef::Borrowed(buffer) => buffer,
        cosmic_text::BufferRef::Arc(buffer) => buffer,
    }
}

fn buffer_mut_from_editor<'a, 'b>(
    editor: &'a mut impl cosmic_text::Edit<'b>,
) -> &'a mut cosmic_text::Buffer
where
    'b: 'a,
{
    match editor.buffer_ref_mut() {
        cosmic_text::BufferRef::Owned(buffer) => buffer,
        cosmic_text::BufferRef::Borrowed(buffer) => buffer,
        cosmic_text::BufferRef::Arc(_buffer) => unreachable!(),
    }
}
