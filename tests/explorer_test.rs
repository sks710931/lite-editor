//! Tests for the lazy explorer file tree.

use std::fs;
use std::path::PathBuf;

use lite_editor::core::explorer::Explorer;

fn fixture(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("lite-editor-test-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("src/nested")).unwrap();
    fs::create_dir_all(root.join("Docs")).unwrap();
    fs::write(root.join("b.txt"), "b").unwrap();
    fs::write(root.join("A.md"), "a").unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
    fs::write(root.join("src/nested/deep.rs"), "").unwrap();
    root
}

fn names(ex: &Explorer) -> Vec<String> {
    ex.rows()
        .iter()
        .map(|r| format!("{}{}", "  ".repeat(r.depth), r.entry.name))
        .collect()
}

#[test]
fn dirs_first_case_insensitive() {
    let root = fixture("sort");
    let ex = Explorer::open(root.clone()).unwrap();
    assert_eq!(names(&ex), ["Docs", "src", "A.md", "b.txt"]);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn expand_collapse_frees_subtree() {
    let root = fixture("toggle");
    let mut ex = Explorer::open(root.clone()).unwrap();
    let src = root.join("src");
    ex.toggle(&src).unwrap();
    ex.toggle(&src.join("nested")).unwrap();
    assert_eq!(
        names(&ex),
        [
            "Docs",
            "src",
            "  nested",
            "    deep.rs",
            "  main.rs",
            "A.md",
            "b.txt"
        ]
    );
    assert_eq!(ex.cached_dir_count(), 3);
    assert_eq!(ex.expanded_count(), 2);

    // Collapsing src drops cached entries for src and src/nested.
    ex.toggle(&src).unwrap();
    assert_eq!(names(&ex), ["Docs", "src", "A.md", "b.txt"]);
    assert_eq!(ex.cached_dir_count(), 1);
    assert_eq!(ex.expanded_count(), 0);

    // Re-expanding re-reads from disk and nested starts collapsed.
    fs::write(src.join("new.rs"), "").unwrap();
    ex.toggle(&src).unwrap();
    assert_eq!(
        names(&ex),
        [
            "Docs",
            "src",
            "  nested",
            "  main.rs",
            "  new.rs",
            "A.md",
            "b.txt"
        ]
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unreadable_dir_reports_error() {
    let root = fixture("err");
    let mut ex = Explorer::open(root.clone()).unwrap();
    assert!(ex.toggle(&root.join("missing")).is_err());
    fs::remove_dir_all(root).unwrap();
}
