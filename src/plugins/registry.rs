//! Language pack registry with O(1) extension/filename lookup and deterministic overrides (`F8.1`).

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use super::manifest::LanguageManifest;
use super::validate::{
    ManifestError, load_manifest_file, parse_manifest_str, validate_pack_relative_path,
};

/// Fallback status-bar display label when no language pack matches a file.
pub const PLAIN_TEXT_LABEL: &str = "Plain Text";
/// Hard cap on the number of registered language pack manifests (`R1.2.8`).
pub const MAX_LANGUAGE_PACKS: usize = 256;

/// Registered language pack metadata plus its optional on-disk directory (`F8.1`, `F8.2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanguagePack {
    pub manifest: LanguageManifest,
    /// Root folder for external disk packs (`None` for embedded built-in packs).
    pub pack_dir: Option<PathBuf>,
}

impl LanguagePack {
    /// Resolve a pack-relative asset path (such as `highlights.scm` or `grammar.dll`)
    /// against `pack_dir`, re-verifying relative path safety.
    pub fn resolve_asset_path(
        &self,
        relative_path: &str,
    ) -> Result<Option<PathBuf>, ManifestError> {
        validate_pack_relative_path(relative_path, "asset_path")?;
        Ok(self.pack_dir.as_ref().map(|dir| dir.join(relative_path)))
    }
}

/// In-memory index of declarative language packs.
///
/// Stores only lightweight manifest metadata (~15 KB total for all built-in packs);
/// Tree-sitter grammars and query files are never loaded here (`R1.2.4`).
#[derive(Debug, Clone, Default)]
pub struct LanguageRegistry {
    packs: BTreeMap<String, LanguagePack>,
    by_name: HashMap<String, String>,
    by_filename: HashMap<String, String>,
    by_extension: HashMap<String, String>,
}

impl LanguageRegistry {
    /// Create an empty registry with no language packs registered.
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a registry seeded with embedded fallback language metadata (`pack_dir = None`).
    pub fn builtins() -> Self {
        super::builtins::load_builtin_registry()
    }

    /// Discover language packs using Model B's layered override order (`F8.2`, `R1.2.4`):
    /// 1. Embedded fallback metadata (so bare `lite-editor.exe` still resolves extensions/formatters)
    /// 2. Bundled portable `languages/` folder (`<exe_dir>\languages\` or workspace `./languages`)
    /// 3. User drop-in packs in `%APPDATA%\LiteEditor\languages\` (highest precedence)
    ///
    /// Reads only lightweight `language.json` manifests; `grammar.dll` and `.scm` files stay unloaded.
    pub fn discover() -> Self {
        let mut reg = Self::builtins();
        let portable = Self::portable_languages_dir();
        if let Some(ref dir) = portable {
            let _ = reg.load_directory(dir);
        }
        if let Some(user_dir) = Self::user_languages_dir()
            && portable.as_deref() != Some(user_dir.as_path())
        {
            let _ = reg.load_directory(&user_dir);
        }
        reg
    }

    /// Bundled `languages/` directory next to `lite-editor.exe` (or `./languages` in dev/test runs).
    pub fn portable_languages_dir() -> Option<PathBuf> {
        if let Ok(exe) = std::env::current_exe()
            && let Some(exe_dir) = exe.parent()
        {
            let candidate = exe_dir.join("languages");
            if candidate.is_dir() {
                return Some(candidate);
            }
        }
        let cwd_candidate = PathBuf::from("languages");
        cwd_candidate.is_dir().then_some(cwd_candidate)
    }

    /// User drop-in language pack directory (`%APPDATA%\LiteEditor\languages\`, `F8.2`).
    pub fn user_languages_dir() -> Option<PathBuf> {
        std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("LiteEditor").join("languages"))
    }

    /// Number of registered language packs.
    pub fn len(&self) -> usize {
        self.packs.len()
    }

    /// Whether no language packs are registered.
    pub fn is_empty(&self) -> bool {
        self.packs.is_empty()
    }

    /// Iterate over all registered language packs in canonical `id` order.
    pub fn iter(&self) -> impl Iterator<Item = &LanguagePack> {
        self.packs.values()
    }

    /// Look up a language pack by its canonical `id` (case-insensitive ASCII).
    pub fn get(&self, id: &str) -> Option<&LanguagePack> {
        with_lowercase_key(id.trim(), |key| self.packs.get(key))
    }

    /// Look up a language pack by either canonical `id` (`"cpp"`) or display `name` (`"C++"`).
    pub fn find_by_id_or_name(&self, key: &str) -> Option<&LanguagePack> {
        with_lowercase_key(key.trim(), |lowered| {
            if let Some(pack) = self.packs.get(lowered) {
                return Some(pack);
            }
            let id = self.by_name.get(lowered)?;
            self.packs.get(id)
        })
    }

    /// Resolve the matching language pack for `path` (zero heap allocations for typical ASCII paths).
    ///
    /// Exact `filenames` (e.g. `CMakeLists.txt`, `Makefile`) take precedence over `extensions`.
    pub fn for_path(&self, path: &Path) -> Option<&LanguagePack> {
        let file_name = path.file_name()?.to_string_lossy();
        if let Some(pack) = with_lowercase_key(&file_name, |name_key| {
            self.by_filename
                .get(name_key)
                .and_then(|id| self.packs.get(id))
        }) {
            return Some(pack);
        }
        let ext = path.extension()?.to_string_lossy();
        with_lowercase_key(&ext, |ext_key| {
            self.by_extension
                .get(ext_key)
                .and_then(|id| self.packs.get(id))
        })
    }

    /// Display name for `path`, falling back to [`PLAIN_TEXT_LABEL`] (`"Plain Text"`).
    pub fn language_name_for_path(&self, path: Option<&Path>) -> &str {
        path.and_then(|p| self.for_path(p))
            .map(|p| p.manifest.name.as_str())
            .unwrap_or(PLAIN_TEXT_LABEL)
    }

    /// Register a pre-validated [`LanguageManifest`], replacing any existing pack with the same `id`.
    ///
    /// When replacing an existing `id`, its previous filename, extension, and display-name claims
    /// are cleaned up first. If two different `id`s claim the same extension or filename, the
    /// later-registered pack wins.
    pub fn register(&mut self, manifest: LanguageManifest, pack_dir: Option<PathBuf>) -> String {
        let id = manifest.id.clone();
        if let Some(old) = self.packs.remove(&id) {
            self.release_claims(&id, &old.manifest);
        }

        let name_key = lowercase_key(&manifest.name);
        self.by_name.insert(name_key, id.clone());
        for filename in &manifest.filenames {
            self.by_filename.insert(lowercase_key(filename), id.clone());
        }
        for ext in &manifest.extensions {
            self.by_extension.insert(lowercase_key(ext), id.clone());
        }

        self.packs
            .insert(id.clone(), LanguagePack { manifest, pack_dir });
        id
    }

    /// Parse, validate, and register a manifest from raw JSON text.
    pub fn register_json(
        &mut self,
        raw_json: &str,
        pack_dir: Option<PathBuf>,
    ) -> Result<String, ManifestError> {
        let manifest = parse_manifest_str(raw_json)?;
        Ok(self.register(manifest, pack_dir))
    }

    /// Load, validate, and register a pack folder containing `language.json`.
    pub fn register_dir(&mut self, pack_dir: &Path) -> Result<String, ManifestError> {
        let manifest = load_manifest_file(pack_dir)?;
        let dir = if pack_dir.is_dir() {
            pack_dir.to_path_buf()
        } else {
            pack_dir
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf()
        };
        Ok(self.register(manifest, Some(dir)))
    }

    /// Discover and register all valid `<root_dir>/<pack>/language.json` packs in sorted order.
    ///
    /// Invalid packs are skipped without aborting discovery; their paths and actionable
    /// errors are returned to the caller.
    pub fn load_directory(&mut self, root_dir: &Path) -> Vec<(PathBuf, ManifestError)> {
        let Ok(entries) = std::fs::read_dir(root_dir) else {
            return Vec::new();
        };
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();

        let mut errors = Vec::new();
        for dir in dirs {
            let manifest = match load_manifest_file(&dir) {
                Ok(m) => m,
                Err(err) => {
                    errors.push((dir, err));
                    continue;
                }
            };
            if self.packs.len() >= MAX_LANGUAGE_PACKS && !self.packs.contains_key(&manifest.id) {
                errors.push((
                    dir,
                    ManifestError::InvalidField {
                        field: "id",
                        message: format!(
                            "language pack limit ({MAX_LANGUAGE_PACKS}) reached; skipped '{}'",
                            manifest.id
                        ),
                    },
                ));
                continue;
            }
            self.register(manifest, Some(dir));
        }
        errors
    }

    fn release_claims(&mut self, id: &str, old: &LanguageManifest) {
        let old_name = lowercase_key(&old.name);
        if self.by_name.get(&old_name).is_some_and(|owner| owner == id) {
            self.by_name.remove(&old_name);
        }
        for filename in &old.filenames {
            let key = lowercase_key(filename);
            if self.by_filename.get(&key).is_some_and(|owner| owner == id) {
                self.by_filename.remove(&key);
            }
        }
        for ext in &old.extensions {
            let key = lowercase_key(ext);
            if self.by_extension.get(&key).is_some_and(|owner| owner == id) {
                self.by_extension.remove(&key);
            }
        }
    }
}

fn lowercase_key(s: &str) -> String {
    if s.is_ascii() {
        s.to_ascii_lowercase()
    } else {
        s.to_lowercase()
    }
}

fn with_lowercase_key<R>(s: &str, f: impl FnOnce(&str) -> R) -> R {
    if s.is_ascii() && s.len() <= 64 {
        let mut buf = [0u8; 64];
        for (dst, src) in buf[..s.len()].iter_mut().zip(s.bytes()) {
            *dst = src.to_ascii_lowercase();
        }
        if let Ok(lowered) = std::str::from_utf8(&buf[..s.len()]) {
            return f(lowered);
        }
    }
    let owned = lowercase_key(s);
    f(&owned)
}
