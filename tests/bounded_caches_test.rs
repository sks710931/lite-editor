//! Long-session bounded-cache regression tests (`R1.2.8` / `#50`).
//!
//! Verifies that every stateful cache in Lite Editor enforces an explicit byte or
//! entry-count upper bound across repeated open, edit, undo/redo, search, syntax,
//! and directory expand/collapse cycles.

use std::borrow::Cow;
use std::path::PathBuf;
use std::sync::Arc;

use iced::widget::text_editor::{Cursor, Edit, Position};
use lite_editor::core::explorer::{Explorer, MAX_ENTRIES_PER_DIR, MAX_EXPANDED_DIRS};
use lite_editor::core::history::{
    History, MAX_HISTORY_BYTES, MAX_HISTORY_STEPS, enforce_global_budget,
};
use lite_editor::core::search::{MAX_MATCHES, SearchOptions, find_all, replace_all};
use lite_editor::plugins::{
    LanguagePack, LanguageRegistry, MAX_LANGUAGE_PACKS, parse_manifest_str,
};
use lite_editor::syntax::{
    EditDelta, MAX_LOADED_GRAMMARS, MAX_UNAVAILABLE_PACKS, SyntaxRegistry, SyntaxSession,
};
use tree_sitter::Point;

fn dummy_cursor() -> Cursor {
    Cursor {
        position: Position { line: 0, column: 0 },
        selection: None,
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "lite-editor-cache-audit-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn undo_and_redo_histories_stay_bounded_across_repeated_edit_and_undo_cycles() {
    let mut history = History::default();
    let paste = Edit::Paste(Arc::new("x".into()));

    // 1. Step count cap (`MAX_HISTORY_STEPS = 500`): 750 distinct paste steps never exceed 500.
    for i in 0..750 {
        history.before_edit(&paste, || (format!("step-{i}"), dummy_cursor()));
        assert!(history.undo_len() <= MAX_HISTORY_STEPS);
        assert!(history.bytes() <= MAX_HISTORY_BYTES);
    }
    assert_eq!(history.undo_len(), MAX_HISTORY_STEPS);

    // 2. Redo byte cap when undoing with a large current buffer (> MAX_HISTORY_BYTES):
    let mut large_hist = History::default();
    let ten_mb = "a".repeat(10 * 1024 * 1024);
    large_hist.before_edit(&paste, || (ten_mb.clone(), dummy_cursor()));
    assert_eq!(large_hist.bytes(), 10 * 1024 * 1024);

    // Undoing while current buffer grew past 32 MB trims redo so `bytes() <= MAX_HISTORY_BYTES`.
    let oversized_current = "b".repeat(MAX_HISTORY_BYTES + 1024);
    let _ = large_hist.undo((oversized_current, dummy_cursor()));
    assert!(
        large_hist.bytes() <= MAX_HISTORY_BYTES,
        "redo push exceeded MAX_HISTORY_BYTES: {}",
        large_hist.bytes()
    );

    // 3. Shared cross-tab 32 MB cap across 8 open tabs edited in a loop:
    let mut tab_histories: Vec<History> = (0..8).map(|_| History::default()).collect();
    let eight_mb = "z".repeat(8 * 1024 * 1024);
    for round in 0..16u64 {
        let active = (round as usize) % tab_histories.len();
        tab_histories[active].before_edit(&paste, || (eight_mb.clone(), dummy_cursor()));
        let mut refs: Vec<(u64, &mut History)> = tab_histories
            .iter_mut()
            .enumerate()
            .map(|(i, h)| (if i == active { round + 100 } else { i as u64 }, h))
            .collect();
        enforce_global_budget(&mut refs, active, MAX_HISTORY_BYTES);

        let total: usize = tab_histories.iter().map(History::bytes).sum();
        assert!(
            total <= MAX_HISTORY_BYTES,
            "global undo total {total} exceeded {MAX_HISTORY_BYTES}"
        );
    }
}

#[test]
fn explorer_expand_collapse_cycles_release_subtrees_and_enforce_caps() {
    const _: () = assert!(MAX_ENTRIES_PER_DIR >= 5_000);
    const _: () = assert!(MAX_EXPANDED_DIRS >= 64);

    let root = temp_dir("explorer-cycles");
    let a = root.join("alpha");
    let b = a.join("beta");
    let c = b.join("gamma");
    std::fs::create_dir_all(&c).unwrap();
    std::fs::write(a.join("one.rs"), "").unwrap();
    std::fs::write(b.join("two.py"), "").unwrap();
    std::fs::write(c.join("three.ts"), "").unwrap();

    let mut ex = Explorer::open(root.clone()).unwrap();
    for _ in 0..50 {
        ex.toggle(&a).unwrap();
        ex.toggle(&b).unwrap();
        ex.toggle(&c).unwrap();
        assert_eq!(ex.cached_dir_count(), 4);
        assert_eq!(ex.expanded_count(), 3);

        // Collapsing top-level `alpha` frees `alpha`, `beta`, and `gamma` immediately.
        ex.toggle(&a).unwrap();
        assert_eq!(ex.cached_dir_count(), 1);
        assert_eq!(ex.expanded_count(), 0);
        assert_eq!(ex.rows().len(), 1);
    }

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn search_results_cap_at_max_matches_while_replace_all_streams_entire_document() {
    let total_lines = MAX_MATCHES + 2_500;
    let doc: String = (0..total_lines).map(|i| format!("token_{i}\n")).collect();
    let opts = SearchOptions {
        query: "token_".into(),
        match_case: true,
        whole_word: false,
        use_regex: false,
    };

    let res = find_all(&doc, &opts).unwrap();
    assert_eq!(res.matches.len(), MAX_MATCHES);
    assert!(res.truncated);

    let (replaced, count) = replace_all(&doc, &opts, "item_").unwrap();
    assert_eq!(count, total_lines);
    assert!(replaced.contains(&format!("item_{}", total_lines - 1)));
}

#[test]
fn syntax_and_plugin_caches_stay_bounded_over_long_multi_language_session() {
    // 1. Negative-lookup cache in `SyntaxRegistry` never exceeds `MAX_UNAVAILABLE_PACKS` (64).
    let mut reg = SyntaxRegistry::new();
    for i in 0..(MAX_UNAVAILABLE_PACKS + 40) {
        let manifest = parse_manifest_str(&format!(
            r#"{{
                "schema_version": 1,
                "id": "missing-{i}",
                "name": "Missing {i}",
                "extensions": ["m{i}"],
                "syntax": {{
                    "grammar": {{ "library": "grammar.dll", "symbol": "tree_sitter_m" }},
                    "highlights": "highlights.scm"
                }}
            }}"#
        ))
        .unwrap();
        let pack = LanguagePack {
            manifest,
            pack_dir: Some(PathBuf::from(format!("nonexistent-pack-dir-{i}"))),
        };
        assert!(reg.get_or_load(&pack).is_none());
        assert!(reg.unavailable_count() <= MAX_UNAVAILABLE_PACKS);
    }
    assert_eq!(reg.unavailable_count(), MAX_UNAVAILABLE_PACKS);

    // 2. Directory pack discovery respects `MAX_LANGUAGE_PACKS` (256) while still allowing overrides.
    let tmp = temp_dir("pack-cap");
    for i in 0..(MAX_LANGUAGE_PACKS + 10) {
        let pdir = tmp.join(format!("pack-{i:04}"));
        std::fs::create_dir_all(&pdir).unwrap();
        std::fs::write(
            pdir.join("language.json"),
            format!(
                r#"{{"schema_version":1,"id":"custom-{i:04}","name":"Custom {i}","extensions":["c{i}"]}}"#
            ),
        )
        .unwrap();
    }
    let mut lang_reg = LanguageRegistry::builtins();
    let errs = lang_reg.load_directory(&tmp);
    assert_eq!(lang_reg.len(), MAX_LANGUAGE_PACKS);
    assert!(!errs.is_empty());
    let _ = std::fs::remove_dir_all(&tmp);

    // 3. Long multi-language session cycling open -> incremental edit -> viewport highlight -> close
    // across all 11 bundled DLL languages never exceeds `MAX_LOADED_GRAMMARS` (8) and drops to 0 on close.
    let discovered = LanguageRegistry::discover();
    let all_ids = [
        ("rust", "pub fn step(x: usize) -> usize { x + 1 }"),
        ("python", "def step(x: int) -> int:\n    return x + 1"),
        ("javascript", "export function step(x) { return x + 1; }"),
        (
            "typescript",
            "export function step(x: number): number { return x + 1; }",
        ),
        (
            "tsx",
            "export const View = () => <div className=\"ok\">hi</div>;",
        ),
        ("markdown", "# Heading\n- bullet\n```rs\nfn a() {}\n```"),
        ("json", "{\n  \"key\": 123\n}"),
        ("toml", "[section]\nkey = 123"),
        ("c", "int step(int x) { return x + 1; }"),
        (
            "cpp",
            "namespace n { constexpr int step(int x) { return x + 1; } }",
        ),
        (
            "csharp",
            "public class C { public int Step(int x) => x + 1; }",
        ),
    ];

    let mut session = SyntaxSession::new();
    for round in 0..5 {
        for &(id, sample) in &all_ids {
            let pack = discovered.get(id);
            let lines: Vec<&str> = sample.split('\n').collect();
            session.sync_document(pack, true, lines.len(), |r| {
                lines.get(r).copied().map(Cow::Borrowed)
            });
            assert!(
                session.snapshot().is_active(),
                "expected active syntax for {id}"
            );
            let _ = session.snapshot().highlight_lines(0, &lines);
            session.apply_incremental_edit(
                EditDelta {
                    start: Point::new(0, 0),
                    old_end: Point::new(0, 0),
                    new_end: Point::new(0, 0),
                    deleted_bytes: 0,
                    inserted_bytes: 0,
                },
                lines.len(),
                |r| lines.get(r).copied().map(Cow::Borrowed),
            );
            assert!(
                session.registry.loaded_count() <= MAX_LOADED_GRAMMARS,
                "round {round} ({id}): loaded_count {} exceeded MAX_LOADED_GRAMMARS",
                session.registry.loaded_count()
            );
        }
        // Closing all tabs at the end of each round unloads 100% of `grammar.dll`s.
        session.retain_languages(|_| false);
        assert_eq!(session.registry.loaded_count(), 0);
        assert!(!session.snapshot().is_active());
    }
}
