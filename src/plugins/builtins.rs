//! Embedded built-in language pack manifests (`languages/<id>/language.json`).
//!
//! Every built-in language is defined purely as JSON data using the exact same schema
//! and validator as external user language packs (`F8.1`).

use super::registry::LanguageRegistry;

/// Raw JSON sources for all built-in language packs, embedded at compile time.
pub const BUILTIN_MANIFESTS: &[(&str, &str)] = &[
    ("batch", include_str!("../../languages/batch/language.json")),
    ("c", include_str!("../../languages/c/language.json")),
    ("cmake", include_str!("../../languages/cmake/language.json")),
    ("cpp", include_str!("../../languages/cpp/language.json")),
    (
        "csharp",
        include_str!("../../languages/csharp/language.json"),
    ),
    ("css", include_str!("../../languages/css/language.json")),
    (
        "dockerfile",
        include_str!("../../languages/dockerfile/language.json"),
    ),
    ("go", include_str!("../../languages/go/language.json")),
    ("html", include_str!("../../languages/html/language.json")),
    ("ini", include_str!("../../languages/ini/language.json")),
    ("java", include_str!("../../languages/java/language.json")),
    (
        "javascript",
        include_str!("../../languages/javascript/language.json"),
    ),
    ("json", include_str!("../../languages/json/language.json")),
    (
        "kotlin",
        include_str!("../../languages/kotlin/language.json"),
    ),
    ("lua", include_str!("../../languages/lua/language.json")),
    (
        "makefile",
        include_str!("../../languages/makefile/language.json"),
    ),
    (
        "markdown",
        include_str!("../../languages/markdown/language.json"),
    ),
    (
        "powershell",
        include_str!("../../languages/powershell/language.json"),
    ),
    (
        "python",
        include_str!("../../languages/python/language.json"),
    ),
    ("rust", include_str!("../../languages/rust/language.json")),
    ("shell", include_str!("../../languages/shell/language.json")),
    ("sql", include_str!("../../languages/sql/language.json")),
    ("toml", include_str!("../../languages/toml/language.json")),
    ("tsx", include_str!("../../languages/tsx/language.json")),
    (
        "typescript",
        include_str!("../../languages/typescript/language.json"),
    ),
    ("xml", include_str!("../../languages/xml/language.json")),
    ("yaml", include_str!("../../languages/yaml/language.json")),
    ("zig", include_str!("../../languages/zig/language.json")),
];

/// Build a [`LanguageRegistry`] populated with all built-in language packs.
pub(super) fn load_builtin_registry() -> LanguageRegistry {
    let mut registry = LanguageRegistry::new();
    for &(_id, raw_json) in BUILTIN_MANIFESTS {
        // Validated by `tests/plugins_test.rs`; skip gracefully rather than panicking in production.
        let _ = registry.register_json(raw_json, None);
    }
    registry
}
