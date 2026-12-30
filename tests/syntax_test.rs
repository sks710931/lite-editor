//! Unit and integration tests for lazy Tree-sitter syntax highlighting (`#12` / `F5`).

use std::borrow::Cow;
use std::ops::Range;

use lite_editor::core::search::SearchOptions;
use lite_editor::syntax::{
    EditDelta, FULL_PARSE_MAX_BYTES, HighlightKind, SyntaxSession, SyntaxToken,
    compose_line_highlights,
};
use tree_sitter::Point;

fn sync_str(session: &mut SyntaxSession, grammar: Option<&str>, enabled: bool, text: &str) {
    let lines: Vec<&str> = text.split('\n').collect();
    session.sync_document(grammar, enabled, lines.len(), |row| {
        lines.get(row).copied().map(Cow::Borrowed)
    });
}

fn highlight_str(session: &SyntaxSession, text: &str) -> Vec<Vec<(Range<usize>, SyntaxToken)>> {
    let lines: Vec<&str> = text.split('\n').collect();
    session.snapshot().highlight_lines(0, &lines)
}

fn token_for(
    line_spans: &[(Range<usize>, SyntaxToken)],
    line_text: &str,
    needle: &str,
) -> Option<SyntaxToken> {
    let start = line_text.find(needle)?;
    let end = start + needle.len();
    line_spans
        .iter()
        .find(|(r, _)| r.start == start && r.end == end)
        .map(|(_, tok)| *tok)
}

#[test]
fn grammars_load_strictly_lazily_and_respect_toggle_and_missing_builtins() {
    let mut session = SyntaxSession::new();
    assert_eq!(session.registry.loaded_count(), 0);
    assert!(!session.snapshot().is_active());

    // Plain text and not-yet-bundled built-ins (#26) load zero grammars.
    sync_str(&mut session, None, true, "plain text");
    assert_eq!(session.registry.loaded_count(), 0);
    assert!(!session.snapshot().is_active());

    sync_str(&mut session, Some("python"), true, "def f(): pass");
    assert_eq!(session.registry.loaded_count(), 0);
    assert!(!session.snapshot().is_active());

    // Disabled setting loads zero grammars even for Rust.
    sync_str(&mut session, Some("rust"), false, "fn main() {}");
    assert_eq!(session.registry.loaded_count(), 0);
    assert!(!session.snapshot().is_active());

    // First Rust open loads only Rust.
    sync_str(&mut session, Some("rust"), true, "fn main() {}");
    assert_eq!(session.registry.loaded_count(), 1);
    assert!(session.registry.is_loaded("rust"));
    assert!(!session.registry.is_loaded("json"));
    assert!(session.snapshot().is_active());
    assert!(!session.snapshot().is_windowed());

    // Switching back to plain text drops the active Tree while keeping the compiled grammar cached.
    sync_str(&mut session, None, true, "notes");
    assert!(!session.snapshot().is_active());
    assert_eq!(session.registry.loaded_count(), 1);

    // Opening JSON and TOML loads each on demand.
    sync_str(&mut session, Some("json"), true, r#"{"a": 1}"#);
    assert_eq!(session.registry.loaded_count(), 2);
    sync_str(&mut session, Some("toml"), true, "a = 1");
    assert_eq!(session.registry.loaded_count(), 3);
}

#[test]
fn rust_json_and_toml_queries_extract_expected_tokens_and_nested_escapes() {
    let mut session = SyntaxSession::new();

    let rust_src = "\
/// Doc line
#[derive(Debug)]
pub fn greet(name: &str) -> usize {
    let msg = \"hi\\n\";
    println!(\"{}\", MAX_CAP + 42);
    // note
}";
    sync_str(&mut session, Some("rust"), true, rust_src);
    let rs_lines: Vec<&str> = rust_src.split('\n').collect();
    let rs_hl = highlight_str(&session, rust_src);

    assert_eq!(
        token_for(&rs_hl[0], rs_lines[0], "/// Doc line"),
        Some(SyntaxToken::DocComment)
    );
    assert!(SyntaxToken::DocComment.dark_style().italic);
    assert_eq!(
        token_for(&rs_hl[1], rs_lines[1], "derive"),
        Some(SyntaxToken::Attribute)
    );
    assert_eq!(
        token_for(&rs_hl[1], rs_lines[1], "Debug"),
        Some(SyntaxToken::Constructor)
    );
    assert_eq!(
        token_for(&rs_hl[2], rs_lines[2], "pub"),
        Some(SyntaxToken::Keyword)
    );
    assert_eq!(
        token_for(&rs_hl[2], rs_lines[2], "fn"),
        Some(SyntaxToken::Keyword)
    );
    assert_eq!(
        token_for(&rs_hl[2], rs_lines[2], "greet"),
        Some(SyntaxToken::Function)
    );
    assert_eq!(
        token_for(&rs_hl[2], rs_lines[2], "name"),
        Some(SyntaxToken::Parameter)
    );
    assert_eq!(
        token_for(&rs_hl[2], rs_lines[2], "str"),
        Some(SyntaxToken::BuiltinType)
    );
    // Escape `\n` splits the enclosing `"hi\n"` string literal cleanly.
    assert_eq!(
        token_for(&rs_hl[3], rs_lines[3], "\"hi"),
        Some(SyntaxToken::String)
    );
    assert_eq!(
        token_for(&rs_hl[3], rs_lines[3], "\\n"),
        Some(SyntaxToken::Escape)
    );
    assert_eq!(
        token_for(&rs_hl[4], rs_lines[4], "println!"),
        Some(SyntaxToken::Macro)
    );
    assert_eq!(
        token_for(&rs_hl[4], rs_lines[4], "MAX_CAP"),
        Some(SyntaxToken::Constant)
    );
    assert_eq!(
        token_for(&rs_hl[4], rs_lines[4], "42"),
        Some(SyntaxToken::Number)
    );
    assert_eq!(
        token_for(&rs_hl[5], rs_lines[5], "// note"),
        Some(SyntaxToken::Comment)
    );

    // JSON distinguishes object property keys from string values.
    let json_src = "{\n  \"count\": 42,\n  \"ok\": true,\n  \"msg\": \"a\\tb\"\n}";
    sync_str(&mut session, Some("json"), true, json_src);
    let js_lines: Vec<&str> = json_src.split('\n').collect();
    let js_hl = highlight_str(&session, json_src);
    assert_eq!(
        token_for(&js_hl[1], js_lines[1], "\"count\""),
        Some(SyntaxToken::Property)
    );
    assert_eq!(
        token_for(&js_hl[1], js_lines[1], "42"),
        Some(SyntaxToken::Number)
    );
    assert_eq!(
        token_for(&js_hl[2], js_lines[2], "true"),
        Some(SyntaxToken::Boolean)
    );
    assert_eq!(
        token_for(&js_hl[3], js_lines[3], "\\t"),
        Some(SyntaxToken::Escape)
    );

    // TOML highlights table headers, keys, values, and comments.
    let toml_src = "[package]\nname = \"lite-editor\"\nedition = 2024 # comment";
    sync_str(&mut session, Some("toml"), true, toml_src);
    let tm_lines: Vec<&str> = toml_src.split('\n').collect();
    let tm_hl = highlight_str(&session, toml_src);
    assert_eq!(
        token_for(&tm_hl[0], tm_lines[0], "package"),
        Some(SyntaxToken::Type)
    );
    assert_eq!(
        token_for(&tm_hl[1], tm_lines[1], "name"),
        Some(SyntaxToken::Property)
    );
    assert_eq!(
        token_for(&tm_hl[1], tm_lines[1], "\"lite-editor\""),
        Some(SyntaxToken::String)
    );
    assert_eq!(
        token_for(&tm_hl[2], tm_lines[2], "2024"),
        Some(SyntaxToken::Number)
    );
    assert_eq!(
        token_for(&tm_hl[2], tm_lines[2], "# comment"),
        Some(SyntaxToken::Comment)
    );
}

#[test]
fn incremental_edits_match_fresh_reparse_including_multiline_comments() {
    let mut inc = SyntaxSession::new();
    let initial = "fn demo() {\n    let x = 10;\n    let y = 20;\n}";
    sync_str(&mut inc, Some("rust"), true, initial);
    let rev0 = inc.snapshot().revision();

    // 1. Replace `10` (row 1, col 12..14) with `"hello"` (7 bytes).
    let step1 = "fn demo() {\n    let x = \"hello\";\n    let y = 20;\n}";
    let lines1: Vec<&str> = step1.split('\n').collect();
    inc.apply_incremental_edit(
        EditDelta {
            start: Point::new(1, 12),
            old_end: Point::new(1, 14),
            new_end: Point::new(1, 19),
            deleted_bytes: 2,
            inserted_bytes: 7,
        },
        lines1.len(),
        |row| lines1.get(row).copied().map(Cow::Borrowed),
    );
    assert!(inc.snapshot().revision() > rev0);

    let mut fresh = SyntaxSession::new();
    sync_str(&mut fresh, Some("rust"), true, step1);
    assert_eq!(highlight_str(&inc, step1), highlight_str(&fresh, step1));

    // 2. Insert `/*\n` at start of row 1 (turning row 1 & 2 into a block comment) and close `*/` on row 3.
    let step2 = "fn demo() {\n/*\n    let x = \"hello\";\n    let y = 20;*/\n}";
    let lines2: Vec<&str> = step2.split('\n').collect();
    inc.apply_incremental_edit(
        EditDelta {
            start: Point::new(1, 0),
            old_end: Point::new(2, 15),
            new_end: Point::new(3, 17),
            deleted_bytes: "    let x = \"hello\";\n    let y = 20;".len(),
            inserted_bytes: "/*\n    let x = \"hello\";\n    let y = 20;*/".len(),
        },
        lines2.len(),
        |row| lines2.get(row).copied().map(Cow::Borrowed),
    );
    sync_str(&mut fresh, Some("rust"), true, step2);
    assert_eq!(highlight_str(&inc, step2), highlight_str(&fresh, step2));
}

#[test]
fn large_documents_above_full_parse_cap_switch_to_zero_tree_windowed_mode() {
    let sample_line = "pub fn compute_item(input: usize) -> usize { input + 1 } // sample";
    let line_count = (FULL_PARSE_MAX_BYTES / sample_line.len()) + 500;

    let mut session = SyntaxSession::new();
    session.sync_document(Some("rust"), true, line_count, |row| {
        (row < line_count).then_some(Cow::Borrowed(sample_line))
    });

    let snap = session.snapshot();
    assert!(snap.is_active());
    assert!(
        snap.is_windowed(),
        "expected > 256 KB file to use zero-persistent-AST windowed mode"
    );

    let window = [sample_line; 8];
    let spans = snap.highlight_lines(25_000, &window);
    assert_eq!(spans.len(), 8);
    assert_eq!(
        token_for(&spans[3], sample_line, "pub"),
        Some(SyntaxToken::Keyword)
    );
    assert_eq!(
        token_for(&spans[3], sample_line, "compute_item"),
        Some(SyntaxToken::Function)
    );
    assert_eq!(
        token_for(&spans[3], sample_line, "// sample"),
        Some(SyntaxToken::Comment)
    );
}

#[test]
fn search_matches_overlay_and_split_syntax_tokens_cleanly() {
    let line = "pub fn compute_value() {}";
    let mut session = SyntaxSession::new();
    sync_str(&mut session, Some("rust"), true, line);
    let syn_spans = &highlight_str(&session, line)[0];

    let opts = SearchOptions {
        query: "compute".into(),
        match_case: true,
        whole_word: false,
        use_regex: false,
    };
    let re = opts.compile().unwrap().unwrap();
    let composed = compose_line_highlights(syn_spans, line, Some(&re));

    let find_kind = |needle: &str| {
        let s = line.find(needle).unwrap();
        let e = s + needle.len();
        composed
            .iter()
            .find(|(r, _)| r.start == s && r.end == e)
            .map(|(_, k)| *k)
    };

    assert_eq!(
        find_kind("pub"),
        Some(HighlightKind::Syntax(SyntaxToken::Keyword))
    );
    assert_eq!(find_kind("compute"), Some(HighlightKind::SearchMatch));
    assert_eq!(
        find_kind("_value"),
        Some(HighlightKind::Syntax(SyntaxToken::Function))
    );
}
