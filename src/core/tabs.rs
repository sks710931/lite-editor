//! Pure, GUI-agnostic tab metadata, cycling, path matching, and label disambiguation (`F4.2`).

use std::collections::HashMap;
use std::path::Path;

use crate::core::file_io;

/// Inactive tabs strictly smaller than this threshold dehydrate to raw text + cursor
/// on switch-out so background small files hold zero `cosmic-text` caches (`R1.1` ≤ 1 MB/tab).
/// Larger tabs stay live for instant 0 ms tab switching.
pub const DEHYDRATE_MAX_BYTES: usize = 2 * 1024 * 1024;

/// Stable identifier for an open editor tab within a session.
pub type TabId = u64;

/// Whether an inactive tab of `text_bytes` should be dehydrated on switch-out.
pub fn should_dehydrate(text_bytes: usize) -> bool {
    text_bytes < DEHYDRATE_MAX_BYTES
}

/// Whether opening a file should replace the active tab in-place instead of appending a new tab.
///
/// - Interactive opens (`reuse_clean_active = true`, e.g. Explorer click or `File -> Open File`):
///   reuse the active tab whenever it has no unsaved changes (`!active_modified`), and open a new
///   tab only when the active tab is dirty so unsaved edits stay preserved.
/// - Batch CLI opens (`reuse_clean_active = false`, e.g. `lite-editor a.rs b.rs c.rs`):
///   reuse only an initial empty `Untitled` tab so explicit CLI file arguments open side-by-side.
pub fn should_reuse_active_tab(
    active_modified: bool,
    active_has_path: bool,
    active_is_empty: bool,
    reuse_clean_active: bool,
) -> bool {
    if active_modified {
        return false;
    }
    if reuse_clean_active {
        true
    } else {
        !active_has_path && active_is_empty
    }
}

/// Compare two filesystem paths for tab deduplication.
///
/// On Windows, compares case-insensitively and normalizes `/` vs `\` so opening the
/// same file via Explorer, Open File dialog, or CLI always focuses the existing tab.
pub fn paths_equal(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    if cfg!(windows) {
        normalize_windows_path(a) == normalize_windows_path(b)
    } else {
        false
    }
}

fn normalize_windows_path(p: &Path) -> String {
    let raw = p.to_string_lossy().replace('/', "\\");
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    stripped.to_lowercase()
}

/// Cycle the active tab index left-to-right (`forward = true`) or right-to-left with wrap-around.
pub fn cycle_index(active: usize, len: usize, forward: bool) -> usize {
    if len <= 1 {
        return 0;
    }
    let active = active.min(len - 1);
    if forward {
        (active + 1) % len
    } else {
        (active + len - 1) % len
    }
}

/// Compute the active tab index after removing the tab at `closing` from `len` tabs.
///
/// When `len <= 1`, returns `0` because closing the last tab replaces it with a fresh Untitled tab.
pub fn next_active_after_close(active: usize, closing: usize, len: usize) -> usize {
    if len <= 1 {
        return 0;
    }
    if closing < active {
        active - 1
    } else if closing == active {
        active.min(len - 2)
    } else {
        active
    }
}

/// Build compact tab labels, disambiguating duplicate filenames with parent folder names
/// (e.g. `app/mod.rs` and `ui/mod.rs`).
pub fn display_labels(paths: &[Option<&Path>]) -> Vec<String> {
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for path in paths.iter().flatten() {
        let key = file_name_key(path);
        *name_counts.entry(key).or_insert(0) += 1;
    }

    let mut labels: Vec<String> = paths
        .iter()
        .map(|opt| match opt {
            None => "Untitled".into(),
            Some(path) => {
                let name = file_io::file_name(path);
                let is_dup = name_counts
                    .get(&file_name_key(path))
                    .is_some_and(|&c| c > 1);
                if is_dup {
                    disambiguated_label(path, &name, 1)
                } else {
                    name
                }
            }
        })
        .collect();

    // If single-parent labels still collide (e.g. `a/src/mod.rs` vs `b/src/mod.rs`),
    // include one more parent segment for colliding entries.
    let mut label_counts: HashMap<String, usize> = HashMap::new();
    for (i, label) in labels.iter().enumerate() {
        if paths[i].is_some() {
            let key = normalize_key(label);
            *label_counts.entry(key).or_insert(0) += 1;
        }
    }
    for (i, opt) in paths.iter().enumerate() {
        if let Some(path) = opt
            && label_counts
                .get(&normalize_key(&labels[i]))
                .is_some_and(|&c| c > 1)
        {
            let name = file_io::file_name(path);
            labels[i] = disambiguated_label(path, &name, 2);
        }
    }

    labels
}

fn file_name_key(path: &Path) -> String {
    normalize_key(&file_io::file_name(path))
}

fn normalize_key(s: &str) -> String {
    if cfg!(windows) {
        s.to_lowercase()
    } else {
        s.to_owned()
    }
}

fn disambiguated_label(path: &Path, name: &str, max_parents: usize) -> String {
    let mut parts = Vec::with_capacity(max_parents + 1);
    let mut cur = path.parent();
    for _ in 0..max_parents {
        let Some(dir) = cur else { break };
        let Some(seg) = dir.file_name().map(|s| s.to_string_lossy().into_owned()) else {
            break;
        };
        parts.push(seg);
        cur = dir.parent();
    }
    if parts.is_empty() {
        return name.to_owned();
    }
    parts.reverse();
    parts.push(name.to_owned());
    parts.join("/")
}
