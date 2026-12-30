//! Unit and integration tests for Model B external DLL Tree-sitter highlighting (`#12`, `#26`, `#32`, `#53`).

use std::borrow::Cow;
use std::ops::Range;
use std::path::{Path, PathBuf};

use lite_editor::core::search::SearchOptions;
use lite_editor::plugins::{LanguagePack, LanguageRegistry};
use lite_editor::syntax::{
    EditDelta, FULL_PARSE_MAX_BYTES, HighlightKind, MAX_LOADED_GRAMMARS, SyntaxRegistry,
    SyntaxSession, SyntaxToken, compose_line_highlights, load_pack_syntax,
};
use tree_sitter::Point;

fn sync_str(session: &mut SyntaxSession, pack: Option<&LanguagePack>, enabled: bool, text: &str) {
    let lines: Vec<&str> = text.split('\n').collect();
    session.sync_document(pack, enabled, lines.len(), |row| {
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

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "lite-editor-syntax-{tag}-{}-{}",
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
fn external_dll_grammars_load_lazily_fallback_without_dir_and_unload_cleanly() {
    let discovered = LanguageRegistry::discover();
    let mut session = SyntaxSession::new();
    assert_eq!(session.registry.loaded_count(), 0);
    assert_eq!(session.registry.max_loaded(), MAX_LOADED_GRAMMARS);
    assert!(!session.snapshot().is_active());

    // Bare-exe fallback (`LanguageRegistry::builtins()` has `pack_dir = None`): degrades to plain text.
    let bare = LanguageRegistry::builtins();
    sync_str(&mut session, bare.get("rust"), true, "fn main() {}");
    assert_eq!(session.registry.loaded_count(), 0);
    assert!(!session.snapshot().is_active());

    // Plain text and packs without a syntax block (e.g. `ini`) load 0 DLLs.
    sync_str(&mut session, None, true, "plain text");
    assert_eq!(session.registry.loaded_count(), 0);
    sync_str(&mut session, discovered.get("ini"), true, "[section]\nk=v");
    assert_eq!(session.registry.loaded_count(), 0);

    // Pack whose `grammar.dll` is not installed yet degrades gracefully and caches negative lookup.
    let tmp_missing = unique_temp_dir("missing-dll");
    let missing_pack_dir = tmp_missing.join("unbuilt");
    std::fs::create_dir_all(&missing_pack_dir).unwrap();
    std::fs::write(
        missing_pack_dir.join("highlights.scm"),
        "(comment) @comment",
    )
    .unwrap();
    std::fs::write(
        missing_pack_dir.join("language.json"),
        r#"{
            "schema_version": 1,
            "id": "unbuilt",
            "name": "Unbuilt",
            "extensions": ["unbuilt"],
            "syntax": {
                "grammar": { "library": "grammar.dll", "symbol": "tree_sitter_unbuilt" },
                "highlights": "highlights.scm"
            }
        }"#,
    )
    .unwrap();
    let mut custom_reg = LanguageRegistry::new();
    assert!(custom_reg.load_directory(&tmp_missing).is_empty());
    let unbuilt = custom_reg.get("unbuilt").unwrap();
    let err = load_pack_syntax(unbuilt).unwrap_err();
    assert!(err.contains("not found"));
    sync_str(&mut session, Some(unbuilt), true, "# hi");
    assert_eq!(session.registry.loaded_count(), 0);
    assert_eq!(session.registry.unavailable_count(), 1);
    assert!(!session.snapshot().is_active());
    let _ = std::fs::remove_dir_all(&tmp_missing);

    // Disabled setting loads 0 DLLs even when rust/grammar.dll is present on disk.
    sync_str(&mut session, discovered.get("rust"), false, "fn main() {}");
    assert_eq!(session.registry.loaded_count(), 0);

    // First Rust open loads ONLY `languages/rust/grammar.dll` via LoadLibraryW.
    sync_str(&mut session, discovered.get("rust"), true, "fn main() {}");
    assert_eq!(session.registry.loaded_count(), 1);
    assert!(session.registry.is_loaded("rust"));
    assert!(!session.registry.is_loaded("python"));
    assert!(session.snapshot().is_active());

    // Opening JSON and TOML loads each external `grammar.dll` on demand.
    sync_str(&mut session, discovered.get("json"), true, r#"{"a": 1}"#);
    assert_eq!(session.registry.loaded_count(), 2);
    sync_str(&mut session, discovered.get("toml"), true, "a = 1");
    assert_eq!(session.registry.loaded_count(), 3);

    // Unloading a grammar after clearing active Tree drops the DLL handle (`FreeLibrary`) safely.
    session.clear();
    assert!(session.registry.unload("rust"));
    assert_eq!(session.registry.loaded_count(), 2);
    assert!(!session.registry.is_loaded("rust"));
}

#[test]
fn drop_in_external_language_pack_works_without_rebuild() {
    let discovered = LanguageRegistry::discover();
    let json_dir = discovered
        .get("json")
        .and_then(|p| p.pack_dir.as_ref())
        .expect("json pack_dir");

    let tmp = unique_temp_dir("dropin");
    let custom_dir = tmp.join("geojson");
    std::fs::create_dir_all(&custom_dir).unwrap();

    std::fs::copy(json_dir.join("grammar.dll"), custom_dir.join("grammar.dll")).unwrap();
    std::fs::copy(
        json_dir.join("highlights.scm"),
        custom_dir.join("highlights.scm"),
    )
    .unwrap();
    std::fs::write(
        custom_dir.join("language.json"),
        r#"{
            "schema_version": 1,
            "id": "geojson",
            "name": "GeoJSON",
            "extensions": ["geojson"],
            "syntax": {
                "grammar": { "library": "grammar.dll", "symbol": "tree_sitter_json" },
                "highlights": "highlights.scm"
            }
        }"#,
    )
    .unwrap();

    let mut reg = LanguageRegistry::discover();
    let errors = reg.load_directory(&tmp);
    assert!(errors.is_empty(), "unexpected pack errors: {errors:?}");

    let pack = reg
        .for_path(Path::new("map.geojson"))
        .expect("geojson pack discovered");
    assert_eq!(pack.manifest.name, "GeoJSON");

    let mut session = SyntaxSession::new();
    let sample = "{\n  \"type\": \"Point\"\n}";
    sync_str(&mut session, Some(pack), true, sample);
    assert!(session.snapshot().is_active());
    let spans = highlight_str(&session, sample);
    assert_eq!(
        token_for(&spans[1], "  \"type\": \"Point\"", "\"type\""),
        Some(SyntaxToken::Property)
    );
    assert_eq!(
        token_for(&spans[1], "  \"type\": \"Point\"", "\"Point\""),
        Some(SyntaxToken::String)
    );

    drop(session);
    std::fs::remove_dir_all(&tmp).expect("FreeLibrary released grammar.dll lock on drop");
}

#[test]
fn tab_close_retain_and_lru_cap_release_windows_dll_handles_via_freelibrary() {
    let discovered = LanguageRegistry::discover();
    let tmp = unique_temp_dir("freelibrary-lifecycle");

    // Stage 3 real packs (including external C scanners `python` and `rust`) into `tmp`
    // so OS file-deletion locks directly prove when Win32 `LoadLibraryW` / `FreeLibrary` run.
    for (src_id, clone_id, ext, sym) in [
        ("python", "py_clone", "pyc1", "tree_sitter_python"),
        ("rust", "rs_clone", "rsc1", "tree_sitter_rust"),
        ("json", "js_clone", "jsc1", "tree_sitter_json"),
    ] {
        let src_dir = discovered
            .get(src_id)
            .and_then(|p| p.pack_dir.as_ref())
            .unwrap();
        let dst_dir = tmp.join(clone_id);
        std::fs::create_dir_all(&dst_dir).unwrap();
        std::fs::copy(src_dir.join("grammar.dll"), dst_dir.join("grammar.dll")).unwrap();
        std::fs::copy(
            src_dir.join("highlights.scm"),
            dst_dir.join("highlights.scm"),
        )
        .unwrap();
        std::fs::write(
            dst_dir.join("language.json"),
            format!(
                r#"{{
                    "schema_version": 1,
                    "id": "{clone_id}",
                    "name": "{clone_id}",
                    "extensions": ["{ext}"],
                    "syntax": {{
                        "grammar": {{ "library": "grammar.dll", "symbol": "{sym}" }},
                        "highlights": "highlights.scm"
                    }}
                }}"#
            ),
        )
        .unwrap();
    }

    let mut reg = LanguageRegistry::new();
    assert!(reg.load_directory(&tmp).is_empty());

    // 1. Tab-close unloading (`SyntaxSession::retain_languages`, `#53`):
    let mut session = SyntaxSession::new();
    sync_str(
        &mut session,
        reg.get("py_clone"),
        true,
        "def run(x):\n    return x + 1",
    );
    sync_str(
        &mut session,
        reg.get("rs_clone"),
        true,
        "pub fn main() { let x = 1; }",
    );
    assert_eq!(session.registry.loaded_count(), 2);
    assert_eq!(session.active_language_id(), Some("rs_clone"));

    let py_dll = tmp.join("py_clone").join("grammar.dll");
    let rs_dll = tmp.join("rs_clone").join("grammar.dll");

    // On Windows, mapped DLLs cannot be deleted while `HMODULE` is open.
    if cfg!(windows) {
        assert!(
            std::fs::remove_file(&py_dll).is_err(),
            "mapped py_clone/grammar.dll must be locked by Windows while loaded"
        );
    }

    // Closing the last `py_clone` tab unloads `py_clone` while `rs_clone` stays active.
    let evicted = session.retain_languages(|id| id == "rs_clone");
    assert_eq!(evicted, 1);
    assert!(!session.registry.is_loaded("py_clone"));
    assert!(session.registry.is_loaded("rs_clone"));
    std::fs::remove_file(&py_dll).expect("FreeLibrary immediately released py_clone/grammar.dll");

    // Closing the active `rs_clone` tab (with live `TSParser` + external C scanner + `TSTree`)
    // tears down `TSParser` -> `TSTree` -> `CompiledSyntax` -> `FreeLibrary` cleanly.
    let evicted_active = session.retain_languages(|_| false);
    assert_eq!(evicted_active, 1);
    assert_eq!(session.registry.loaded_count(), 0);
    assert!(!session.snapshot().is_active());
    std::fs::remove_file(&rs_dll)
        .expect("FreeLibrary immediately released active rs_clone/grammar.dll");

    // Re-copy DLLs to verify bounded LRU eviction (`SyntaxRegistry::with_max_loaded(2)`).
    for (src_id, clone_id) in [("python", "py_clone"), ("rust", "rs_clone")] {
        let src_dir = discovered.get(src_id).unwrap().pack_dir.as_ref().unwrap();
        std::fs::copy(
            src_dir.join("grammar.dll"),
            tmp.join(clone_id).join("grammar.dll"),
        )
        .unwrap();
    }

    let mut lru = SyntaxRegistry::with_max_loaded(2);
    assert!(lru.get_or_load(reg.get("py_clone").unwrap()).is_some());
    assert!(lru.get_or_load(reg.get("rs_clone").unwrap()).is_some());
    // Touch `py_clone` so `rs_clone` becomes least-recently-used.
    assert!(lru.get_or_load(reg.get("py_clone").unwrap()).is_some());
    // Loading `js_clone` must evict `rs_clone` and call `FreeLibrary` on its DLL.
    assert!(lru.get_or_load(reg.get("js_clone").unwrap()).is_some());
    assert_eq!(lru.loaded_count(), 2);
    assert!(lru.is_loaded("py_clone"));
    assert!(lru.is_loaded("js_clone"));
    assert!(!lru.is_loaded("rs_clone"));
    std::fs::remove_file(&rs_dll)
        .expect("LRU eviction released rs_clone/grammar.dll via FreeLibrary");

    drop(lru);
    std::fs::remove_dir_all(&tmp).expect("all remaining DLL locks released on drop");
}

#[test]
fn all_eleven_bundled_dll_packs_compile_and_extract_expected_tokens() {
    let reg = LanguageRegistry::discover();
    let mut session = SyntaxSession::new();

    // 1. Rust
    let rust_src = "\
/// Doc line
#[derive(Debug)]
pub fn greet(name: &str) -> usize {
    let msg = \"hi\\n\";
    println!(\"{}\", MAX_CAP + 42);
}";
    sync_str(&mut session, reg.get("rust"), true, rust_src);
    let rs_lines: Vec<&str> = rust_src.split('\n').collect();
    let rs_hl = highlight_str(&session, rust_src);
    assert_eq!(
        token_for(&rs_hl[0], rs_lines[0], "/// Doc line"),
        Some(SyntaxToken::DocComment)
    );
    assert_eq!(
        token_for(&rs_hl[1], rs_lines[1], "derive"),
        Some(SyntaxToken::Attribute)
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
        token_for(&rs_hl[3], rs_lines[3], "\\n"),
        Some(SyntaxToken::Escape)
    );
    assert_eq!(
        token_for(&rs_hl[4], rs_lines[4], "println!"),
        Some(SyntaxToken::Macro)
    );

    // 2. JSON
    let json_src = "{\n  \"count\": 42,\n  \"ok\": true,\n  \"msg\": \"a\\tb\"\n}";
    sync_str(&mut session, reg.get("json"), true, json_src);
    let json_lines: Vec<&str> = json_src.split('\n').collect();
    let json_hl = highlight_str(&session, json_src);
    assert_eq!(
        token_for(&json_hl[1], json_lines[1], "\"count\""),
        Some(SyntaxToken::Property)
    );
    assert_eq!(
        token_for(&json_hl[2], json_lines[2], "true"),
        Some(SyntaxToken::Boolean)
    );
    assert_eq!(
        token_for(&json_hl[3], json_lines[3], "\\t"),
        Some(SyntaxToken::Escape)
    );

    // 3. TOML
    let toml_src = "[package]\nname = \"lite-editor\"\nedition = 2024 # comment";
    sync_str(&mut session, reg.get("toml"), true, toml_src);
    let toml_lines: Vec<&str> = toml_src.split('\n').collect();
    let toml_hl = highlight_str(&session, toml_src);
    assert_eq!(
        token_for(&toml_hl[0], toml_lines[0], "package"),
        Some(SyntaxToken::Type)
    );
    assert_eq!(
        token_for(&toml_hl[1], toml_lines[1], "name"),
        Some(SyntaxToken::Property)
    );
    assert_eq!(
        token_for(&toml_hl[2], toml_lines[2], "# comment"),
        Some(SyntaxToken::Comment)
    );

    // 4. Python (#26)
    let py_src = "\
@dataclass
class Worker:
    def compute(self, count: int) -> bool:
        msg = \"ok\\n\"
        return True # note";
    sync_str(&mut session, reg.get("python"), true, py_src);
    let py_lines: Vec<&str> = py_src.split('\n').collect();
    let py_hl = highlight_str(&session, py_src);
    assert_eq!(
        token_for(&py_hl[0], py_lines[0], "@dataclass"),
        Some(SyntaxToken::Attribute)
    );
    assert_eq!(
        token_for(&py_hl[1], py_lines[1], "class"),
        Some(SyntaxToken::Keyword)
    );
    assert_eq!(
        token_for(&py_hl[1], py_lines[1], "Worker"),
        Some(SyntaxToken::Type)
    );
    assert_eq!(
        token_for(&py_hl[2], py_lines[2], "compute"),
        Some(SyntaxToken::Function)
    );
    assert_eq!(
        token_for(&py_hl[2], py_lines[2], "self"),
        Some(SyntaxToken::BuiltinVar)
    );
    assert_eq!(
        token_for(&py_hl[2], py_lines[2], "count"),
        Some(SyntaxToken::Parameter)
    );
    assert_eq!(
        token_for(&py_hl[3], py_lines[3], "\\n"),
        Some(SyntaxToken::Escape)
    );
    assert_eq!(
        token_for(&py_hl[4], py_lines[4], "True"),
        Some(SyntaxToken::Boolean)
    );
    assert_eq!(
        token_for(&py_hl[4], py_lines[4], "# note"),
        Some(SyntaxToken::Comment)
    );

    // 5. JavaScript + JSX (#26)
    let js_src = "\
export function renderCard(title) {
  const MAX_ITEMS = 10;
  return <div className=\"card\">{title}</div>;
}";
    sync_str(&mut session, reg.get("javascript"), true, js_src);
    let js_lines: Vec<&str> = js_src.split('\n').collect();
    let js_hl = highlight_str(&session, js_src);
    assert_eq!(
        token_for(&js_hl[0], js_lines[0], "export"),
        Some(SyntaxToken::Keyword)
    );
    assert_eq!(
        token_for(&js_hl[0], js_lines[0], "renderCard"),
        Some(SyntaxToken::Function)
    );
    assert_eq!(
        token_for(&js_hl[1], js_lines[1], "MAX_ITEMS"),
        Some(SyntaxToken::Constant)
    );
    assert_eq!(
        token_for(&js_hl[2], js_lines[2], "div"),
        Some(SyntaxToken::BuiltinVar)
    );
    assert_eq!(
        token_for(&js_hl[2], js_lines[2], "className"),
        Some(SyntaxToken::Attribute)
    );

    // 6. TypeScript (#26)
    let ts_src = "\
export interface Config {
  readonly port: number;
}
export function connect(cfg: Config): boolean { return true; }";
    sync_str(&mut session, reg.get("typescript"), true, ts_src);
    let ts_lines: Vec<&str> = ts_src.split('\n').collect();
    let ts_hl = highlight_str(&session, ts_src);
    assert_eq!(
        token_for(&ts_hl[0], ts_lines[0], "interface"),
        Some(SyntaxToken::Keyword)
    );
    assert_eq!(
        token_for(&ts_hl[0], ts_lines[0], "Config"),
        Some(SyntaxToken::Type)
    );
    assert_eq!(
        token_for(&ts_hl[1], ts_lines[1], "number"),
        Some(SyntaxToken::BuiltinType)
    );
    assert_eq!(
        token_for(&ts_hl[3], ts_lines[3], "connect"),
        Some(SyntaxToken::Function)
    );
    assert_eq!(
        token_for(&ts_hl[3], ts_lines[3], "cfg"),
        Some(SyntaxToken::Parameter)
    );

    // 7. TSX (#26)
    let tsx_src = "\
export function Badge(label: string) {
  return <span role=\"status\">{label}</span>;
}";
    sync_str(&mut session, reg.get("tsx"), true, tsx_src);
    let tsx_lines: Vec<&str> = tsx_src.split('\n').collect();
    let tsx_hl = highlight_str(&session, tsx_src);
    assert_eq!(
        token_for(&tsx_hl[0], tsx_lines[0], "string"),
        Some(SyntaxToken::BuiltinType)
    );
    assert_eq!(
        token_for(&tsx_hl[1], tsx_lines[1], "span"),
        Some(SyntaxToken::BuiltinVar)
    );
    assert_eq!(
        token_for(&tsx_hl[1], tsx_lines[1], "role"),
        Some(SyntaxToken::Attribute)
    );

    // 8. Markdown (#26)
    let md_src = "\
# Architecture Guide
- Item one
```rust
fn demo() {}
```";
    sync_str(&mut session, reg.get("markdown"), true, md_src);
    let md_lines: Vec<&str> = md_src.split('\n').collect();
    let md_hl = highlight_str(&session, md_src);
    assert_eq!(
        token_for(&md_hl[0], md_lines[0], "#"),
        Some(SyntaxToken::Punctuation)
    );
    assert_eq!(
        token_for(&md_hl[0], md_lines[0], "Architecture Guide"),
        Some(SyntaxToken::BuiltinVar)
    );
    assert_eq!(
        token_for(&md_hl[1], md_lines[1], "- "),
        Some(SyntaxToken::Punctuation)
    );
    assert_eq!(
        token_for(&md_hl[3], md_lines[3], "fn demo() {}"),
        Some(SyntaxToken::String)
    );

    // 9. C (#26)
    let c_src = "\
#include <stdio.h>
#define MAX_BUF 64
int compute(int x) { return x + MAX_BUF; } /* ok */";
    sync_str(&mut session, reg.get("c"), true, c_src);
    let c_lines: Vec<&str> = c_src.split('\n').collect();
    let c_hl = highlight_str(&session, c_src);
    assert_eq!(
        token_for(&c_hl[0], c_lines[0], "#include"),
        Some(SyntaxToken::Keyword)
    );
    assert_eq!(
        token_for(&c_hl[0], c_lines[0], "<stdio.h>"),
        Some(SyntaxToken::String)
    );
    assert_eq!(
        token_for(&c_hl[2], c_lines[2], "int"),
        Some(SyntaxToken::BuiltinType)
    );
    assert_eq!(
        token_for(&c_hl[2], c_lines[2], "compute"),
        Some(SyntaxToken::Function)
    );
    assert_eq!(
        token_for(&c_hl[2], c_lines[2], "MAX_BUF"),
        Some(SyntaxToken::Constant)
    );

    // 10. C++ (#26)
    let cpp_src = "\
namespace core {
constexpr auto reset() -> void {
    void* ptr = nullptr; // c++
}
}";
    sync_str(&mut session, reg.get("cpp"), true, cpp_src);
    let cpp_lines: Vec<&str> = cpp_src.split('\n').collect();
    let cpp_hl = highlight_str(&session, cpp_src);
    assert_eq!(
        token_for(&cpp_hl[0], cpp_lines[0], "namespace"),
        Some(SyntaxToken::Keyword)
    );
    assert_eq!(
        token_for(&cpp_hl[0], cpp_lines[0], "core"),
        Some(SyntaxToken::Type)
    );
    assert_eq!(
        token_for(&cpp_hl[1], cpp_lines[1], "constexpr"),
        Some(SyntaxToken::Keyword)
    );
    assert_eq!(
        token_for(&cpp_hl[1], cpp_lines[1], "auto"),
        Some(SyntaxToken::BuiltinType)
    );
    assert_eq!(
        token_for(&cpp_hl[1], cpp_lines[1], "reset"),
        Some(SyntaxToken::Function)
    );
    assert_eq!(
        token_for(&cpp_hl[2], cpp_lines[2], "nullptr"),
        Some(SyntaxToken::Boolean)
    );

    // 11. C# (#26 optional pack)
    let cs_src = "\
/// Summary doc
[Serializable]
public class Greeter {
    public string Run(int count) => \"ok\";
}";
    sync_str(&mut session, reg.get("csharp"), true, cs_src);
    let cs_lines: Vec<&str> = cs_src.split('\n').collect();
    let cs_hl = highlight_str(&session, cs_src);
    assert_eq!(
        token_for(&cs_hl[0], cs_lines[0], "/// Summary doc"),
        Some(SyntaxToken::DocComment)
    );
    assert_eq!(
        token_for(&cs_hl[1], cs_lines[1], "Serializable"),
        Some(SyntaxToken::Attribute)
    );
    assert_eq!(
        token_for(&cs_hl[2], cs_lines[2], "Greeter"),
        Some(SyntaxToken::Type)
    );
    assert_eq!(
        token_for(&cs_hl[3], cs_lines[3], "string"),
        Some(SyntaxToken::BuiltinType)
    );
    assert_eq!(
        token_for(&cs_hl[3], cs_lines[3], "Run"),
        Some(SyntaxToken::Function)
    );
    assert_eq!(
        token_for(&cs_hl[3], cs_lines[3], "count"),
        Some(SyntaxToken::Parameter)
    );

    // Even after opening all 11 languages sequentially, `MAX_LOADED_GRAMMARS` (8) bounds `SyntaxRegistry`!
    assert!(session.registry.loaded_count() <= MAX_LOADED_GRAMMARS);
    assert_eq!(session.registry.loaded_count(), MAX_LOADED_GRAMMARS);
}

#[test]
fn incremental_edits_and_windowed_mode_work_with_external_dll_grammars() {
    let reg = LanguageRegistry::discover();
    let rust_pack = reg.get("rust");

    let mut inc = SyntaxSession::new();
    let initial = "fn demo() {\n    let x = 10;\n    let y = 20;\n}";
    sync_str(&mut inc, rust_pack, true, initial);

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

    let mut fresh = SyntaxSession::new();
    sync_str(&mut fresh, rust_pack, true, step1);
    assert_eq!(highlight_str(&inc, step1), highlight_str(&fresh, step1));

    // > 256 KB document switches to zero-Tree windowed mode using the dynamically loaded DLL.
    let sample_line = "pub fn compute_item(input: usize) -> usize { input + 1 } // sample";
    let line_count = (FULL_PARSE_MAX_BYTES / sample_line.len()) + 500;
    inc.sync_document(rust_pack, true, line_count, |row| {
        (row < line_count).then_some(Cow::Borrowed(sample_line))
    });
    assert!(inc.snapshot().is_windowed());
    let spans = inc.snapshot().highlight_lines(10_000, &[sample_line; 4]);
    assert_eq!(
        token_for(&spans[1], sample_line, "compute_item"),
        Some(SyntaxToken::Function)
    );
}

#[test]
fn search_matches_overlay_and_split_syntax_tokens_cleanly() {
    let reg = LanguageRegistry::discover();
    let line = "pub fn compute_value() {}";
    let mut session = SyntaxSession::new();
    sync_str(&mut session, reg.get("rust"), true, line);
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
