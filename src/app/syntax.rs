//! Active-tab Tree-sitter synchronization and incremental edit delta tracking (`F5.1`–`F5.3`).

use iced::widget::text_editor::{self, Action, Edit, Position};
use iced_graphics::text::editor as gfx_editor;
use tree_sitter::Point;

use super::Editor;
use crate::syntax::EditDelta;

impl Editor {
    /// Parse (or switch to `> 256 KB` windowed mode / clear on plain text) for the active tab.
    pub(super) fn sync_active_syntax(&mut self) {
        let pack = self
            .active_doc()
            .path
            .as_deref()
            .and_then(|p| self.languages.for_path(p))
            .cloned();
        let enabled = self.settings.syntax_highlighting;
        let line_count = self.content.line_count();
        let content = &self.content;
        self.syntax
            .sync_document(pack.as_ref(), enabled, line_count, |row| {
                content.line(row).map(|l| l.text)
            });
        gfx_editor::set_capture_highlight_window(self.syntax.snapshot().is_active());
    }

    /// Unload any cached `grammar.dll` no longer used by any open tab (`F8.5`, `R1.2.8`).
    pub(super) fn prune_unused_grammars(&mut self) {
        if !self.settings.syntax_highlighting {
            self.syntax.retain_languages(|_| false);
            return;
        }
        let languages = &self.languages;
        let tabs = &self.tabs;
        self.syntax.retain_languages(|lang_id| {
            tabs.iter().any(|tab| {
                tab.doc
                    .path
                    .as_deref()
                    .and_then(|p| languages.for_path(p))
                    .is_some_and(|pack| pack.manifest.id == lang_id)
            })
        });
    }

    /// Perform an `Edit` on `self.content` and apply an incremental [`EditDelta`] to `self.syntax`.
    pub(super) fn perform_edit_with_syntax(&mut self, edit: Edit) {
        let pre = capture_pre_edit(&self.content, &edit);
        self.content.perform(Action::Edit(edit));

        if !self.settings.syntax_highlighting {
            return;
        }
        let Some((start_pos, old_end_pos, deleted_bytes)) = pre else {
            // Non-incremental edit variant (`Indent` / `Unindent` action) falls back to full sync.
            self.sync_active_syntax();
            return;
        };

        let after = self.content.cursor().position;
        let inserted_bytes = byte_span_between(&self.content, start_pos, after);
        let delta = EditDelta {
            start: to_point(start_pos),
            old_end: to_point(old_end_pos),
            new_end: to_point(after),
            deleted_bytes,
            inserted_bytes,
        };
        let line_count = self.content.line_count();
        let content = &self.content;
        self.syntax
            .apply_incremental_edit(delta, line_count, |row| content.line(row).map(|l| l.text));
        gfx_editor::set_capture_highlight_window(self.syntax.snapshot().is_active());
    }
}

fn to_point(p: Position) -> Point {
    Point::new(p.line, p.column)
}

fn ordered_positions(a: Position, b: Position) -> (Position, Position) {
    if (a.line, a.column) <= (b.line, b.column) {
        (a, b)
    } else {
        (b, a)
    }
}

/// Compute `(start_pos, old_end_pos, deleted_bytes)` immediately before `edit` is applied.
fn capture_pre_edit(
    content: &text_editor::Content,
    edit: &Edit,
) -> Option<(Position, Position, usize)> {
    let cursor = content.cursor();
    let pos = cursor.position;

    if let Some(sel) = cursor.selection
        && sel != pos
    {
        if matches!(edit, Edit::Indent | Edit::Unindent) {
            return None;
        }
        let (s, e) = ordered_positions(pos, sel);
        let deleted = byte_span_between(content, s, e);
        return Some((s, e, deleted));
    }

    match edit {
        Edit::Insert(_) | Edit::Paste(_) | Edit::Enter => Some((pos, pos, 0)),
        Edit::Backspace => {
            if pos.column > 0 {
                let prev_col = content
                    .line(pos.line)
                    .and_then(|l| {
                        let clamped = pos.column.min(l.text.len());
                        l.text[..clamped].char_indices().next_back().map(|(i, _)| i)
                    })
                    .unwrap_or(0);
                let start = Position {
                    line: pos.line,
                    column: prev_col,
                };
                Some((start, pos, pos.column.saturating_sub(prev_col)))
            } else if pos.line > 0 {
                let prev_len = content
                    .line(pos.line - 1)
                    .map(|l| l.text.len())
                    .unwrap_or(0);
                let start = Position {
                    line: pos.line - 1,
                    column: prev_len,
                };
                Some((start, pos, 1))
            } else {
                Some((pos, pos, 0))
            }
        }
        Edit::Delete => {
            let cur_len = content.line(pos.line).map(|l| l.text.len()).unwrap_or(0);
            if pos.column < cur_len {
                let ch_len = content
                    .line(pos.line)
                    .and_then(|l| l.text[pos.column..].chars().next().map(char::len_utf8))
                    .unwrap_or(0);
                let end = Position {
                    line: pos.line,
                    column: pos.column + ch_len,
                };
                Some((pos, end, ch_len))
            } else if pos.line + 1 < content.line_count() {
                let start = Position {
                    line: pos.line,
                    column: cur_len,
                };
                let end = Position {
                    line: pos.line + 1,
                    column: 0,
                };
                Some((start, end, 1))
            } else {
                Some((pos, pos, 0))
            }
        }
        Edit::Indent | Edit::Unindent => None,
    }
}

/// Exact `\n`-normalized byte distance between two ordered `(line, byte_column)` positions.
fn byte_span_between(content: &text_editor::Content, start: Position, end: Position) -> usize {
    if (end.line, end.column) <= (start.line, start.column) {
        return 0;
    }
    if start.line == end.line {
        return end.column.saturating_sub(start.column);
    }

    let first_len = content
        .line(start.line)
        .map(|l| l.text.len().saturating_sub(start.column))
        .unwrap_or(0);
    let mut total = first_len + 1; // +1 for `\n`
    for row in (start.line + 1)..end.line {
        let len = content.line(row).map(|l| l.text.len()).unwrap_or(0);
        total += len + 1;
    }
    let last_col = content
        .line(end.line)
        .map(|l| end.column.min(l.text.len()))
        .unwrap_or(0);
    total + last_col
}
