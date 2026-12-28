//! Tests for bounded, grouped undo/redo history.

use iced::widget::text_editor::{Action, Cursor, Edit, Motion, Position};
use lite_editor::core::history::{History, MAX_HISTORY_BYTES, enforce_global_budget};

fn cur() -> Cursor {
    Cursor {
        position: Position { line: 0, column: 0 },
        selection: None,
    }
}

#[test]
fn typing_groups_into_one_step_and_undo_restores() {
    let mut h = History::default();
    assert!(!h.is_modified());
    h.before_edit(&Edit::Insert('a'), || (String::new(), cur()));
    h.before_edit(&Edit::Insert('b'), || {
        panic!("same group must not snapshot")
    });
    assert!(h.is_modified());
    assert!(h.can_undo());

    let snap = h.undo(("ab".into(), cur())).unwrap();
    assert_eq!(snap.text, "");
    assert!(!h.is_modified(), "back at the saved (initial) state");
    assert!(h.can_redo());

    let snap = h.redo((String::new(), cur())).unwrap();
    assert_eq!(snap.text, "ab");
    assert!(h.is_modified());
}

#[test]
fn kind_change_and_cursor_move_start_new_steps() {
    let mut h = History::default();
    h.before_edit(&Edit::Insert('a'), || (String::new(), cur()));
    h.before_edit(&Edit::Backspace, || ("a".into(), cur()));
    h.observe(&Action::Move(Motion::Left));
    h.before_edit(&Edit::Backspace, || (String::new(), cur()));
    assert_eq!(h.undo_len(), 3);
}

#[test]
fn save_then_edit_then_undo_to_saved_state() {
    let mut h = History::default();
    h.before_edit(&Edit::Insert('a'), || (String::new(), cur()));
    h.mark_saved();
    assert!(!h.is_modified());
    h.before_edit(&Edit::Insert('b'), || ("a".into(), cur()));
    assert!(h.is_modified());
    h.undo(("ab".into(), cur()));
    assert!(!h.is_modified());
}

#[test]
fn new_edit_clears_redo() {
    let mut h = History::default();
    h.before_edit(&Edit::Insert('a'), || (String::new(), cur()));
    h.undo(("a".into(), cur()));
    assert!(h.can_redo());
    h.before_edit(&Edit::Insert('b'), || (String::new(), cur()));
    assert!(!h.can_redo());
}

#[test]
fn budget_is_enforced() {
    let mut h = History::default();
    let big = "x".repeat(MAX_HISTORY_BYTES / 3 + 1);
    for _ in 0..5 {
        h.before_edit(&Edit::Paste(Default::default()), || (big.clone(), cur()));
    }
    assert!(h.bytes() <= MAX_HISTORY_BYTES);
    assert_eq!(h.undo_len(), 2);

    let huge = "x".repeat(MAX_HISTORY_BYTES + 1);
    h.before_edit(&Edit::Insert('a'), || (huge, cur()));
    assert!(h.too_large);
    assert!(!h.can_undo());
    assert_eq!(h.bytes(), 0);
}

#[test]
fn global_budget_evicts_lru_inactive_tabs_first() {
    let mut t0 = History::default();
    let mut t1 = History::default();
    let mut t2 = History::default();
    let chunk = "a".repeat(1_000);

    // Populate 2 steps (2,000 bytes) in each tab.
    for h in [&mut t0, &mut t1, &mut t2] {
        h.before_edit(&Edit::Paste(Default::default()), || (chunk.clone(), cur()));
        h.before_edit(&Edit::Paste(Default::default()), || (chunk.clone(), cur()));
    }
    assert_eq!(t0.bytes() + t1.bytes() + t2.bytes(), 6_000);

    // Active tab is index 2; t0 has oldest `last_used` (1), t1 has newer (5).
    // Budget 3,000 must evict t0 completely (2,000), then 1 step from t1 (1,000),
    // leaving active tab t2 untouched (2,000).
    let mut entries = [(1, &mut t0), (5, &mut t1), (10, &mut t2)];
    enforce_global_budget(&mut entries, 2, 3_000);

    assert_eq!(t0.bytes(), 0);
    assert_eq!(t1.bytes(), 1_000);
    assert_eq!(t2.bytes(), 2_000);
    assert_eq!(t0.bytes() + t1.bytes() + t2.bytes(), 3_000);
}
