//! Command dispatch (File / Edit / About) and undo-tracked edit helpers.

use std::sync::Arc;

use iced::Task;
use iced::widget::text_editor::{self, Action, Cursor, Edit, Position};
use iced_graphics::text::editor as gfx_editor;
use rfd::{MessageButtons, MessageLevel};

use super::{Editor, Message, Pending};
use crate::config::Settings;
use crate::core::commands::{self, Command};
use crate::core::history::{self, Snapshot};
use crate::core::indent::{self, IndentConfig, TextPos, TextSelection};

impl Editor {
    pub(super) fn command(&mut self, cmd: Command) -> Task<Message> {
        // Native dialogs are modal; ignore commands that would stack another one.
        if self.dialog_open {
            return Task::none();
        }
        match cmd {
            Command::NewFile => {
                self.new_tab();
                Task::none()
            }
            Command::CloseFile => {
                let id = self.active_tab().id;
                self.request_close_tab(id)
            }
            Command::NextTab => {
                self.cycle_tab(true);
                Task::none()
            }
            Command::PrevTab => {
                self.cycle_tab(false);
                Task::none()
            }
            Command::OpenFile => {
                self.dialog_open = true;
                let d = self.file_dialog("Open File");
                Task::perform(
                    async move { d.pick_file().await.map(|h| h.path().to_path_buf()) },
                    Message::FilePicked,
                )
            }
            Command::OpenFolder => {
                self.dialog_open = true;
                let d = self.file_dialog("Open Folder");
                Task::perform(
                    async move { d.pick_folder().await.map(|h| h.path().to_path_buf()) },
                    Message::FolderPicked,
                )
            }
            Command::Save => self.save(),
            Command::SaveAs => self.save_as_dialog(),
            Command::CloseFolder => self.continue_pending(Pending::CloseFolder {
                skipped: Vec::new(),
            }),
            Command::Exit => self.continue_pending(Pending::Exit {
                skipped: Vec::new(),
            }),
            Command::Undo => {
                if self.active_tab().history.can_undo() {
                    let current = (self.content.text(), self.content.cursor());
                    if let Some(snap) = self.active_tab_mut().history.undo(current) {
                        self.restore(snap);
                        self.enforce_undo_budget();
                        return self.sync_tab_backup(self.active);
                    }
                }
                Task::none()
            }
            Command::Redo => {
                if self.active_tab().history.can_redo() {
                    let current = (self.content.text(), self.content.cursor());
                    if let Some(snap) = self.active_tab_mut().history.redo(current) {
                        self.restore(snap);
                        self.enforce_undo_budget();
                        return self.sync_tab_backup(self.active);
                    }
                }
                Task::none()
            }
            Command::Cut => match self.content.selection() {
                Some(sel) => {
                    let task = self.apply_edit(Edit::Delete);
                    Task::batch([task, iced::clipboard::write(sel)])
                }
                None => Task::none(),
            },
            Command::Copy => match self.content.selection() {
                Some(sel) => iced::clipboard::write(sel),
                None => Task::none(),
            },
            Command::Paste => iced::clipboard::read().map(Message::PasteText),
            Command::Indent => self.apply_indent(true),
            Command::Unindent => self.apply_indent(false),
            Command::FormatDocument => self.format_document(),
            Command::SelectAll => {
                self.active_tab_mut().history.observe(&Action::SelectAll);
                self.content.perform(Action::SelectAll);
                Task::none()
            }
            Command::GoToLine => self.open_goto(),
            Command::Find => self.open_find(false),
            Command::Replace => self.open_find(true),
            Command::FindNext => self.find_next(),
            Command::FindPrev => self.find_prev(),
            Command::Shortcuts => {
                self.dialog_open = true;
                let d = self.message_dialog(
                    MessageLevel::Info,
                    "Keyboard Shortcuts",
                    commands::shortcuts_text(),
                    MessageButtons::Ok,
                );
                Task::perform(async move { d.show().await }, |_| Message::DialogClosed)
            }
            Command::About => {
                self.dialog_open = true;
                let d = self.message_dialog(
                    MessageLevel::Info,
                    "About Lite Editor",
                    self.about_body(),
                    MessageButtons::Ok,
                );
                Task::perform(async move { d.show().await }, |_| Message::DialogClosed)
            }
        }
    }

    /// Apply an edit, recording undo history first and updating Tree-sitter incrementally.
    pub(super) fn apply_edit(&mut self, edit: Edit) -> Task<Message> {
        let actual_edit = if matches!(edit, Edit::Enter) {
            let prefix = auto_indent_prefix(&self.content);
            let text = self.content.text();
            let cursor = self.content.cursor();
            self.active_tab_mut()
                .history
                .before_edit(&Edit::Enter, || (text, cursor));
            Edit::Paste(Arc::new(format!("\n{prefix}")))
        } else {
            let text = self.content.text();
            let cursor = self.content.cursor();
            self.active_tab_mut()
                .history
                .before_edit(&edit, || (text, cursor));
            edit
        };
        self.perform_edit_with_syntax(actual_edit);
        let too_large = self.active_tab().history.too_large;
        self.enforce_undo_budget();
        if too_large {
            self.status = Some(format!(
                "Undo is off for files over {} MB",
                history::MAX_HISTORY_BYTES / (1024 * 1024),
            ));
        }
        self.sync_tab_backup(self.active)
    }

    fn apply_indent(&mut self, indent: bool) -> Task<Message> {
        let cfg = IndentConfig {
            insert_spaces: self.settings.insert_spaces,
            width: self.settings.indent_width,
        };
        let cursor = self.content.cursor();
        // Fast path: collapsed Tab edits in-place so scroll offset and buffer caches stay untouched.
        if indent && cursor.selection.is_none() {
            let unit = cfg.inline_at(cursor.position.column);
            let text = self.content.text();
            self.active_tab_mut()
                .history
                .before_edit(&Edit::Indent, || (text, cursor));
            self.perform_edit_with_syntax(Edit::Paste(Arc::new(unit)));
            let too_large = self.active_tab().history.too_large;
            self.enforce_undo_budget();
            if too_large {
                self.status = Some(format!(
                    "Undo is off for files over {} MB",
                    history::MAX_HISTORY_BYTES / (1024 * 1024),
                ));
            }
            return self.sync_tab_backup(self.active);
        }

        let text = self.content.text();
        let sel = to_text_selection(cursor);
        let result = if indent {
            indent::indent_text(&text, sel, cfg)
        } else {
            indent::unindent_text(&text, sel, cfg)
        };
        if !result.changed {
            return Task::none();
        }
        let top_line = gfx_editor::last_viewport_metrics()
            .visible_lines
            .first()
            .map(|v| v.line);
        self.active_tab_mut()
            .history
            .before_edit(&Edit::Indent, || (text, cursor));
        self.content = text_editor::Content::with_text(&result.text);
        gfx_editor::set_next_scroll_line(top_line);
        self.content.move_to(from_text_selection(result.cursor));
        self.sync_active_syntax();
        let too_large = self.active_tab().history.too_large;
        self.enforce_undo_budget();
        if too_large {
            self.status = Some(format!(
                "Undo is off for files over {} MB",
                history::MAX_HISTORY_BYTES / (1024 * 1024),
            ));
        }
        self.sync_tab_backup(self.active)
    }

    fn restore(&mut self, snap: Snapshot) {
        let top_line = gfx_editor::last_viewport_metrics()
            .visible_lines
            .first()
            .map(|v| v.line);
        self.content = text_editor::Content::with_text(&snap.text);
        gfx_editor::set_next_scroll_line(top_line);
        self.content.move_to(snap.cursor);
        self.sync_active_syntax();
    }

    fn about_body(&self) -> String {
        format!(
            "Lite Editor {}\n\nA lightweight native code editor for Windows.\nBuilt with Rust and iced 0.14.\n\nRenderer: {}\nSettings: {}",
            env!("CARGO_PKG_VERSION"),
            self.active_renderer.description(),
            Settings::path()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "unavailable".into()),
        )
    }
}

fn auto_indent_prefix(content: &text_editor::Content) -> String {
    let cursor = content.cursor();
    let start = match cursor.selection {
        Some(sel) if (sel.line, sel.column) < (cursor.position.line, cursor.position.column) => sel,
        _ => cursor.position,
    };
    content
        .line(start.line)
        .map(|l| indent::leading_whitespace(&l.text, start.column).to_owned())
        .unwrap_or_default()
}

fn to_text_selection(c: Cursor) -> TextSelection {
    TextSelection {
        position: TextPos {
            line: c.position.line,
            column: c.position.column,
        },
        selection: c.selection.map(|s| TextPos {
            line: s.line,
            column: s.column,
        }),
    }
}

fn from_text_selection(s: TextSelection) -> Cursor {
    Cursor {
        position: Position {
            line: s.position.line,
            column: s.position.column,
        },
        selection: s.selection.map(|p| Position {
            line: p.line,
            column: p.column,
        }),
    }
}
