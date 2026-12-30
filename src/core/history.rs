//! Undo/redo for the editor, using grouped text snapshots.
//!
//! iced's text editor has no undo, so we keep snapshots of the whole text taken at the
//! start of each *edit group* (a run of typing, a deletion run, a paste...). Snapshots
//! are bounded by total bytes, so small files get deep history and huge files get little
//! or none, keeping memory predictable.
//!
//! Every document state has an id. The document is modified when the current id differs
//! from the id that was last saved, so undoing back to the saved state clears the dirty flag.

use std::time::{Duration, Instant};

use iced::widget::text_editor::{Action, Cursor, Edit};

/// Total bytes of text kept across undo and redo snapshots (`R1.1`, `R1.2.8`).
pub const MAX_HISTORY_BYTES: usize = 32 * 1024 * 1024;
/// Maximum number of undo or redo steps retained per tab (`R1.2.8`).
pub const MAX_HISTORY_STEPS: usize = 500;
/// Typing pauses longer than this start a new undo step.
const GROUP_TIMEOUT: Duration = Duration::from_millis(1000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Typing,
    Deleting,
    Newline,
    Paste,
    Indent,
}

fn kind(edit: &Edit) -> Kind {
    match edit {
        Edit::Insert(_) => Kind::Typing,
        Edit::Backspace | Edit::Delete => Kind::Deleting,
        Edit::Enter => Kind::Newline,
        Edit::Paste(_) => Kind::Paste,
        Edit::Indent | Edit::Unindent => Kind::Indent,
    }
}

pub struct Snapshot {
    pub text: String,
    pub cursor: Cursor,
    pub id: u64,
}

pub struct History {
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    bytes: usize,
    group: Option<(Kind, Instant)>,
    current_id: u64,
    next_id: u64,
    saved_id: u64,
    /// Set when a snapshot was skipped because the text exceeded the budget.
    pub too_large: bool,
}

impl Default for History {
    fn default() -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            bytes: 0,
            group: None,
            current_id: 0,
            next_id: 1,
            saved_id: 0,
            too_large: false,
        }
    }
}

impl History {
    /// Current document state revision id.
    pub fn revision(&self) -> u64 {
        self.current_id
    }

    pub fn is_modified(&self) -> bool {
        self.current_id != self.saved_id
    }

    /// Mark the current document state as saved immediately.
    pub fn mark_saved(&mut self) {
        let id = self.checkpoint();
        self.mark_saved_id(id);
    }

    /// End the current undo step and return the id of the current state. Used when a
    /// save starts, so edits made while it runs get a new id and stay "modified".
    pub fn checkpoint(&mut self) -> u64 {
        self.group = None;
        self.current_id
    }

    pub fn mark_saved_id(&mut self, id: u64) {
        self.saved_id = id;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Number of stored undo steps.
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Total bytes currently held across undo and redo snapshots.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// A non-edit action (cursor move, click, selection) ends the current undo step.
    pub fn observe(&mut self, action: &Action) {
        if !action.is_edit() && !matches!(action, Action::Scroll { .. }) {
            self.group = None;
        }
    }

    /// Call before applying `edit`. `current` produces the text and cursor before the edit;
    /// it's only called when a new undo step starts.
    pub fn before_edit(&mut self, edit: &Edit, current: impl FnOnce() -> (String, Cursor)) {
        let k = kind(edit);
        let now = Instant::now();
        let continues = matches!(
            self.group,
            Some((g, t)) if g == k && k != Kind::Paste && now - t < GROUP_TIMEOUT
        );
        self.group = Some((k, now));
        if continues {
            return;
        }

        // New undo step: snapshot the state before it, then give the new state a fresh id.
        let (text, cursor) = current();
        self.clear_redo();
        if text.len() > MAX_HISTORY_BYTES {
            self.too_large = true;
            self.clear_undo();
        } else {
            self.too_large = false;
            self.bytes += text.len();
            self.undo.push(Snapshot {
                text,
                cursor,
                id: self.current_id,
            });
            self.trim();
        }
        self.current_id = self.next_id;
        self.next_id += 1;
    }

    /// Pop the previous state. `current` is the text and cursor now, saved for redo.
    pub fn undo(&mut self, current: (String, Cursor)) -> Option<Snapshot> {
        let snap = self.undo.pop()?;
        self.bytes -= snap.text.len();
        self.push_other(true, current);
        self.current_id = snap.id;
        self.group = None;
        Some(snap)
    }

    pub fn redo(&mut self, current: (String, Cursor)) -> Option<Snapshot> {
        let snap = self.redo.pop()?;
        self.bytes -= snap.text.len();
        self.push_other(false, current);
        self.current_id = snap.id;
        self.group = None;
        Some(snap)
    }

    fn push_other(&mut self, to_redo: bool, (text, cursor): (String, Cursor)) {
        self.bytes += text.len();
        let snap = Snapshot {
            text,
            cursor,
            id: self.current_id,
        };
        if to_redo {
            self.redo.push(snap);
        } else {
            self.undo.push(snap);
        }
        self.trim();
    }

    /// Drop the oldest undo/redo steps until both byte and step caps hold (`R1.2.8`).
    fn trim(&mut self) {
        while (self.bytes > MAX_HISTORY_BYTES || self.undo.len() > MAX_HISTORY_STEPS)
            && !self.undo.is_empty()
        {
            let old = self.undo.remove(0);
            self.bytes -= old.text.len();
        }
        while (self.bytes > MAX_HISTORY_BYTES || self.redo.len() > MAX_HISTORY_STEPS)
            && !self.redo.is_empty()
        {
            let old = self.redo.remove(0);
            self.bytes -= old.text.len();
        }
    }

    fn clear_undo(&mut self) {
        self.bytes -= self.undo.iter().map(|s| s.text.len()).sum::<usize>();
        self.undo.clear();
    }

    fn clear_redo(&mut self) {
        self.bytes -= self.redo.iter().map(|s| s.text.len()).sum::<usize>();
        self.redo.clear();
    }

    /// Evict the single oldest snapshot (preferring undo, falling back to redo)
    /// and return how many bytes were freed.
    pub fn evict_oldest_step(&mut self) -> usize {
        if !self.undo.is_empty() {
            let old = self.undo.remove(0);
            let freed = old.text.len();
            self.bytes -= freed;
            return freed;
        }
        if !self.redo.is_empty() {
            let old = self.redo.remove(0);
            let freed = old.text.len();
            self.bytes -= freed;
            return freed;
        }
        0
    }
}

/// Enforce a shared byte budget across multiple open tabs' undo histories (`R1.1`).
///
/// Evicts oldest snapshots from the least-recently-used inactive tabs first,
/// falling back to the active tab only if inactive tabs hold no more history.
pub fn enforce_global_budget(
    tabs: &mut [(u64, &mut History)],
    active_idx: usize,
    max_bytes: usize,
) {
    let mut total: usize = tabs.iter().map(|(_, h)| h.bytes()).sum();
    while total > max_bytes {
        let victim = tabs
            .iter()
            .enumerate()
            .filter(|(i, (_, h))| *i != active_idx && h.bytes() > 0)
            .min_by_key(|(_, (last_used, _))| *last_used)
            .map(|(i, _)| i)
            .or_else(|| {
                tabs.get(active_idx)
                    .filter(|(_, h)| h.bytes() > 0)
                    .map(|_| active_idx)
            });

        let Some(idx) = victim else { break };
        let freed = tabs[idx].1.evict_oldest_step();
        if freed == 0 {
            break;
        }
        total = total.saturating_sub(freed);
    }
}
