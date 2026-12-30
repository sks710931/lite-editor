//! Async external document formatting (`Shift+Alt+F`) with stale-edit protection
//! and single-step undo recording (`F6.1` / `F6.2`).

use std::path::Path;
use std::time::Duration;

use iced::Task;
use iced::widget::text_editor::{self, Cursor, Edit, Position};
use iced_graphics::text::editor as gfx_editor;

use super::tabs::InactiveBuffer;
use super::{Editor, Message};
use crate::core::tabs::TabId;
use crate::core::{format, history};
use crate::platform;
use crate::plugins::PLAIN_TEXT_LABEL;

impl Editor {
    /// Start formatting the active tab asynchronously with the configured external formatter.
    pub(super) fn format_document(&mut self) -> Task<Message> {
        if self.active_tab().formatting {
            return Task::none();
        }
        if self.active_doc().bytes as usize > format::MAX_FORMAT_BYTES {
            self.status = Some(format!(
                "Document exceeds {} MB formatting limit",
                format::MAX_FORMAT_BYTES / (1024 * 1024),
            ));
            return Task::none();
        }

        let path = self.active_doc().path.clone();
        let pack = path.as_deref().and_then(|p| self.languages.for_path(p));
        let lang_label = pack
            .map(|p| p.manifest.name.as_str())
            .unwrap_or(PLAIN_TEXT_LABEL);
        let lookup_key = pack
            .map(|p| p.manifest.id.as_str())
            .unwrap_or(PLAIN_TEXT_LABEL);
        let edition = if pack.is_some_and(|p| p.manifest.id == "rust") {
            format::detect_rust_edition(path.as_deref())
        } else {
            None
        };
        let Some(spec) = format::resolve_formatter(
            &self.languages,
            lookup_key,
            &self.settings.formatters,
            path.as_deref(),
            edition,
        ) else {
            self.status = Some(format!("No formatter configured for {lang_label}"));
            return Task::none();
        };

        let input = self.content.text();
        if input.len() > format::MAX_FORMAT_BYTES {
            self.status = Some(format!(
                "Document exceeds {} MB formatting limit",
                format::MAX_FORMAT_BYTES / (1024 * 1024),
            ));
            return Task::none();
        }

        let tab_id = self.active_tab().id;
        let rev = self.active_tab_mut().history.checkpoint();
        self.active_tab_mut().formatting = true;
        self.status = Some(format!("Formatting with {}\u{2026}", spec.program));

        let cwd = path
            .as_deref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .or_else(|| self.explorer.as_ref().map(|e| e.root.clone()));
        let timeout = Duration::from_millis(self.settings.format_timeout_ms);

        Task::perform(
            platform::format::run_formatter_async(spec, input, cwd, timeout),
            move |res| Message::Formatted(tab_id, rev, res),
        )
    }

    /// Apply formatted output to `tab_id` if it has not been edited or closed since the request.
    pub(super) fn handle_formatted(
        &mut self,
        tab_id: TabId,
        expected_rev: u64,
        result: Result<String, String>,
    ) -> Task<Message> {
        let Some(idx) = self.find_tab_by_id(tab_id) else {
            return Task::none();
        };
        self.tabs[idx].formatting = false;

        let raw_output = match result {
            Ok(text) => text,
            Err(err) => {
                self.status = Some(err);
                return Task::none();
            }
        };

        if self.tabs[idx].history.revision() != expected_rev {
            self.status = Some("Format canceled: document changed".into());
            return Task::none();
        }

        let formatted = format::normalize_for_buffer(&raw_output);
        let (current_text, current_cursor) = self.tab_text_and_cursor(idx);
        if formatted == current_text {
            self.status = Some("Already formatted".into());
            return Task::none();
        }

        let (new_line, new_col) = format::clamp_cursor(
            &formatted,
            current_cursor.position.line,
            current_cursor.position.column,
        );
        let new_cursor = Cursor {
            position: Position {
                line: new_line,
                column: new_col,
            },
            selection: None,
        };

        // Record as a single non-merging undo step before swapping the buffer.
        self.tabs[idx]
            .history
            .before_edit(&Edit::Paste(Default::default()), || {
                (current_text, current_cursor)
            });
        let too_large = self.tabs[idx].history.too_large;
        self.replace_tab_buffer(idx, formatted, new_cursor);
        self.enforce_undo_budget();

        if idx == self.active && self.find.open {
            self.maybe_live_find();
        }

        self.status = Some(if too_large {
            format!(
                "Formatted (undo is off for files over {} MB)",
                history::MAX_HISTORY_BYTES / (1024 * 1024),
            )
        } else {
            "Formatted document".into()
        });
        self.sync_tab_backup(idx)
    }

    fn tab_text_and_cursor(&self, idx: usize) -> (String, Cursor) {
        if idx == self.active {
            return (self.content.text(), self.content.cursor());
        }
        match self.tabs[idx].inactive.as_ref() {
            Some(InactiveBuffer::Live(c)) => (c.text(), c.cursor()),
            Some(InactiveBuffer::Dehydrated { text, cursor }) => (text.clone(), *cursor),
            None => (
                String::new(),
                Cursor {
                    position: Position { line: 0, column: 0 },
                    selection: None,
                },
            ),
        }
    }

    fn replace_tab_buffer(&mut self, idx: usize, text: String, cursor: Cursor) {
        if idx == self.active {
            let top_line = gfx_editor::last_viewport_metrics()
                .visible_lines
                .first()
                .map(|v| v.line);
            self.content = text_editor::Content::with_text(&text);
            gfx_editor::set_next_scroll_line(top_line);
            self.content.move_to(cursor);
            self.sync_active_syntax();
            return;
        }
        let stash = if crate::core::tabs::should_dehydrate(text.len()) {
            InactiveBuffer::Dehydrated { text, cursor }
        } else {
            let mut content = text_editor::Content::with_text(&text);
            content.move_to(cursor);
            InactiveBuffer::Live(content)
        };
        self.tabs[idx].inactive = Some(stash);
    }
}
