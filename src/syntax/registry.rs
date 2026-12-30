//! Lazy external Tree-sitter `grammar.dll` and `highlights.scm` loader (`F5.3`, `F8.2`, `F8.5`, `R1.2.4`, `R1.2.8`).
//!
//! Zero grammars are compiled into `lite-editor.exe` and zero DLLs or `.scm` files are
//! loaded at startup. Each language pack's `grammar.dll` and `highlights.scm` are loaded
//! strictly on first open of a matching file, bounded by [`MAX_LOADED_GRAMMARS`] (LRU)
//! and unloaded via `FreeLibrary` when tabs close or entries are evicted.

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
/// Maximum number of `grammar.dll` libraries kept loaded simultaneously (`R1.2.8`, `F8.5`).
pub const MAX_LOADED_GRAMMARS: usize = 8;
/// Maximum cached negative lookups for missing/invalid on-disk packs (`R1.2.8`).
pub const MAX_UNAVAILABLE_PACKS: usize = 64;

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

#[derive(Debug)]
struct CachedGrammar {
    pack_dir: PathBuf,
    compiled: Arc<CompiledSyntax>,
    last_used: u64,
}

/// Bounded lazy LRU cache of dynamically loaded Tree-sitter language packs (`0` loaded at startup).
///
/// Capped at `max_loaded` ([`MAX_LOADED_GRAMMARS`] by default) loaded DLLs and
/// [`MAX_UNAVAILABLE_PACKS`] negative-lookup entries (`R1.2.8`, `F8.5`).
#[derive(Debug)]
pub struct SyntaxRegistry {
    loaded: HashMap<String, CachedGrammar>,
    unavailable: HashSet<(String, PathBuf)>,
    max_loaded: usize,
    clock: u64,
}

impl Default for SyntaxRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SyntaxRegistry {
    /// Create an empty registry with zero `grammar.dll` libraries loaded (`R1.2.4`).
    pub fn new() -> Self {
        Self::with_max_loaded(MAX_LOADED_GRAMMARS)
    }

    /// Create an empty registry with a custom upper bound (`>= 1`) on loaded `grammar.dll`s.
    pub fn with_max_loaded(max_loaded: usize) -> Self {
        Self {
            loaded: HashMap::new(),
            unavailable: HashSet::new(),
            max_loaded: max_loaded.max(1),
            clock: 0,
        }
    }

    /// Maximum number of `grammar.dll` libraries retained simultaneously.
    pub fn max_loaded(&self) -> usize {
        self.max_loaded
    }

    /// Number of grammar DLLs currently loaded and compiled in memory.
    pub fn loaded_count(&self) -> usize {
        self.loaded.len()
    }

    /// Number of cached negative lookups for missing or invalid packs.
    pub fn unavailable_count(&self) -> usize {
        self.unavailable.len()
    }

    /// Whether `id` is currently loaded in memory.
    pub fn is_loaded(&self, id: &str) -> bool {
        self.loaded.contains_key(id)
    }

    /// Unload a cached grammar by `id` (calling `FreeLibrary` once any active `Tree` drops).
    pub fn unload(&mut self, id: &str) -> bool {
        self.loaded.remove(id).is_some()
    }

    /// Unload every cached grammar for which `keep(language_id)` returns `false`,
    /// returning how many entries were evicted (`F8.5`).
    pub fn retain(&mut self, mut keep: impl FnMut(&str) -> bool) -> usize {
        let before = self.loaded.len();
        self.loaded.retain(|id, _| keep(id));
        before.saturating_sub(self.loaded.len())
    }

    /// Load `pack`'s `grammar.dll` and `highlights.scm` lazily on first use, or return cached.
    ///
    /// Returns `None` without repeated disk I/O if `pack` has no `syntax` config, no on-disk
    /// directory, or its `grammar.dll` is not installed yet.
    pub fn get_or_load(&mut self, pack: &LanguagePack) -> Option<Arc<CompiledSyntax>> {
        let _syntax = pack.manifest.syntax.as_ref()?;
        let pack_dir = pack.pack_dir.as_ref()?;
        let id = &pack.manifest.id;

        if let Some(entry) = self.loaded.get_mut(id)
            && &entry.pack_dir == pack_dir
        {
            self.clock = self.clock.wrapping_add(1);
            entry.last_used = self.clock;
            return Some(Arc::clone(&entry.compiled));
        }

        let miss_key = (id.clone(), pack_dir.clone());
        if self.unavailable.contains(&miss_key) {
            return None;
        }

        match load_pack_syntax(pack) {
            Ok(compiled) => {
                // If replacing an outdated `pack_dir` for the same `id`, remove it first.
                self.loaded.remove(id);
                while self.loaded.len() >= self.max_loaded {
                    let Some(victim_id) = self
                        .loaded
                        .iter()
                        .min_by_key(|(_, e)| e.last_used)
                        .map(|(k, _)| k.clone())
                    else {
                        break;
                    };
                    self.loaded.remove(&victim_id);
                }
                self.clock = self.clock.wrapping_add(1);
                let arc = Arc::new(compiled);
                self.loaded.insert(
                    id.clone(),
                    CachedGrammar {
                        pack_dir: pack_dir.clone(),
                        compiled: Arc::clone(&arc),
                        last_used: self.clock,
                    },
                );
                Some(arc)
            }
            Err(_) => {
                if self.unavailable.len() >= MAX_UNAVAILABLE_PACKS
                    && let Some(victim) = self.unavailable.iter().next().cloned()
                {
                    self.unavailable.remove(&victim);
                }
                self.unavailable.insert(miss_key);
                None
            }
        }
    }
}
