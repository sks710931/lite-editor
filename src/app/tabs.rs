//! Multi-tab document storage, activation, dehydration, close/exit prompting, and shared undo budget.

use std::path::{Path, PathBuf};
use std::time::Instant;

use iced::Task;
use iced::widget::text_editor::{self, Cursor};
use rfd::{MessageButtons, MessageLevel};

use super::{Document, Editor, Message, Pending};
use crate::core::backup;
use crate::core::file_io::{self, LoadedFile};
use crate::core::history::{self, History};
use crate::core::tabs::{self, TabId};

/// Stashed buffer for an inactive tab.
///
/// Small/medium files (`< DEHYDRATE_MAX_BYTES`) dehydrate to raw text + cursor so
/// background tabs hold zero `cosmic-text` caches (`R1.1` ≤ 1 MB/tab). Large files
/// stay `Live` for instant 0 ms switching (already pruned to ~1 screenful).
pub(crate) enum InactiveBuffer {
    Live(text_editor::Content),
    Dehydrated { text: String, cursor: Cursor },
}

/// Per-tab document state; the active tab's live [`text_editor::Content`] lives on [`Editor::content`].
pub(crate) struct Tab {
    pub id: TabId,
    pub doc: Document,
    pub history: History,
    pub last_used: u64,
    pub formatting: bool,
    pub backup_key: String,
    pub backup_written: bool,
    pub backup_dirty_since: Option<Instant>,
    pub backup_in_flight: bool,
    pub backup_rev: u64,
    pub restored_dirty: bool,
    pub source_mtime: Option<(u64, u32)>,
    pub inactive: Option<InactiveBuffer>,
}

impl Tab {
    pub(super) fn new_untitled(id: TabId, last_used: u64, backup_key: String) -> Self {
        Self {
            id,
            doc: Document::default(),
            history: History::default(),
            last_used,
            formatting: false,
            backup_key,
            backup_written: false,
            backup_dirty_since: None,
            backup_in_flight: false,
            backup_rev: 0,
            restored_dirty: false,
            source_mtime: None,
            inactive: None,
        }
    }

    pub(crate) fn is_modified(&self) -> bool {
        self.restored_dirty
            || self.history.is_modified()
            || self.doc.line_ending != self.doc.saved_line_ending
    }

    pub(crate) fn name(&self) -> String {
        self.doc
            .path
            .as_deref()
            .map(file_io::file_name)
            .unwrap_or_else(|| "Untitled".into())
    }
}

impl Editor {
    pub(crate) fn active_tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    pub(crate) fn active_tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    pub(crate) fn active_doc(&self) -> &Document {
        &self.tabs[self.active].doc
    }

    pub(super) fn find_tab_by_id(&self, id: TabId) -> Option<usize> {
        self.tabs.iter().position(|t| t.id == id)
    }

    pub(super) fn find_tab_by_path(&self, path: &Path) -> Option<usize> {
        self.tabs.iter().position(|t| {
            t.doc
                .path
                .as_deref()
                .is_some_and(|p| tabs::paths_equal(p, path))
        })
    }

    pub(super) fn alloc_tab_id(&mut self) -> TabId {
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        id
    }

    pub(super) fn alloc_backup_key(&mut self, tab_id: TabId) -> String {
        let nonce = self.backup_nonce;
        self.backup_nonce += 1;
        backup::new_backup_key(std::process::id(), tab_id, nonce)
    }

    pub(super) fn bump_use_counter(&mut self) -> u64 {
        self.use_counter += 1;
        self.use_counter
    }

    /// Stash `self.content` into the currently active tab before replacing or switching it.
    pub(super) fn stash_active_content(&mut self) {
        let content = std::mem::take(&mut self.content);
        let tab = &mut self.tabs[self.active];
        // Skip calling `content.text()` on large files so switching away is O(1) / 0 ms.
        let stash = if tab.doc.bytes < tabs::DEHYDRATE_MAX_BYTES as u64 {
            let text = content.text();
            if tabs::should_dehydrate(text.len()) {
                InactiveBuffer::Dehydrated {
                    text,
                    cursor: content.cursor(),
                }
            } else {
                InactiveBuffer::Live(content)
            }
        } else {
            InactiveBuffer::Live(content)
        };
        tab.inactive = Some(stash);
    }

    /// Restore `self.tabs[idx]`'s stashed buffer into `self.content`.
    fn restore_tab_content(&mut self, idx: usize) {
        self.content = match self.tabs[idx].inactive.take() {
            Some(InactiveBuffer::Live(content)) => content,
            Some(InactiveBuffer::Dehydrated { text, cursor }) => {
                let mut content = text_editor::Content::with_text(&text);
                content.move_to(cursor);
                content
            }
            None => text_editor::Content::new(),
        };
    }

    /// Switch the active tab to `idx`, dehydrating small outgoing tabs and syncing Find/Go to Line.
    pub(super) fn activate_tab(&mut self, idx: usize) {
        if idx >= self.tabs.len() || idx == self.active {
            return;
        }
        self.stash_active_content();
        self.active = idx;
        self.restore_tab_content(idx);
        let stamp = self.bump_use_counter();
        self.tabs[idx].last_used = stamp;
        self.on_active_tab_changed();
    }

    /// Cycle active tab left-to-right (`forward = true`) or right-to-left.
    pub(super) fn cycle_tab(&mut self, forward: bool) {
        let next = tabs::cycle_index(self.active, self.tabs.len(), forward);
        self.activate_tab(next);
    }

    /// Create and activate a brand-new `Untitled` tab at the end of the tab bar.
    pub(super) fn new_tab(&mut self) {
        self.stash_active_content();
        let id = self.alloc_tab_id();
        let stamp = self.bump_use_counter();
        let key = self.alloc_backup_key(id);
        self.tabs.push(Tab::new_untitled(id, stamp, key));
        self.active = self.tabs.len() - 1;
        self.content = text_editor::Content::new();
        self.status = None;
        self.on_active_tab_changed();
    }

    /// Focus an already-open tab for `path`, or load it asynchronously from disk.
    pub(super) fn open_path(&mut self, path: PathBuf) -> Task<Message> {
        if let Some(idx) = self.find_tab_by_path(&path) {
            self.activate_tab(idx);
            return Task::none();
        }
        Task::perform(file_io::load_file(path), Message::FileLoaded)
    }

    /// Open a loaded file, reusing a clean empty `Untitled` active tab or appending a new tab.
    pub(super) fn open_loaded_file(&mut self, loaded: LoadedFile) {
        if let Some(idx) = self.find_tab_by_path(&loaded.path) {
            self.activate_tab(idx);
            return;
        }

        let reuse_active = !self.active_tab().is_modified()
            && self.active_doc().path.is_none()
            && self.content.is_empty();

        let doc = Document {
            path: Some(loaded.path),
            bytes: loaded.bytes,
            encoding: loaded.encoding,
            line_ending: loaded.line_ending,
            saved_line_ending: loaded.line_ending,
        };
        let content = text_editor::Content::with_text(&loaded.text);

        if reuse_active {
            let stamp = self.bump_use_counter();
            let tab = self.active_tab_mut();
            tab.doc = doc;
            tab.history = History::default();
            tab.last_used = stamp;
            tab.restored_dirty = false;
            tab.backup_dirty_since = None;
            tab.source_mtime = loaded.mtime;
            tab.inactive = None;
            self.content = content;
        } else {
            self.stash_active_content();
            let id = self.alloc_tab_id();
            let stamp = self.bump_use_counter();
            let key = self.alloc_backup_key(id);
            let mut tab = Tab::new_untitled(id, stamp, key);
            tab.doc = doc;
            tab.source_mtime = loaded.mtime;
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
            self.content = content;
        }

        self.status = loaded.lossy_decode.then(|| {
            format!(
                "Invalid {} bytes were replaced with \u{FFFD}",
                loaded.encoding.label(),
            )
        });
        self.on_active_tab_changed();
    }

    /// Close `tab_id`, prompting to save if modified.
    pub(super) fn request_close_tab(&mut self, tab_id: TabId) -> Task<Message> {
        if self.dialog_open {
            return Task::none();
        }
        let Some(idx) = self.find_tab_by_id(tab_id) else {
            return Task::none();
        };
        if !self.tabs[idx].is_modified() {
            self.remove_tab_at(idx);
            return Task::none();
        }
        self.activate_tab(idx);
        self.prompt_save_active(Pending::CloseTab(tab_id))
    }

    /// Remove tab at `idx`, replacing the last remaining tab with a fresh clean `Untitled` tab.
    pub(super) fn remove_tab_at(&mut self, idx: usize) {
        if idx >= self.tabs.len() {
            return;
        }
        if self.tabs[idx].backup_written {
            let old_key = self.tabs[idx].backup_key.clone();
            self.remove_backup_key_sync(&old_key);
        }
        if self.tabs.len() == 1 {
            let id = self.alloc_tab_id();
            let stamp = self.bump_use_counter();
            let key = self.alloc_backup_key(id);
            self.tabs[0] = Tab::new_untitled(id, stamp, key);
            self.active = 0;
            self.content = text_editor::Content::new();
            self.status = None;
            self.on_active_tab_changed();
            return;
        }

        let was_active = idx == self.active;
        let next_active = tabs::next_active_after_close(self.active, idx, self.tabs.len());
        self.tabs.remove(idx);
        self.active = next_active;
        if was_active {
            self.restore_tab_content(next_active);
            let stamp = self.bump_use_counter();
            self.tabs[next_active].last_used = stamp;
            self.on_active_tab_changed();
        }
    }

    /// Walk dirty tabs sequentially for Exit or Renderer Switch, prompting on each unskipped tab.
    pub(super) fn continue_pending(&mut self, pending: Pending) -> Task<Message> {
        match pending {
            Pending::CloseTab(tab_id) => {
                if let Some(idx) = self.find_tab_by_id(tab_id) {
                    self.remove_tab_at(idx);
                }
                Task::none()
            }
            Pending::Exit { ref skipped } | Pending::SwitchRenderer { ref skipped } => {
                if let Some(idx) = self
                    .tabs
                    .iter()
                    .position(|t| t.is_modified() && !skipped.contains(&t.id))
                {
                    if self.dialog_open {
                        return Task::none();
                    }
                    self.activate_tab(idx);
                    return self.prompt_save_active(pending);
                }
                match pending {
                    Pending::Exit { .. } => {
                        self.cleanup_all_backups_sync();
                        iced::exit()
                    }
                    Pending::SwitchRenderer { .. } => {
                        self.cleanup_all_backups_sync();
                        self.switch_renderer()
                    }
                    Pending::CloseTab(_) => Task::none(),
                }
            }
        }
    }

    fn prompt_save_active(&mut self, pending: Pending) -> Task<Message> {
        self.pending = Some(pending);
        self.dialog_open = true;
        let dialog = self.message_dialog(
            MessageLevel::Warning,
            "Lite Editor",
            format!("Do you want to save the changes to {}?", self.doc_name()),
            MessageButtons::YesNoCancel,
        );
        Task::perform(async move { dialog.show().await }, Message::Confirm)
    }

    /// Enforce the shared [`history::MAX_HISTORY_BYTES`] (32 MB) undo budget across all open tabs.
    pub(super) fn enforce_undo_budget(&mut self) {
        let active = self.active;
        let mut entries: Vec<(u64, &mut History)> = self
            .tabs
            .iter_mut()
            .map(|t| (t.last_used, &mut t.history))
            .collect();
        history::enforce_global_budget(&mut entries, active, history::MAX_HISTORY_BYTES);
    }

    /// Keep Go to Line and Find state coherent whenever the active tab changes.
    fn on_active_tab_changed(&mut self) {
        if self.goto.open {
            self.goto.open = false;
            self.goto.input.clear();
            self.goto.error = None;
        }
        if self.find.open {
            self.find.results = Default::default();
            self.find.active = None;
            self.find.error = None;
            self.maybe_live_find();
        }
    }
}
