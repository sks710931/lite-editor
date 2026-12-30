//! Pure external-formatter resolution from language packs & user overrides,
//! argument placeholder expansion, Cargo edition detection, cursor clamping,
//! and stderr summarization (`F6.1`, `F6.2`, `F8.1`).

use std::collections::BTreeMap;
use std::path::Path;

use crate::config::FormatterConfig;
use crate::plugins::{LanguagePack, LanguageRegistry};

/// Maximum document size eligible for stdin/stdout piping to an external formatter (`R1`).
pub const MAX_FORMAT_BYTES: usize = 10 * 1024 * 1024;
/// Maximum number of parent directories searched when detecting a Rust crate's `Cargo.toml`.
const MAX_EDITION_SEARCH_DEPTH: usize = 16;
/// Maximum display length (in Unicode scalar values) for status-bar stderr summaries.
const MAX_STDERR_SUMMARY_CHARS: usize = 120;

/// Resolved external formatter command ready to execute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatterSpec {
    pub program: String,
    pub args: Vec<String>,
}

/// Normalize a language identifier or display label (e.g. `"Rust"`, `"C++"`) to lowercase.
pub fn language_key(language_label: &str) -> String {
    language_label.trim().to_ascii_lowercase()
}

/// Default stdin formatter command template declared in `registry` for `id_or_name`.
pub fn default_formatter(registry: &LanguageRegistry, id_or_name: &str) -> Option<FormatterSpec> {
    let pack = registry.find_by_id_or_name(id_or_name)?;
    pack_default_formatter(pack)
}

fn pack_default_formatter(pack: &LanguagePack) -> Option<FormatterSpec> {
    let fmt = pack.manifest.formatter.as_ref()?;
    if !fmt.stdin {
        return None;
    }
    Some(FormatterSpec {
        program: fmt.program.clone(),
        args: fmt.args.clone(),
    })
}

/// Resolve the formatter command for `id_or_name` against `registry`, checking `settings.json`
/// user overrides first (matched by either pack `id` like `"cpp"` or display `name` like `"c++"`),
/// and expanding `{file}` and `{edition}` placeholders.
///
/// An override whose `program` is empty/whitespace explicitly disables formatting for that language.
pub fn resolve_formatter(
    registry: &LanguageRegistry,
    id_or_name: &str,
    overrides: &BTreeMap<String, FormatterConfig>,
    file_path: Option<&Path>,
    rust_edition: Option<&str>,
) -> Option<FormatterSpec> {
    let pack = registry.find_by_id_or_name(id_or_name);
    let override_cfg = find_override(overrides, pack, id_or_name);

    let template = if let Some(cfg) = override_cfg {
        let program = cfg.program.trim();
        if program.is_empty() {
            return None;
        }
        FormatterSpec {
            program: program.to_owned(),
            args: cfg.args.clone(),
        }
    } else {
        pack.and_then(pack_default_formatter)?
    };

    let file_str = file_path
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| fallback_filename(pack));
    let edition = rust_edition.unwrap_or("2021");

    let args = template
        .args
        .into_iter()
        .map(|arg| {
            arg.replace("{file}", &file_str)
                .replace("{edition}", edition)
        })
        .collect();

    Some(FormatterSpec {
        program: template.program,
        args,
    })
}

fn find_override<'a>(
    overrides: &'a BTreeMap<String, FormatterConfig>,
    pack: Option<&LanguagePack>,
    raw_key: &str,
) -> Option<&'a FormatterConfig> {
    if let Some(pack) = pack {
        if let Some((_, cfg)) = overrides
            .iter()
            .find(|(k, _)| k.trim().eq_ignore_ascii_case(&pack.manifest.id))
        {
            return Some(cfg);
        }
        if let Some((_, cfg)) = overrides
            .iter()
            .find(|(k, _)| k.trim().eq_ignore_ascii_case(&pack.manifest.name))
        {
            return Some(cfg);
        }
    }
    let key = language_key(raw_key);
    overrides
        .iter()
        .find(|(k, _)| k.trim().eq_ignore_ascii_case(&key))
        .map(|(_, cfg)| cfg)
}

fn fallback_filename(pack: Option<&LanguagePack>) -> String {
    if let Some(pack) = pack {
        if let Some(ext) = pack.manifest.extensions.first() {
            return format!("stdin.{ext}");
        }
        if let Some(name) = pack.manifest.filenames.first() {
            return name.clone();
        }
    }
    "stdin.txt".to_owned()
}

/// Parse the Rust edition (`"2015"`, `"2018"`, `"2021"`, or `"2024"`) from a `Cargo.toml` string.
pub fn parse_cargo_edition(toml: &str) -> Option<&'static str> {
    for raw in toml.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        let Some(rest) = line.strip_prefix("edition") else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix('=') else {
            continue;
        };
        let value = rest.trim().trim_matches('"').trim_matches('\'');
        match value {
            "2015" => return Some("2015"),
            "2018" => return Some("2018"),
            "2021" => return Some("2021"),
            "2024" => return Some("2024"),
            _ => {}
        }
    }
    None
}

/// Search up to [`MAX_EDITION_SEARCH_DEPTH`] parent directories from `file_path`
/// for a `Cargo.toml` and return its Rust edition if declared.
pub fn detect_rust_edition(file_path: Option<&Path>) -> Option<&'static str> {
    let mut dir = file_path?.parent()?;
    for _ in 0..MAX_EDITION_SEARCH_DEPTH {
        let manifest = dir.join("Cargo.toml");
        if let Ok(contents) = std::fs::read_to_string(&manifest)
            && let Some(ed) = parse_cargo_edition(&contents)
        {
            return Some(ed);
        }
        dir = dir.parent()?;
    }
    None
}

/// Normalize CRLF/CR line breaks in formatter stdout to `\n` to match the editor's internal buffer.
pub fn normalize_for_buffer(text: &str) -> String {
    if !text.contains('\r') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                let _ = chars.next();
            }
            out.push('\n');
        } else {
            out.push(c);
        }
    }
    out
}

/// Clamp `(line, col_bytes)` to a valid 0-based line and UTF-8 char boundary in `text`.
pub fn clamp_cursor(text: &str, line: usize, col_bytes: usize) -> (usize, usize) {
    let lines: Vec<&str> = text.split('\n').collect();
    let max_line = lines.len().saturating_sub(1);
    let clamped_line = line.min(max_line);
    let line_str = lines[clamped_line].trim_end_matches('\r');
    let mut col = col_bytes.min(line_str.len());
    while col > 0 && !line_str.is_char_boundary(col) {
        col -= 1;
    }
    (clamped_line, col)
}

/// Extract a concise single-line summary from a formatter's `stderr` output for the status bar.
pub fn summarize_stderr(stderr: &str) -> String {
    let first = stderr
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("formatter exited with an error");
    let mut chars = first.chars();
    let summary: String = chars.by_ref().take(MAX_STDERR_SUMMARY_CHARS).collect();
    if chars.next().is_some() {
        format!("{summary}\u{2026}")
    } else {
        summary
    }
}
