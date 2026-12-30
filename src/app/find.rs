//! Find and Replace (`Ctrl+F` / `Ctrl+H` / `F3` / `Shift+F3`) state and actions.

use iced::Task;
use iced::widget::operation;
use iced::widget::text_editor::{self, Cursor, Edit, Position};

use super::goto::EDITOR_INPUT_ID;
use super::{Editor, Message};
use crate::core::history;
use crate::core::search::{self, LIVE_SEARCH_MAX_BYTES, SearchMatch, SearchOptions, SearchResults};

/// Widget id for the Find query text input.
pub const FIND_INPUT_ID: &str = "find-query-input";
/// Widget id for the Replace text input.
pub const REPLACE_INPUT_ID: &str = "replace-value-input";

/// Ephemeral state for the inline Find / Replace bar.
#[derive(Debug, Default)]
pub struct FindState {
    pub open: bool,
    pub replace_mode: bool,
    pub opts: SearchOptions,
    pub replacement: String,
    pub results: SearchResults,
    pub active: Option<usize>,
    pub error: Option<String>,
}

impl Editor {
    /// Open Find or Replace bar, closing Go to Line to keep a single top-bar slot.
    pub(super) fn open_find(&mut self, replace_mode: bool) -> Task<Message> {
        self.goto.open = false;
        self.goto.error = None;
        self.find.open = true;
        self.find.replace_mode = replace_mode;

        // Pre-fill from a single-line selection if present; otherwise keep prior query.
        if let Some(sel) = self.content.selection()
            && !sel.is_empty()
            && !sel.contains('\n')
            && !sel.contains('\r')
        {
            self.find.opts.query = sel;
        }

        self.refresh_find(false);
        Task::batch([
            operation::focus(FIND_INPUT_ID),
            operation::select_all(FIND_INPUT_ID),
        ])
    }

    /// Close the Find / Replace bar, release cached match ranges (`R1.2.8`), and focus editor.
    pub(super) fn close_find(&mut self) -> Task<Message> {
        self.find.open = false;
        self.find.error = None;
        self.find.results = SearchResults::default();
        self.find.active = None;
        operation::focus(EDITOR_INPUT_ID)
    }

    /// Dispatch Find / Replace UI messages.
    pub(super) fn handle_find_message(&mut self, msg: Message) -> Task<Message> {
        match msg {
            Message::FindQueryChanged(q) => {
                self.find.opts.query = q;
                self.maybe_live_find();
                Task::none()
            }
            Message::FindReplaceChanged(r) => {
                self.find.replacement = r;
                Task::none()
            }
            Message::FindSubmit => self.find_next(),
            Message::FindNext => self.find_next(),
            Message::FindPrev => self.find_prev(),
            Message::FindToggleCase => {
                self.find.opts.match_case = !self.find.opts.match_case;
                self.refresh_find(false);
                Task::none()
            }
            Message::FindToggleWholeWord => {
                self.find.opts.whole_word = !self.find.opts.whole_word;
                self.refresh_find(false);
                Task::none()
            }
            Message::FindToggleRegex => {
                self.find.opts.use_regex = !self.find.opts.use_regex;
                self.refresh_find(false);
                Task::none()
            }
            Message::FindClose => self.close_find(),
            Message::ReplaceCurrent => self.replace_current(),
            Message::ReplaceAll => self.replace_all(),
            _ => Task::none(),
        }
    }

    /// Re-run search only for files within [`LIVE_SEARCH_MAX_BYTES`].
    pub(super) fn maybe_live_find(&mut self) {
        if self.active_doc().bytes <= LIVE_SEARCH_MAX_BYTES as u64 {
            self.refresh_find(false);
        }
    }

    /// Recompute cached matches and update `active` index without moving the cursor
    /// unless `jump` is requested.
    pub(super) fn refresh_find(&mut self, jump: bool) {
        if self.find.opts.query.is_empty() {
            self.find.results = SearchResults::default();
            self.find.active = None;
            self.find.error = None;
            return;
        }
        let text = self.content.text();
        match search::find_all(&text, &self.find.opts) {
            Ok(results) => {
                self.find.error = None;
                let cursor_byte = cursor_start_byte(&text, self.content.cursor());
                self.find.active = search::find_next_index(&results.matches, cursor_byte);
                self.find.results = results;
                if jump && let Some(idx) = self.find.active {
                    self.select_match(idx);
                }
            }
            Err(err) => {
                self.find.error = Some(err);
                self.find.results = SearchResults::default();
                self.find.active = None;
            }
        }
    }

    /// Jump to the next match (wrapping around).
    pub(super) fn find_next(&mut self) -> Task<Message> {
        if self.find.opts.query.is_empty() {
            return self.open_find(false);
        }
        let text = self.content.text();
        if let Err(err) = self.ensure_results(&text) {
            self.find.error = Some(err);
            return Task::none();
        }
        let cursor = self.content.cursor();
        let after = cursor_end_byte(&text, cursor);
        let next = search::find_next_index(&self.find.results.matches, after);
        self.find.active = next;
        if let Some(idx) = next {
            self.select_match(idx);
        }
        Task::none()
    }

    /// Jump to the previous match (wrapping around).
    pub(super) fn find_prev(&mut self) -> Task<Message> {
        if self.find.opts.query.is_empty() {
            return self.open_find(false);
        }
        let text = self.content.text();
        if let Err(err) = self.ensure_results(&text) {
            self.find.error = Some(err);
            return Task::none();
        }
        let cursor = self.content.cursor();
        let before = cursor_start_byte(&text, cursor);
        let prev = search::find_prev_index(&self.find.results.matches, before);
        self.find.active = prev;
        if let Some(idx) = prev {
            self.select_match(idx);
        }
        Task::none()
    }

    /// Replace the active match (or jump to the first match if none is selected),
    /// then advance to the next match.
    pub(super) fn replace_current(&mut self) -> Task<Message> {
        if self.find.opts.query.is_empty() {
            return Task::none();
        }
        let text = self.content.text();
        if let Err(err) = self.ensure_results(&text) {
            self.find.error = Some(err);
            return Task::none();
        }
        let Some(idx) = self.find.active else {
            return Task::none();
        };
        let Some(&m) = self.find.results.matches.get(idx) else {
            return Task::none();
        };

        // If the current selection doesn't match `m`, select `m` first so Replace is predictable.
        let cursor = self.content.cursor();
        let (sel_s, sel_e) = (
            cursor_start_byte(&text, cursor),
            cursor_end_byte(&text, cursor),
        );
        if sel_s != m.start_byte || sel_e != m.end_byte {
            self.select_match(idx);
            return Task::none();
        }

        let (new_text, end_byte) =
            match search::replace_one(&text, &m, &self.find.replacement, &self.find.opts) {
                Ok(res) => res,
                Err(err) => {
                    self.find.error = Some(err);
                    return Task::none();
                }
            };

        self.active_tab_mut()
            .history
            .before_edit(&Edit::Paste(Default::default()), || (text, cursor));
        self.content = text_editor::Content::with_text(&new_text);
        self.sync_active_syntax();
        self.enforce_undo_budget();
        self.warn_if_undo_disabled();

        // Recompute matches and advance to the next match after the replacement.
        if let Ok(results) = search::find_all(&new_text, &self.find.opts) {
            self.find.error = None;
            let next = search::find_next_index(&results.matches, end_byte);
            self.find.active = next;
            self.find.results = results;
            if let Some(next_idx) = next {
                self.select_match(next_idx);
            }
        }
        self.sync_tab_backup(self.active)
    }

    /// Replace every match in the document (beyond the 10k display cap) as one undo step.
    pub(super) fn replace_all(&mut self) -> Task<Message> {
        if self.find.opts.query.is_empty() {
            return Task::none();
        }
        let text = self.content.text();
        let (new_text, count) =
            match search::replace_all(&text, &self.find.opts, &self.find.replacement) {
                Ok(res) => res,
                Err(err) => {
                    self.find.error = Some(err);
                    return Task::none();
                }
            };
        if count == 0 {
            self.find.results = SearchResults::default();
            self.find.active = None;
            self.status = Some("No matches replaced".into());
            return Task::none();
        }

        let cursor = self.content.cursor();
        self.active_tab_mut()
            .history
            .before_edit(&Edit::Paste(Default::default()), || (text, cursor));
        self.content = text_editor::Content::with_text(&new_text);
        self.sync_active_syntax();
        self.enforce_undo_budget();
        self.find.results = SearchResults::default();
        self.find.active = None;
        self.find.error = None;
        self.status = Some(format!(
            "Replaced {count} match{}",
            if count == 1 { "" } else { "es" }
        ));
        self.warn_if_undo_disabled();
        self.sync_tab_backup(self.active)
    }

    fn ensure_results(&mut self, text: &str) -> Result<(), String> {
        let results = search::find_all(text, &self.find.opts)?;
        self.find.error = None;
        if self.find.results != results {
            self.find.results = results;
        }
        Ok(())
    }

    fn select_match(&mut self, idx: usize) {
        let Some(m): Option<&SearchMatch> = self.find.results.matches.get(idx) else {
            return;
        };
        self.content.move_to(Cursor {
            position: Position {
                line: m.end_line,
                column: m.end_col,
            },
            selection: Some(Position {
                line: m.start_line,
                column: m.start_col,
            }),
        });
    }

    fn warn_if_undo_disabled(&mut self) {
        if self.active_tab().history.too_large {
            self.status = Some(format!(
                "Undo is off for files over {} MB",
                history::MAX_HISTORY_BYTES / (1024 * 1024),
            ));
        }
    }
}

fn cursor_bounds(text: &str, cursor: Cursor) -> (usize, usize) {
    let p = search::line_col_to_byte(text, cursor.position.line, cursor.position.column);
    let Some(s) = cursor.selection else {
        return (p, p);
    };
    let q = search::line_col_to_byte(text, s.line, s.column);
    (p.min(q), p.max(q))
}

fn cursor_start_byte(text: &str, cursor: Cursor) -> usize {
    cursor_bounds(text, cursor).0
}

fn cursor_end_byte(text: &str, cursor: Cursor) -> usize {
    cursor_bounds(text, cursor).1
}
