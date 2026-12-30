//! Lazy external Tree-sitter `grammar.dll` and `highlights.scm` loader (`F5.3`, `F8.2`, `R1.2.4`).
//!
//! Zero grammars are compiled into `lite-editor.exe` and zero DLLs or `.scm` files are
//! loaded at startup. Each language pack's `grammar.dll` and `highlights.scm` are loaded
//! strictly on first open of a matching file, with `FreeLibrary` called automatically
//! when a [`CompiledSyntax`] is unloaded and dropped.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use tree_sitter::{Language, Query};

use super::theme::SyntaxToken;
use crate::platform::dynlib::{GrammarLibrary, load_tree_sitter_grammar};
use crate::plugins::LanguagePack;

/// Hard size cap (256 KB) on any `.scm` query file to bound heap allocations (`R1.2.8`).
pub const MAX_QUERY_BYTES: u64 = 256 * 1024;

/// Compiled Tree-sitter grammar, highlight query, O(1) capture table, and RAII DLL guard.
///
/// Field declaration order is load-bearing for memory safety: Rust drops struct fields
/// top-to-bottom, so `query` and `language` are always destroyed **before** `_library`
/// unmaps `grammar.dll` via `FreeLibrary`.
pub struct CompiledSyntax {
    pub id: String,
    pub query: Query,
    pub language: Language,
    pub capture_tokens: Vec<Option<SyntaxToken>>,
    _library: Option<Arc<GrammarLibrary>>,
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
    /// Compile a [`Language`] and `.scm` highlight query with an optional owning [`GrammarLibrary`].
    pub fn compile(
        id: &str,
        language: Language,
        highlights_scm: &str,
        library: Option<Arc<GrammarLibrary>>,
    ) -> Result<Self, String> {
        let query = Query::new(&language, highlights_scm)
            .map_err(|e| format!("invalid highlights.scm for '{id}': {e}"))?;
        let capture_tokens = query
            .capture_names()
            .iter()
            .map(|name| SyntaxToken::from_capture_name(name))
            .collect();
        Ok(Self {
            id: id.to_owned(),
            query,
            language,
            capture_tokens,
            _library: library,
        })
    }
}

/// Load and compile `grammar.dll` + `highlights.scm` from an on-disk [`LanguagePack`].
pub fn load_pack_syntax(pack: &LanguagePack) -> Result<CompiledSyntax, String> {
    let syntax = pack
        .manifest
        .syntax
        .as_ref()
        .ok_or_else(|| format!("pack '{}' declares no syntax block", pack.manifest.id))?;
    let dll_path = pack
        .resolve_asset_path(&syntax.grammar.library)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("pack '{}' has no on-disk directory", pack.manifest.id))?;
    let scm_path = pack
        .resolve_asset_path(&syntax.highlights)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("pack '{}' has no on-disk directory", pack.manifest.id))?;

    let scm_meta = std::fs::metadata(&scm_path)
        .map_err(|e| format!("failed to stat '{}': {e}", scm_path.display()))?;
    if scm_meta.len() > MAX_QUERY_BYTES {
        return Err(format!(
            "query '{}' ({} B) exceeds {} B limit",
            scm_path.display(),
            scm_meta.len(),
            MAX_QUERY_BYTES
        ));
    }
    let scm_source = std::fs::read_to_string(&scm_path)
        .map_err(|e| format!("failed to read '{}': {e}", scm_path.display()))?;
    let loaded = load_tree_sitter_grammar(&dll_path, &syntax.grammar.symbol)?;
    CompiledSyntax::compile(
        &pack.manifest.id,
        loaded.language,
        &scm_source,
        Some(loaded.library),
    )
}

/// Bounded lazy cache of dynamically loaded Tree-sitter language packs (starts empty at `0`).
///
/// Bounded by the finite set of registered language pack IDs (`R1.2.8`, `F5.5` ≤ 3 MB/grammar).
#[derive(Debug, Default)]
pub struct SyntaxRegistry {
    loaded: HashMap<String, (PathBuf, Arc<CompiledSyntax>)>,
    unavailable: HashSet<(String, PathBuf)>,
}

impl SyntaxRegistry {
    /// Create an empty registry with zero `grammar.dll` libraries loaded (`R1.2.4`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of grammar DLLs currently loaded and compiled in memory.
    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }

    /// Whether `id` is currently loaded in memory.
    pub fn is_loaded(&self, id: &str) -> bool {
        self.loaded.contains_key(id)
    }

    /// Unload a cached grammar by `id` (calling `FreeLibrary` once any active `Tree` drops).
    pub fn unload(&mut self, id: &str) -> bool {
        self.loaded.remove(id).is_some()
    }

    /// Load `pack`'s `grammar.dll` and `highlights.scm` lazily on first use, or return cached.
    ///
    /// Returns `None` without repeated disk I/O if `pack` has no `syntax` config, no on-disk
    /// directory, or its `grammar.dll` is not installed yet.
    pub fn get_or_load(&mut self, pack: &LanguagePack) -> Option<Arc<CompiledSyntax>> {
        let _syntax = pack.manifest.syntax.as_ref()?;
        let pack_dir = pack.pack_dir.as_ref()?;
        let id = &pack.manifest.id;

        if let Some((cached_dir, compiled)) = self.loaded.get(id)
            && cached_dir == pack_dir
        {
            return Some(Arc::clone(compiled));
        }

        let miss_key = (id.clone(), pack_dir.clone());
        if self.unavailable.contains(&miss_key) {
            return None;
        }

        match load_pack_syntax(pack) {
            Ok(compiled) => {
                let arc = Arc::new(compiled);
                self.loaded
                    .insert(id.clone(), (pack_dir.clone(), Arc::clone(&arc)));
                Some(arc)
            }
            Err(_) => {
                self.unavailable.insert(miss_key);
                None
            }
        }
    }
}
