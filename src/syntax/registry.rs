//! Lazy Tree-sitter grammar and highlight-query loader (`F5.3`, `F5.5`, `R1.2.4`).
//!
//! Zero grammars or queries are compiled at startup. Each built-in grammar and its
//! declarative `languages/<id>/highlights.scm` query is compiled strictly on first open
//! of a matching file and cached for subsequent tabs of that language.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use tree_sitter::{Language, Query};

use super::theme::SyntaxToken;

const RUST_HIGHLIGHTS: &str = include_str!("../../languages/rust/highlights.scm");
const JSON_HIGHLIGHTS: &str = include_str!("../../languages/json/highlights.scm");
const TOML_HIGHLIGHTS: &str = include_str!("../../languages/toml/highlights.scm");

/// Compiled Tree-sitter language grammar, highlight query, and O(1) capture-index lookup table.
pub struct CompiledSyntax {
    pub id: String,
    pub language: Language,
    pub query: Query,
    pub capture_tokens: Vec<Option<SyntaxToken>>,
}

impl fmt::Debug for CompiledSyntax {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CompiledSyntax")
            .field("id", &self.id)
            .field("captures", &self.capture_tokens.len())
            .finish()
    }
}

impl CompiledSyntax {
    /// Compile a [`Language`] and `.scm` highlight query into a reusable [`CompiledSyntax`].
    pub fn compile(id: &str, language: Language, highlights_scm: &str) -> Result<Self, String> {
        let query = Query::new(&language, highlights_scm)
            .map_err(|e| format!("invalid highlights.scm for '{id}': {e}"))?;
        let capture_tokens = query
            .capture_names()
            .iter()
            .map(|name| SyntaxToken::from_capture_name(name))
            .collect();
        Ok(Self {
            id: id.to_owned(),
            language,
            query,
            capture_tokens,
        })
    }
}

/// Bounded lazy cache of compiled Tree-sitter grammars (starts empty at `0` loaded grammars).
///
/// Bounded by the finite set of registered language IDs (`R1.2.8`, `F5.5` ≤ 3 MB/grammar).
#[derive(Debug, Default)]
pub struct SyntaxRegistry {
    loaded: HashMap<String, Arc<CompiledSyntax>>,
}

impl SyntaxRegistry {
    /// Create an empty registry with zero grammars loaded (`R1.2.4`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of grammars currently compiled in memory.
    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }

    /// Whether `id` has already been compiled and cached.
    pub fn is_loaded(&self, id: &str) -> bool {
        self.loaded.contains_key(id)
    }

    /// Whether a built-in grammar ID is compiled into this binary.
    pub fn has_builtin(id: &str) -> bool {
        builtin_spec(id).is_some()
    }

    /// Return the compiled grammar for `builtin_id`, compiling it lazily on first use.
    ///
    /// Returns `None` if `builtin_id` is not bundled in this build (e.g. deferred to `#26`).
    pub fn get_or_load_builtin(&mut self, builtin_id: &str) -> Option<Arc<CompiledSyntax>> {
        if let Some(existing) = self.loaded.get(builtin_id) {
            return Some(Arc::clone(existing));
        }
        let (language, scm) = builtin_spec(builtin_id)?;
        let compiled = Arc::new(CompiledSyntax::compile(builtin_id, language, scm).ok()?);
        self.loaded
            .insert(builtin_id.to_owned(), Arc::clone(&compiled));
        Some(compiled)
    }
}

fn builtin_spec(id: &str) -> Option<(Language, &'static str)> {
    match id {
        "rust" => Some((tree_sitter_rust::LANGUAGE.into(), RUST_HIGHLIGHTS)),
        "json" => Some((tree_sitter_json::LANGUAGE.into(), JSON_HIGHLIGHTS)),
        "toml" => Some((tree_sitter_toml_ng::LANGUAGE.into(), TOML_HIGHLIGHTS)),
        _ => None,
    }
}
