//! Debounced async backup scheduling, startup recovery, cleanup, and renderer handoff (`F12.3`).

use std::time::{Duration, Instant};

use iced::futures::{SinkExt, Stream};
use iced::widget::text_editor::{self, Cursor, Position};
use iced::{Subscription, Task};

use super::tabs::{InactiveBuffer, Tab};
use super::{Document, Editor, Message, Pending};
use crate::core::backup::{self, BACKUP_DEBOUNCE_SECS, BackupMeta, RestoredBackup};
use crate::core::format;
use crate::core::history::History;
use crate::core::tabs::TabId;
use crate::platform::process;

const BACKUP_POLL_MS: u64 = 500;

impl Editor {
    /// Whether any tab has unbacked-up edits waiting for the debounce timer.
    pub(super) fn has_pending_backup(&self) -> bool {
        self.backup_dir.is_some()
            && self
                .tabs
                .iter()
                .any(|t| t.backup_dirty_since.is_some() && !t.backup_in_flight)
    }

    /// Lightweight 500 ms tick subscription active ONLY while pending backups exist.
    pub(super) fn backup_subscription(&self) -> Subscription<Message> {
        if self.has_pending_backup() {
            Subscription::run(backup_tick_stream)
        } else {
            Subscription::none()
        }
    }

    /// Restore any recoverable backups from `self.backup_dir` during startup.
    pub(super) fn restore_startup_backups(&mut self) {
        let Some(dir) = self.backup_dir.clone() else {
            return;
        };
        let pid = std::process::id();
        let recovered = backup::load_recoverable_backups(&dir, pid, process::is_process_alive);
        if recovered.is_empty() {
            return;
        }

        let mut any_disk_changed = false;
        let count = recovered.len();
        for item in recovered {
            if item.disk_changed {
                any_disk_changed = true;
            }
            self.open_restored_backup(item);
        }
        self.sync_active_syntax();

        let noun = if count == 1 { "buffer" } else { "buffers" };
        self.status = Some(if any_disk_changed {
            format!("Restored {count} unsaved {noun} (file changed on disk since backup)")
        } else {
            format!("Restored {count} unsaved {noun}")
        });
    }

    fn open_restored_backup(&mut self, restored: RestoredBackup) {
        let (line, col) = format::clamp_cursor(
            &restored.text,
            restored.meta.cursor_line,
            restored.meta.cursor_col,
        );
        let cursor = Cursor {
            position: Position { line, column: col },
            selection: None,
        };
        let mut content = text_editor::Content::with_text(&restored.text);
        content.move_to(cursor);

        let doc = Document {
            path: restored.meta.path,
            bytes: restored.text.len() as u64,
            encoding: restored.meta.encoding,
            line_ending: restored.meta.line_ending,
            saved_line_ending: restored.meta.saved_line_ending,
        };
        let mtime = restored
            .meta
            .source_mtime_secs
            .zip(restored.meta.source_mtime_nanos);

        let reuse_active = !self.active_tab().is_modified()
            && self.active_doc().path.is_none()
            && self.content.is_empty();

        if reuse_active {
            let tab = self.active_tab_mut();
            tab.doc = doc;
            tab.history = History::default();
            tab.backup_key = restored.key;
            tab.backup_written = true;
            tab.backup_dirty_since = None;
            tab.backup_in_flight = false;
            tab.restored_dirty = true;
            tab.source_mtime = mtime;
            tab.inactive = None;
            self.content = content;
        } else {
            self.stash_active_content();
            let id = self.alloc_tab_id();
            let stamp = self.bump_use_counter();
            let mut tab = Tab::new_untitled(id, stamp, restored.key);
            tab.doc = doc;
            tab.backup_written = true;
            tab.restored_dirty = true;
            tab.source_mtime = mtime;
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
            self.content = content;
        }
    }

    /// Update a tab's backup debounce state after an edit, undo/redo, format, or EOL toggle.
    ///
    /// If the tab returned to a clean state (e.g., undo back to saved), deletes its backup immediately.
    pub(super) fn sync_tab_backup(&mut self, idx: usize) -> Task<Message> {
        if idx >= self.tabs.len() {
            return Task::none();
        }
        if self.tabs[idx].is_modified() {
            self.tabs[idx].backup_rev += 1;
            self.tabs[idx].backup_dirty_since = Some(Instant::now());
            Task::none()
        } else {
            self.tabs[idx].backup_dirty_since = None;
            self.remove_tab_backup_async(idx)
        }
    }

    /// Spawn debounced async backups for any tab whose edits have settled past [`BACKUP_DEBOUNCE_SECS`].
    pub(super) fn handle_backup_tick(&mut self) -> Task<Message> {
        let Some(dir) = self.backup_dir.clone() else {
            return Task::none();
        };
        let now = Instant::now();
        let debounce = Duration::from_secs(BACKUP_DEBOUNCE_SECS);
        let mut tasks = Vec::new();

        for idx in 0..self.tabs.len() {
            let Some(since) = self.tabs[idx].backup_dirty_since else {
                continue;
            };
            if self.tabs[idx].backup_in_flight || now.saturating_duration_since(since) < debounce {
                continue;
            }
            if !self.tabs[idx].is_modified() {
                self.tabs[idx].backup_dirty_since = None;
                tasks.push(self.remove_tab_backup_async(idx));
                continue;
            }
            if self.tabs[idx].doc.bytes as usize > backup::MAX_BACKUP_BYTES {
                self.tabs[idx].backup_dirty_since = None;
                continue;
            }

            let (text, cursor) = self.snapshot_tab_text_and_cursor(idx);
            if text.len() > backup::MAX_BACKUP_BYTES {
                self.tabs[idx].backup_dirty_since = None;
                continue;
            }

            let tab = &mut self.tabs[idx];
            tab.backup_in_flight = true;
            let tab_id = tab.id;
            let rev = tab.backup_rev;
            let key = tab.backup_key.clone();
            let meta = build_backup_meta(tab, cursor, false);
            let dir_clone = dir.clone();
            tasks.push(Task::perform(
                backup::write_backup_async(dir_clone, key, meta, text),
                move |res| Message::BackupWritten(tab_id, rev, res),
            ));
        }

        Task::batch(tasks)
    }

    /// Complete an async backup write, re-arming if the tab was edited again while writing.
    pub(super) fn handle_backup_written(
        &mut self,
        tab_id: TabId,
        rev: u64,
        result: Result<(), String>,
    ) -> Task<Message> {
        let Some(idx) = self.find_tab_by_id(tab_id) else {
            // Tab closed while write was in flight; clean up any file it wrote.
            return Task::none();
        };
        self.tabs[idx].backup_in_flight = false;
        if result.is_ok() {
            self.tabs[idx].backup_written = true;
            if !self.tabs[idx].is_modified() {
                self.tabs[idx].backup_dirty_since = None;
                return self.remove_tab_backup_async(idx);
            }
            if self.tabs[idx].backup_rev == rev {
                self.tabs[idx].backup_dirty_since = None;
            }
        } else {
            self.tabs[idx].backup_dirty_since = None;
        }
        Task::none()
    }

    /// Delete a tab's backup file off the UI thread if one was written.
    pub(super) fn remove_tab_backup_async(&mut self, idx: usize) -> Task<Message> {
        let Some(dir) = self.backup_dir.clone() else {
            return Task::none();
        };
        if idx >= self.tabs.len() || !self.tabs[idx].backup_written {
            return Task::none();
        }
        self.tabs[idx].backup_written = false;
        let key = self.tabs[idx].backup_key.clone();
        Task::perform(backup::remove_backup_async(dir, key), |_| {
            Message::BackupCleaned
        })
    }

    /// Synchronously delete a specific tab's backup (used when discarding before exit).
    pub(super) fn remove_backup_key_sync(&self, key: &str) {
        if let Some(dir) = &self.backup_dir {
            backup::remove_backup_sync(dir, key);
        }
    }

    /// Delete all remaining backups owned by this window before a clean user-confirmed exit.
    pub(super) fn cleanup_all_backups_sync(&mut self) {
        let Some(dir) = self.backup_dir.clone() else {
            return;
        };
        for tab in &mut self.tabs {
            if tab.backup_written {
                backup::remove_backup_sync(&dir, &tab.backup_key);
                tab.backup_written = false;
            }
        }
    }

    /// Handle Renderer Switch: flush dirty tabs `<= MAX_BACKUP_BYTES` for seamless handoff,
    /// falling back to the save/discard prompt only if a dirty tab exceeds the 10 MB cap.
    pub(super) fn begin_switch_renderer(&mut self) -> Task<Message> {
        let has_oversized_dirty = self
            .tabs
            .iter()
            .any(|t| t.is_modified() && t.doc.bytes as usize > backup::MAX_BACKUP_BYTES);
        if has_oversized_dirty || self.backup_dir.is_none() {
            return self.continue_pending(Pending::SwitchRenderer {
                skipped: Vec::new(),
            });
        }

        if let Some(dir) = self.backup_dir.clone() {
            for idx in 0..self.tabs.len() {
                if !self.tabs[idx].is_modified() {
                    continue;
                }
                let (text, cursor) = self.snapshot_tab_text_and_cursor(idx);
                if text.len() > backup::MAX_BACKUP_BYTES {
                    return self.continue_pending(Pending::SwitchRenderer {
                        skipped: Vec::new(),
                    });
                }
                let meta = build_backup_meta(&self.tabs[idx], cursor, true);
                if backup::write_backup_sync(&dir, &self.tabs[idx].backup_key, &meta, &text).is_ok()
                {
                    self.tabs[idx].backup_written = true;
                }
            }
        }
        self.switch_renderer()
    }

    fn snapshot_tab_text_and_cursor(&self, idx: usize) -> (String, Cursor) {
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
}

fn build_backup_meta(tab: &Tab, cursor: Cursor, handoff: bool) -> BackupMeta {
    BackupMeta {
        version: backup::BACKUP_SCHEMA_VERSION,
        owner_pid: std::process::id(),
        handoff,
        path: tab.doc.path.clone(),
        encoding: tab.doc.encoding,
        line_ending: tab.doc.line_ending,
        saved_line_ending: tab.doc.saved_line_ending,
        cursor_line: cursor.position.line,
        cursor_col: cursor.position.column,
        source_mtime_secs: tab.source_mtime.map(|(s, _)| s),
        source_mtime_nanos: tab.source_mtime.map(|(_, n)| n),
        updated_at_secs: backup::now_unix_secs(),
    }
}

fn backup_tick_stream() -> impl Stream<Item = Message> {
    iced::stream::channel(2, async |mut output| {
        let (tx, mut rx) = iced::futures::channel::mpsc::channel::<()>(1);
        std::thread::spawn(move || {
            let mut tx = tx;
            loop {
                std::thread::sleep(Duration::from_millis(BACKUP_POLL_MS));
                if tx.try_send(()).is_err() && tx.is_closed() {
                    break;
                }
            }
        });
        while iced::futures::StreamExt::next(&mut rx).await.is_some() {
            if output.send(Message::BackupTick).await.is_err() {
                break;
            }
        }
    })
}
