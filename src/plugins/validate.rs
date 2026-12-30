//! Validation, normalization, and bounded disk loading for language pack manifests (`F8.1`, `R1`).

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

use super::manifest::{
    CURRENT_SCHEMA_VERSION, CommentConfig, GrammarSource, LanguageManifest, LspConfig,
    MANIFEST_FILENAME, SyntaxConfig,
};

/// Hard size cap (64 KB) on any `language.json` file to prevent unbounded manifest allocations (`R1.2.8`).
pub const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
/// Maximum byte length of a canonical language `id`.
const MAX_ID_LEN: usize = 64;
/// Maximum character count of a human-readable language `name`.
const MAX_NAME_CHARS: usize = 64;

/// Actionable error produced when parsing or validating a language pack manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestError {
    /// Could not read the manifest file from disk.
    Io { path: PathBuf, message: String },
    /// Manifest exceeds [`MAX_MANIFEST_BYTES`].
    TooLarge { bytes: u64, max: u64 },
    /// JSON syntax error, type mismatch, or unknown field (`deny_unknown_fields`).
    Json(String),
    /// Manifest declares an unsupported `schema_version`.
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    /// Semantic validation failed on a specific field.
    InvalidField {
        field: &'static str,
        message: String,
    },
}

impl fmt::Display for ManifestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ManifestError::Io { path, message } => {
                write!(f, "failed to read '{}': {message}", path.display())
            }
            ManifestError::TooLarge { bytes, max } => {
                write!(f, "manifest size ({bytes} B) exceeds {max} B limit")
            }
            ManifestError::Json(msg) => write!(f, "invalid manifest JSON: {msg}"),
            ManifestError::UnsupportedSchemaVersion { found, supported } => write!(
                f,
                "unsupported schema_version {found} (supported: {supported})"
            ),
            ManifestError::InvalidField { field, message } => {
                write!(f, "invalid '{field}': {message}")
            }
        }
    }
}

impl std::error::Error for ManifestError {}

/// Parse, validate, and normalize a [`LanguageManifest`] from a JSON string.
pub fn parse_manifest_str(raw_json: &str) -> Result<LanguageManifest, ManifestError> {
    if raw_json.len() as u64 > MAX_MANIFEST_BYTES {
        return Err(ManifestError::TooLarge {
            bytes: raw_json.len() as u64,
            max: MAX_MANIFEST_BYTES,
        });
    }
    let mut manifest: LanguageManifest =
        serde_json::from_str(raw_json).map_err(|e| ManifestError::Json(e.to_string()))?;
    validate_and_normalize(&mut manifest)?;
    Ok(manifest)
}

/// Read, parse, and validate `<pack_dir>/language.json` (or an explicit manifest file path).
///
/// Checks [`MAX_MANIFEST_BYTES`] via filesystem metadata before allocating a buffer (`R1`).
pub fn load_manifest_file(path: &Path) -> Result<LanguageManifest, ManifestError> {
    let manifest_path = if path.is_dir() {
        path.join(MANIFEST_FILENAME)
    } else {
        path.to_path_buf()
    };
    let meta = std::fs::metadata(&manifest_path).map_err(|e| ManifestError::Io {
        path: manifest_path.clone(),
        message: e.to_string(),
    })?;
    if meta.len() > MAX_MANIFEST_BYTES {
        return Err(ManifestError::TooLarge {
            bytes: meta.len(),
            max: MAX_MANIFEST_BYTES,
        });
    }
    let raw = std::fs::read_to_string(&manifest_path).map_err(|e| ManifestError::Io {
        path: manifest_path,
        message: e.to_string(),
    })?;
    parse_manifest_str(&raw)
}

/// Validate semantic invariants on `manifest` and normalize extensions to lowercase.
pub fn validate_and_normalize(manifest: &mut LanguageManifest) -> Result<(), ManifestError> {
    if manifest.schema_version != CURRENT_SCHEMA_VERSION {
        return Err(ManifestError::UnsupportedSchemaVersion {
            found: manifest.schema_version,
            supported: CURRENT_SCHEMA_VERSION,
        });
    }
    if !is_valid_id(&manifest.id) {
        return Err(invalid(
            "id",
            format!(
                "'{}' must be 1..={MAX_ID_LEN} chars of lowercase ASCII [a-z0-9_-], starting with [a-z0-9]",
                manifest.id
            ),
        ));
    }

    let trimmed_name = manifest.name.trim();
    if trimmed_name.is_empty() || trimmed_name.chars().count() > MAX_NAME_CHARS {
        return Err(invalid(
            "name",
            format!("display name must be 1..={MAX_NAME_CHARS} non-whitespace characters"),
        ));
    }
    if trimmed_name.len() != manifest.name.len() {
        manifest.name = trimmed_name.to_owned();
    }

    validate_extensions(&mut manifest.extensions)?;
    validate_filenames(&manifest.filenames)?;
    validate_comments(&manifest.comments)?;
    validate_brackets(&manifest.brackets)?;

    if let Some(fmt) = &manifest.formatter
        && fmt.program.trim().is_empty()
    {
        return Err(invalid("formatter.program", "program must not be empty"));
    }
    if let Some(lsp) = &manifest.lsp {
        validate_lsp(lsp)?;
    }
    if let Some(syntax) = &manifest.syntax {
        validate_syntax(syntax)?;
    }
    Ok(())
}

fn validate_extensions(extensions: &mut [String]) -> Result<(), ManifestError> {
    let mut seen = HashSet::with_capacity(extensions.len());
    for ext in extensions.iter_mut() {
        let bad = ext.is_empty()
            || ext.starts_with('.')
            || ext.contains(['/', '\\', ':'])
            || ext.chars().any(char::is_whitespace);
        if bad {
            return Err(invalid("extensions", format!("invalid extension '{ext}'")));
        }
        ext.make_ascii_lowercase();
        if !seen.insert(ext.clone()) {
            return Err(invalid(
                "extensions",
                format!("duplicate extension '{ext}'"),
            ));
        }
    }
    Ok(())
}

fn validate_filenames(filenames: &[String]) -> Result<(), ManifestError> {
    let mut seen = HashSet::with_capacity(filenames.len());
    for name in filenames {
        if !is_single_filename(name) {
            return Err(invalid("filenames", format!("invalid filename '{name}'")));
        }
        if !seen.insert(name.to_ascii_lowercase()) {
            return Err(invalid("filenames", format!("duplicate filename '{name}'")));
        }
    }
    Ok(())
}

fn validate_comments(comments: &CommentConfig) -> Result<(), ManifestError> {
    if comments.line.as_ref().is_some_and(|s| s.trim().is_empty()) {
        return Err(invalid("comments.line", "token must not be empty"));
    }
    if let Some([open, close]) = &comments.block
        && (open.trim().is_empty() || close.trim().is_empty())
    {
        return Err(invalid("comments.block", "tokens must not be empty"));
    }
    Ok(())
}

fn validate_brackets(brackets: &[[String; 2]]) -> Result<(), ManifestError> {
    if brackets.iter().any(|[o, c]| o.is_empty() || c.is_empty()) {
        return Err(invalid("brackets", "tokens must not be empty"));
    }
    Ok(())
}

fn validate_lsp(lsp: &LspConfig) -> Result<(), ManifestError> {
    if lsp.program.trim().is_empty() {
        return Err(invalid("lsp.program", "program must not be empty"));
    }
    if let Some(lang_id) = &lsp.language_id
        && lang_id.trim().is_empty()
    {
        return Err(invalid("lsp.language_id", "language_id must not be empty"));
    }
    for marker in &lsp.root_markers {
        validate_pack_relative_path(marker, "lsp.root_markers")?;
    }
    if let Some(opts) = &lsp.initialization_options
        && !opts.is_object()
    {
        return Err(invalid(
            "lsp.initialization_options",
            "initialization_options must be a JSON object or null",
        ));
    }
    Ok(())
}

fn validate_syntax(syntax: &SyntaxConfig) -> Result<(), ManifestError> {
    match &syntax.grammar {
        GrammarSource::Builtin(id) => {
            if !is_valid_id(id) {
                return Err(invalid(
                    "syntax.grammar.builtin",
                    format!("'{id}' is not a valid built-in grammar id"),
                ));
            }
        }
        GrammarSource::Library { library, symbol } => {
            validate_pack_relative_path(library, "syntax.grammar.library")?;
            if !is_valid_c_symbol(symbol) {
                return Err(invalid(
                    "syntax.grammar.symbol",
                    format!("'{symbol}' must be a valid C identifier (e.g. 'tree_sitter_rust')"),
                ));
            }
        }
    }
    validate_pack_relative_path(&syntax.highlights, "syntax.highlights")?;
    if let Some(inj) = &syntax.injections {
        validate_pack_relative_path(inj, "syntax.injections")?;
    }
    if let Some(loc) = &syntax.locals {
        validate_pack_relative_path(loc, "syntax.locals")?;
    }
    Ok(())
}

/// Ensure `rel` is a safe, non-empty relative path contained strictly inside a pack folder.
pub fn validate_pack_relative_path(rel: &str, field: &'static str) -> Result<(), ManifestError> {
    if rel.trim().is_empty() {
        return Err(invalid(field, "path must not be empty"));
    }
    if rel.starts_with(['/', '\\']) || rel.contains(':') || Path::new(rel).is_absolute() {
        return Err(invalid(
            field,
            format!("'{rel}' must be a pack-relative path, not an absolute or drive path"),
        ));
    }
    for seg in rel.split(['/', '\\']) {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(invalid(
                field,
                format!("'{rel}' must not contain empty, '.', or '..' path segments"),
            ));
        }
    }
    Ok(())
}

fn is_valid_id(s: &str) -> bool {
    let mut bytes = s.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    s.len() <= MAX_ID_LEN
        && (first.is_ascii_lowercase() || first.is_ascii_digit())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn is_valid_c_symbol(s: &str) -> bool {
    let mut bytes = s.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    s.len() <= 128
        && (first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn is_single_filename(s: &str) -> bool {
    !s.trim().is_empty() && s != "." && s != ".." && !s.contains(['/', '\\', ':'])
}

fn invalid(field: &'static str, message: impl Into<String>) -> ManifestError {
    ManifestError::InvalidField {
        field,
        message: message.into(),
    }
}
