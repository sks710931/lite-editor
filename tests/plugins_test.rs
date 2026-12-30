//! Integration tests for declarative language pack manifests, validation, and registry (`F8.1`).

use std::path::{Path, PathBuf};

use lite_editor::plugins::builtins::BUILTIN_MANIFESTS;
use lite_editor::plugins::{
    GrammarSource, LanguageRegistry, MAX_MANIFEST_BYTES, ManifestError, PLAIN_TEXT_LABEL,
    load_manifest_file, parse_manifest_str,
};

fn unique_temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "lite-editor-plugins-{tag}-{}-{}",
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
fn all_builtin_manifests_parse_validate_and_register() {
    assert_eq!(BUILTIN_MANIFESTS.len(), 28);
    for &(expected_id, raw_json) in BUILTIN_MANIFESTS {
        let manifest = parse_manifest_str(raw_json)
            .unwrap_or_else(|e| panic!("built-in pack '{expected_id}' failed validation: {e}"));
        assert_eq!(manifest.id, expected_id);
        assert_eq!(manifest.schema_version, 1);
    }

    let reg = LanguageRegistry::builtins();
    assert_eq!(reg.len(), BUILTIN_MANIFESTS.len());
    assert!(!reg.is_empty());
    assert_eq!(reg.iter().count(), BUILTIN_MANIFESTS.len());
}

#[test]
fn language_detection_covers_extensions_filenames_and_tsx_split() {
    let reg = LanguageRegistry::builtins();

    assert_eq!(reg.language_name_for_path(None), PLAIN_TEXT_LABEL);
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("src/main.rs"))),
        "Rust"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("SCRIPT.PY"))),
        "Python"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("web/app.ts"))),
        "TypeScript"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("web/App.tsx"))),
        "TSX"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("web/App.jsx"))),
        "JavaScript"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("Cargo.toml"))),
        "TOML"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("README.md"))),
        "Markdown"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("Makefile"))),
        "Makefile"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("Dockerfile"))),
        "Dockerfile"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("CMakeLists.txt"))),
        "CMake"
    );
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("notes.unknown"))),
        PLAIN_TEXT_LABEL
    );

    let tsx = reg.for_path(Path::new("ui/View.tsx")).unwrap();
    assert_eq!(tsx.manifest.id, "tsx");
    assert_eq!(
        tsx.manifest
            .lsp
            .as_ref()
            .unwrap()
            .effective_language_id(&tsx.manifest.id),
        "typescriptreact"
    );
    assert_eq!(
        tsx.manifest.syntax.as_ref().unwrap().grammar,
        GrammarSource {
            library: "grammar.dll".into(),
            symbol: "tree_sitter_tsx".into(),
        }
    );
}

#[test]
fn external_library_manifest_round_trips_and_supports_lsp_init_options() {
    let json = r#"{
        "schema_version": 1,
        "id": "wgsl",
        "name": "WGSL",
        "extensions": ["WGSL"],
        "filenames": ["shader.wgsl.template"],
        "comments": { "line": "//", "block": ["/*", "*/"] },
        "brackets": [["{", "}"], ["(", ")"]],
        "formatter": { "program": "wgslfmt", "args": ["--stdin"], "stdin": true },
        "lsp": {
            "program": "wgsl_analyzer",
            "args": ["--stdio"],
            "root_markers": ["Cargo.toml"],
            "initialization_options": { "inlayHints": true }
        },
        "syntax": {
            "grammar": { "library": "bin/wgsl.dll", "symbol": "tree_sitter_wgsl" },
            "highlights": "queries/highlights.scm",
            "injections": null,
            "locals": "queries/locals.scm"
        }
    }"#;

    let parsed = parse_manifest_str(json).expect("valid external pack");
    // Uppercase extension in JSON is normalized to lowercase.
    assert_eq!(parsed.extensions, vec!["wgsl"]);
    assert_eq!(
        parsed
            .lsp
            .as_ref()
            .unwrap()
            .effective_language_id(&parsed.id),
        "wgsl"
    );
    assert_eq!(
        parsed.syntax.as_ref().unwrap().grammar,
        GrammarSource {
            library: "bin/wgsl.dll".into(),
            symbol: "tree_sitter_wgsl".into(),
        }
    );

    let serialized = serde_json::to_string_pretty(&parsed).unwrap();
    let reparsed = parse_manifest_str(&serialized).unwrap();
    assert_eq!(parsed, reparsed);
}

#[test]
fn validator_rejects_unknown_fields_bad_versions_and_unsafe_paths() {
    // Unsupported schema_version.
    let bad_ver = r#"{"schema_version": 2, "id": "x", "name": "X"}"#;
    assert_eq!(
        parse_manifest_str(bad_ver),
        Err(ManifestError::UnsupportedSchemaVersion {
            found: 2,
            supported: 1,
        })
    );

    // Unknown top-level field (typo "formater") caught by deny_unknown_fields.
    let typo = r#"{"schema_version": 1, "id": "x", "name": "X", "formater": null}"#;
    assert!(matches!(
        parse_manifest_str(typo),
        Err(ManifestError::Json(_))
    ));

    // Unknown nested grammar field (including removed `builtin`), empty object, or missing `symbol`.
    for bad_grammar in [
        r#"{"builtin": "rust"}"#,
        r#"{}"#,
        r#"{"library": "a.dll", "symbol": "tree_sitter_x", "extra": 1}"#,
        r#"{"library": "a.dll"}"#,
    ] {
        let raw = format!(
            r#"{{"schema_version":1,"id":"x","name":"X","syntax":{{"grammar":{bad_grammar},"highlights":"h.scm"}}}}"#
        );
        assert!(
            matches!(parse_manifest_str(&raw), Err(ManifestError::Json(_))),
            "expected error for grammar {bad_grammar}"
        );
    }

    // Invalid IDs, leading-dot/duplicate extensions, non-object LSP options, empty tokens.
    let invalid_cases = [
        (r#"{"schema_version":1,"id":"BadUpper","name":"X"}"#, "id"),
        (r#"{"schema_version":1,"id":"-dash","name":"X"}"#, "id"),
        (r#"{"schema_version":1,"id":"x","name":"   "}"#, "name"),
        (
            r#"{"schema_version":1,"id":"x","name":"X","extensions":[".rs"]}"#,
            "extensions",
        ),
        (
            r#"{"schema_version":1,"id":"x","name":"X","extensions":["rs","RS"]}"#,
            "extensions",
        ),
        (
            r#"{"schema_version":1,"id":"x","name":"X","filenames":["sub/Makefile"]}"#,
            "filenames",
        ),
        (
            r#"{"schema_version":1,"id":"x","name":"X","comments":{"line":"  "}}"#,
            "comments.line",
        ),
        (
            r#"{"schema_version":1,"id":"x","name":"X","brackets":[["{",""]]}"#,
            "brackets",
        ),
        (
            r#"{"schema_version":1,"id":"x","name":"X","formatter":{"program":" "}}"#,
            "formatter.program",
        ),
        (
            r#"{"schema_version":1,"id":"x","name":"X","lsp":{"program":"p","initialization_options":"bad"}}"#,
            "lsp.initialization_options",
        ),
        (
            r#"{"schema_version":1,"id":"x","name":"X","syntax":{"grammar":{"library":"g.dll","symbol":"123bad"},"highlights":"h.scm"}}"#,
            "syntax.grammar.symbol",
        ),
    ];
    for (raw, expected_field) in invalid_cases {
        match parse_manifest_str(raw) {
            Err(ManifestError::InvalidField { field, .. }) => assert_eq!(field, expected_field),
            other => panic!("expected InvalidField({expected_field}), got {other:?}"),
        }
    }

    // Path traversal, drive prefix, UNC, and absolute paths are rejected across all path fields.
    for unsafe_path in [
        "../escape.scm",
        "queries/../../escape.scm",
        "/etc/passwd",
        "\\\\server\\share\\x.scm",
        "C:\\Windows\\System32\\x.dll",
    ] {
        let escaped = unsafe_path.replace('\\', "\\\\");
        let raw = format!(
            r#"{{"schema_version":1,"id":"x","name":"X","syntax":{{"grammar":{{"library":"g.dll","symbol":"tree_sitter_x"}},"highlights":"{escaped}"}}}}"#
        );
        assert!(
            matches!(
                parse_manifest_str(&raw),
                Err(ManifestError::InvalidField {
                    field: "syntax.highlights",
                    ..
                })
            ),
            "unsafe path was not rejected: {unsafe_path}"
        );
    }

    // Oversized manifest cap (64 KB).
    let huge = " ".repeat(MAX_MANIFEST_BYTES as usize + 1);
    assert!(matches!(
        parse_manifest_str(&huge),
        Err(ManifestError::TooLarge { .. })
    ));
}

#[test]
fn registry_overrides_cleanly_and_loads_pack_directories_gracefully() {
    let mut reg = LanguageRegistry::builtins();
    // Built-in C owns .h initially.
    assert_eq!(reg.for_path(Path::new("foo.h")).unwrap().manifest.id, "c");

    // Another pack ("cpp-headers") claiming .h overrides .h while C keeps .c.
    reg.register_json(
        r#"{"schema_version":1,"id":"cpp-headers","name":"C++ Header","extensions":["h"]}"#,
        None,
    )
    .unwrap();
    assert_eq!(
        reg.for_path(Path::new("foo.h")).unwrap().manifest.id,
        "cpp-headers"
    );
    assert_eq!(reg.for_path(Path::new("foo.c")).unwrap().manifest.id, "c");

    // Replacing "c" itself cleans up old claims owned by "c" without clobbering "cpp-headers" on .h.
    reg.register_json(
        r#"{"schema_version":1,"id":"c","name":"ANSI C","extensions":["c99"]}"#,
        None,
    )
    .unwrap();
    assert_eq!(reg.for_path(Path::new("foo.c")), None);
    assert_eq!(
        reg.language_name_for_path(Some(Path::new("foo.c99"))),
        "ANSI C"
    );
    assert_eq!(
        reg.for_path(Path::new("foo.h")).unwrap().manifest.id,
        "cpp-headers"
    );

    // Directory discovery loads valid packs, resolves pack-relative assets, and skips bad packs.
    let tmp = unique_temp_dir("discovery");
    let good_dir = tmp.join("01-glsl");
    let bad_dir = tmp.join("02-broken");
    let big_dir = tmp.join("03-oversized");
    std::fs::create_dir_all(&good_dir).unwrap();
    std::fs::create_dir_all(&bad_dir).unwrap();
    std::fs::create_dir_all(&big_dir).unwrap();

    std::fs::write(
        good_dir.join("language.json"),
        r#"{"schema_version":1,"id":"glsl","name":"GLSL","extensions":["glsl","frag","vert"]}"#,
    )
    .unwrap();
    std::fs::write(
        bad_dir.join("language.json"),
        r#"{"schema_version":1,"id":"broken","name":"Broken","unknown_key":true}"#,
    )
    .unwrap();
    std::fs::write(
        big_dir.join("language.json"),
        " ".repeat(MAX_MANIFEST_BYTES as usize + 16),
    )
    .unwrap();

    assert!(matches!(
        load_manifest_file(&big_dir),
        Err(ManifestError::TooLarge { .. })
    ));

    let errors = reg.load_directory(&tmp);
    assert_eq!(errors.len(), 2);
    let glsl = reg.for_path(Path::new("shader.frag")).expect("glsl loaded");
    assert_eq!(glsl.manifest.name, "GLSL");
    assert_eq!(
        glsl.resolve_asset_path("queries/highlights.scm").unwrap(),
        Some(good_dir.join("queries/highlights.scm"))
    );
    assert!(glsl.resolve_asset_path("../outside.scm").is_err());

    let _ = std::fs::remove_dir_all(&tmp);
}
