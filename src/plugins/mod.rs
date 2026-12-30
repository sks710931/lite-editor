//! Declarative, data-only language packs (`F8.1`).
//!
//! Defines the manifest schema, strict validator (`64 KB` cap, `deny_unknown_fields`,
//! path-traversal rejection), and [`LanguageRegistry`] used across status-bar language
//! identification, external formatting, comment toggling, Tree-sitter highlighting, and LSP.

pub mod builtins;
pub mod manifest;
pub mod registry;
pub mod validate;

pub use manifest::{
    CURRENT_SCHEMA_VERSION, CommentConfig, FormatterCommand, GrammarSource, LanguageManifest,
    LspConfig, MANIFEST_FILENAME, SyntaxConfig,
};
pub use registry::{LanguagePack, LanguageRegistry, MAX_LANGUAGE_PACKS, PLAIN_TEXT_LABEL};
pub use validate::{
    MAX_MANIFEST_BYTES, ManifestError, load_manifest_file, parse_manifest_str,
    validate_and_normalize, validate_pack_relative_path,
};
