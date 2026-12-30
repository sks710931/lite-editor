//! Unit tests for pure tab logic: cycling, close-index adjustment, path deduplication,
//! dehydration threshold, and duplicate-filename label disambiguation (`F4.2`).

use std::path::Path;

use lite_editor::core::tabs::{
    DEHYDRATE_MAX_BYTES, cycle_index, display_labels, next_active_after_close, paths_equal,
    should_dehydrate, should_reuse_active_tab,
};

#[test]
fn cycle_index_wraps_both_directions() {
    assert_eq!(cycle_index(0, 0, true), 0);
    assert_eq!(cycle_index(0, 1, true), 0);
    assert_eq!(cycle_index(0, 1, false), 0);

    assert_eq!(cycle_index(0, 3, true), 1);
    assert_eq!(cycle_index(2, 3, true), 0);
    assert_eq!(cycle_index(0, 3, false), 2);
    assert_eq!(cycle_index(1, 3, false), 0);
}

#[test]
fn next_active_after_close_preserves_focus_sensibly() {
    // Closing the only tab stays at 0 (replaced with Untitled).
    assert_eq!(next_active_after_close(0, 0, 1), 0);
    // Closing a tab to the left shifts active index left by 1.
    assert_eq!(next_active_after_close(2, 0, 4), 1);
    assert_eq!(next_active_after_close(2, 1, 4), 1);
    // Closing a tab to the right leaves active index unchanged.
    assert_eq!(next_active_after_close(1, 3, 4), 1);
    // Closing the active tab selects the neighbor to the right, or the new last tab.
    assert_eq!(next_active_after_close(1, 1, 4), 1);
    assert_eq!(next_active_after_close(3, 3, 4), 2);
}

#[test]
fn display_labels_disambiguate_duplicate_filenames() {
    let a = Path::new("E:\\repo\\src\\app\\mod.rs");
    let b = Path::new("E:\\repo\\src\\ui\\mod.rs");
    let c = Path::new("E:\\repo\\src\\main.rs");

    let labels = display_labels(&[Some(a), Some(b), Some(c), None]);
    assert_eq!(
        labels,
        vec!["app/mod.rs", "ui/mod.rs", "main.rs", "Untitled"]
    );

    // Deep collision: same immediate parent name, different grandparent.
    let d1 = Path::new("E:\\repo\\crate_a\\src\\lib.rs");
    let d2 = Path::new("E:\\repo\\crate_b\\src\\lib.rs");
    let deep = display_labels(&[Some(d1), Some(d2)]);
    assert_eq!(deep, vec!["crate_a/src/lib.rs", "crate_b/src/lib.rs"]);
}

#[test]
fn paths_equal_deduplicates_case_and_separators_on_windows() {
    let p1 = Path::new(r"E:\Development\research\ide\src\main.rs");
    let p2 = Path::new("e:/development/research/ide/src/main.rs");
    let p3 = Path::new(r"E:\Development\research\ide\src\lib.rs");

    assert!(paths_equal(p1, p1));
    if cfg!(windows) {
        assert!(paths_equal(p1, p2));
    }
    assert!(!paths_equal(p1, p3));
}

#[test]
fn should_dehydrate_respects_threshold() {
    assert!(should_dehydrate(0));
    assert!(should_dehydrate(10 * 1024));
    assert!(should_dehydrate(DEHYDRATE_MAX_BYTES - 1));
    assert!(!should_dehydrate(DEHYDRATE_MAX_BYTES));
    assert!(!should_dehydrate(28 * 1024 * 1024));
}

#[test]
fn interactive_file_open_reuses_clean_tab_and_preserves_dirty_tab() {
    // Interactive opens (Explorer click / Open File): reuse any clean active tab,
    // even when it already holds a saved file, and open a new tab only when dirty.
    assert!(should_reuse_active_tab(false, false, true, true));
    assert!(should_reuse_active_tab(false, true, false, true));
    assert!(!should_reuse_active_tab(true, true, false, true));
    assert!(!should_reuse_active_tab(true, false, false, true));

    // Batch CLI opens (`lite-editor a.rs b.rs`): reuse only the initial empty Untitled tab.
    assert!(should_reuse_active_tab(false, false, true, false));
    assert!(!should_reuse_active_tab(false, true, false, false));
    assert!(!should_reuse_active_tab(true, false, false, false));
}
