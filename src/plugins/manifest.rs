//! Declarative, data-only language pack manifest schema (`F8.1`).
//!
//! A language pack describes a language purely as JSON data (`schema_version = 1`)
//! with zero in-process scripting (`R1`, `F8.3`, `F8.4`). Heavy assets referenced by
//! [`SyntaxConfig`] (Tree-sitter shared libraries and `.scm` queries) are stored as
//! pack-relative paths or built-in IDs and are **never** loaded during manifest parsing
//! (`R1.2.4`).

use serde::{Deserialize, Serialize};

/// Current supported language pack manifest schema version.
pub const CURRENT_SCHEMA_VERSION: u32 = 1;

/// Standard manifest filename inside a language pack directory (`languages/<id>/language.json`).
pub const MANIFEST_FILENAME: &str = "language.json";

fn default_true() -> bool {
    true
}

/// Top-level declarative language pack manifest (`languages/<id>/language.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LanguageManifest {
    /// Schema version (must equal [`CURRENT_SCHEMA_VERSION`]).
    pub schema_version: u32,
    /// Canonical lowercase ASCII identifier (e.g. `"rust"`, `"cpp"`, `"tsx"`).
    pub id: String,
    /// Human-readable display label shown in the status bar (e.g. `"Rust"`, `"C++"`).
    pub name: String,
    /// File extensions matched case-insensitively without a leading dot (e.g. `["rs"]`).
    #[serde(default)]
    pub extensions: Vec<String>,
    /// Exact filenames matched case-insensitively before extensions (e.g. `["Makefile"]`).
    #[serde(default)]
    pub filenames: Vec<String>,
    /// Line and block comment tokens used by comment toggling (`F2.5`).
    #[serde(default)]
    pub comments: CommentConfig,
    /// Matching bracket or quote pairs `[open, close]` (`F2.7`).
    #[serde(default)]
    pub brackets: Vec<[String; 2]>,
    /// Optional external formatter command template (`F6.1`).
    #[serde(default)]
    pub formatter: Option<FormatterCommand>,
    /// Optional external Language Server Protocol (LSP) server configuration (`F7`).
    #[serde(default)]
    pub lsp: Option<LspConfig>,
    /// Optional Tree-sitter grammar and query configuration (`F5`, loaded lazily on first open).
    #[serde(default)]
    pub syntax: Option<SyntaxConfig>,
}

/// Line and block comment tokens for a language (`F2.5`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommentConfig {
    /// Single-line comment prefix (e.g. `"//"`, `"#"`).
    #[serde(default)]
    pub line: Option<String>,
    /// Multi-line block comment delimiters `[open, close]` (e.g. `["/*", "*/"]`).
    #[serde(default)]
    pub block: Option<[String; 2]>,
}

/// External formatter command template (`F6.1`).
///
/// Arguments support `{file}` and `{edition}` placeholders expanded at format time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormatterCommand {
    /// Executable name on `PATH` or path to the formatter binary.
    pub program: String,
    /// Command-line arguments passed to `program`.
    #[serde(default)]
    pub args: Vec<String>,
    /// Whether buffer text is piped via `stdin` and read back from `stdout` (default `true`).
    #[serde(default = "default_true")]
    pub stdin: bool,
}

/// External Language Server Protocol command and workspace discovery metadata (`F7`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LspConfig {
    /// Executable name on `PATH` or path to the language server binary.
    pub program: String,
    /// Command-line arguments passed when starting the language server.
    #[serde(default)]
    pub args: Vec<String>,
    /// LSP `languageId` sent in `textDocument/didOpen` (defaults to manifest `id` when `None`).
    #[serde(default)]
    pub language_id: Option<String>,
    /// Workspace root marker filenames or directories (e.g. `["Cargo.toml"]`).
    #[serde(default)]
    pub root_markers: Vec<String>,
    /// Optional declarative JSON object sent as `initializationOptions` in LSP `initialize`.
    #[serde(default)]
    pub initialization_options: Option<serde_json::Value>,
}

impl LspConfig {
    /// Effective LSP `languageId`, falling back to `manifest_id` if not overridden.
    pub fn effective_language_id<'a>(&'a self, manifest_id: &'a str) -> &'a str {
        self.language_id.as_deref().unwrap_or(manifest_id)
    }
}

/// Declarative Tree-sitter grammar and query paths (`F5`, `R1.2.4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SyntaxConfig {
    /// Grammar origin (compiled-in built-in ID or pack-relative dynamic library).
    pub grammar: GrammarSource,
    /// Pack-relative path to the highlight query file (e.g. `"highlights.scm"`).
    pub highlights: String,
    /// Optional pack-relative path to the language-injection query file.
    #[serde(default)]
    pub injections: Option<String>,
    /// Optional pack-relative path to the local-scope query file.
    #[serde(default)]
    pub locals: Option<String>,
}

/// Reference to a Tree-sitter grammar without loading it into memory (`R1.2.4`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RawGrammarSource", into = "RawGrammarSource")]
pub enum GrammarSource {
    /// Built-in grammar compiled into the editor binary (`{ "builtin": "rust" }`).
    Builtin(String),
    /// External shared library inside a language pack folder
    /// (`{ "library": "grammar.dll", "symbol": "tree_sitter_rust" }`).
    Library { library: String, symbol: String },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawGrammarSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    builtin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    library: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    symbol: Option<String>,
}

impl TryFrom<RawGrammarSource> for GrammarSource {
    type Error = &'static str;

    fn try_from(raw: RawGrammarSource) -> Result<Self, Self::Error> {
        match (raw.builtin, raw.library, raw.symbol) {
            (Some(id), None, None) => Ok(GrammarSource::Builtin(id)),
            (None, Some(library), Some(symbol)) => Ok(GrammarSource::Library { library, symbol }),
            (Some(_), Some(_), _) | (Some(_), _, Some(_)) => {
                Err("syntax.grammar cannot combine 'builtin' with 'library' or 'symbol'")
            }
            (None, Some(_), None) | (None, None, Some(_)) => {
                Err("syntax.grammar external library requires both 'library' and 'symbol'")
            }
            (None, None, None) => {
                Err("syntax.grammar must specify either 'builtin' or 'library' + 'symbol'")
            }
        }
    }
}

impl From<GrammarSource> for RawGrammarSource {
    fn from(src: GrammarSource) -> Self {
        match src {
            GrammarSource::Builtin(id) => Self {
                builtin: Some(id),
                library: None,
                symbol: None,
            },
            GrammarSource::Library { library, symbol } => Self {
                builtin: None,
                library: Some(library),
                symbol: Some(symbol),
            },
        }
    }
}
