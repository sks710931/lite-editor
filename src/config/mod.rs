//! Persistent app settings, stored as JSON in `%APPDATA%\LiteEditor\settings.json`.

pub mod cli;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Deserializer, Serialize};

/// Default number of columns per indentation level.
pub const DEFAULT_INDENT_WIDTH: u8 = 4;
/// Allowed indentation widths.
pub const ALLOWED_INDENT_WIDTHS: [u8; 3] = [2, 4, 8];
/// Default external formatter timeout in milliseconds.
pub const DEFAULT_FORMAT_TIMEOUT_MS: u64 = 5_000;
/// Minimum allowed formatter timeout in milliseconds.
pub const MIN_FORMAT_TIMEOUT_MS: u64 = 500;
/// Maximum allowed formatter timeout in milliseconds.
pub const MAX_FORMAT_TIMEOUT_MS: u64 = 60_000;

/// Rendering backend used by iced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Renderer {
    /// Software renderer (tiny-skia). Low memory. Default.
    #[default]
    Cpu,
    /// Hardware renderer (wgpu: DirectX 12 / Vulkan). Higher memory, faster on big screens.
    Gpu,
}

impl Renderer {
    /// Value for iced's `ICED_BACKEND` variable. GPU falls back to CPU if no adapter is found.
    pub fn iced_backend(self) -> &'static str {
        match self {
            Renderer::Cpu => "tiny-skia",
            Renderer::Gpu => "wgpu,tiny-skia",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Renderer::Cpu => "CPU",
            Renderer::Gpu => "GPU",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Renderer::Cpu => "CPU (tiny-skia)",
            Renderer::Gpu => "GPU (wgpu)",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Renderer::Cpu => Renderer::Gpu,
            Renderer::Gpu => Renderer::Cpu,
        }
    }

    /// Parse a renderer name from CLI or config text.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "cpu" | "tiny-skia" => Some(Renderer::Cpu),
            "gpu" | "wgpu" => Some(Renderer::Gpu),
            _ => None,
        }
    }
}

/// Normalize an indent width to `{2, 4, 8}`, falling back to [`DEFAULT_INDENT_WIDTH`].
pub fn normalize_indent_width(width: u8) -> u8 {
    if ALLOWED_INDENT_WIDTHS.contains(&width) {
        width
    } else {
        DEFAULT_INDENT_WIDTH
    }
}

/// Clamp a formatter timeout to `[MIN_FORMAT_TIMEOUT_MS, MAX_FORMAT_TIMEOUT_MS]`.
pub fn normalize_format_timeout_ms(ms: u64) -> u64 {
    ms.clamp(MIN_FORMAT_TIMEOUT_MS, MAX_FORMAT_TIMEOUT_MS)
}

/// Per-language external formatter command override stored in `settings.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatterConfig {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
}

fn default_true() -> bool {
    true
}

fn default_indent_width() -> u8 {
    DEFAULT_INDENT_WIDTH
}

fn default_format_timeout_ms() -> u64 {
    DEFAULT_FORMAT_TIMEOUT_MS
}

fn deserialize_indent_width<'de, D>(deserializer: D) -> Result<u8, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<u64>::deserialize(deserializer)?;
    let width = raw
        .and_then(|v| u8::try_from(v).ok())
        .unwrap_or(DEFAULT_INDENT_WIDTH);
    Ok(normalize_indent_width(width))
}

fn deserialize_format_timeout_ms<'de, D>(deserializer: D) -> Result<u64, D::Error>
where
    D: Deserializer<'de>,
{
    let raw = Option::<u64>::deserialize(deserializer)?;
    Ok(normalize_format_timeout_ms(
        raw.unwrap_or(DEFAULT_FORMAT_TIMEOUT_MS),
    ))
}

/// User-configurable editor settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub renderer: Renderer,
    /// When `true`, `Tab` inserts spaces; when `false`, `Tab` inserts `\t`.
    #[serde(default = "default_true")]
    pub insert_spaces: bool,
    /// Visual tab width and indentation step (allowed: `2`, `4`, or `8`).
    #[serde(
        default = "default_indent_width",
        deserialize_with = "deserialize_indent_width"
    )]
    pub indent_width: u8,
    /// When `true`, display the line-number gutter beside the editor.
    #[serde(default = "default_true")]
    pub show_line_numbers: bool,
    /// When `true`, subtly highlight the active cursor line behind the text.
    #[serde(default = "default_true")]
    pub highlight_current_line: bool,
    /// When `true`, highlight source files using lazy Tree-sitter grammars (`F5`).
    #[serde(default = "default_true")]
    pub syntax_highlighting: bool,
    /// Timeout for external formatter commands in milliseconds.
    #[serde(
        default = "default_format_timeout_ms",
        deserialize_with = "deserialize_format_timeout_ms"
    )]
    pub format_timeout_ms: u64,
    /// Optional per-language external formatter overrides (keyed by lowercase language name).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub formatters: BTreeMap<String, FormatterConfig>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            renderer: Renderer::Cpu,
            insert_spaces: true,
            indent_width: DEFAULT_INDENT_WIDTH,
            show_line_numbers: true,
            highlight_current_line: true,
            syntax_highlighting: true,
            format_timeout_ms: DEFAULT_FORMAT_TIMEOUT_MS,
            formatters: BTreeMap::new(),
        }
    }
}

impl Settings {
    /// Default location on disk (`%APPDATA%\LiteEditor\settings.json`).
    pub fn path() -> Option<PathBuf> {
        std::env::var_os("APPDATA")
            .map(|d| PathBuf::from(d).join("LiteEditor").join("settings.json"))
    }

    /// Load settings from the default location; missing or invalid file yields defaults.
    pub fn load() -> Self {
        Self::path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    /// Load settings from a specific path; missing or invalid JSON yields defaults.
    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .map(|mut s: Self| {
                s.indent_width = normalize_indent_width(s.indent_width);
                s.format_timeout_ms = normalize_format_timeout_ms(s.format_timeout_ms);
                s
            })
            .unwrap_or_default()
    }

    /// Save settings to the default location.
    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path().ok_or_else(|| std::io::Error::other("APPDATA not set"))?;
        self.save_to(&path)
    }

    /// Save settings as pretty JSON to a specific path, creating parent directories.
    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, json)
    }

    /// Short status-bar label for the indentation mode (e.g. `Spaces: 4` / `Tab Size: 4`).
    pub fn indent_label(&self) -> String {
        if self.insert_spaces {
            format!("Spaces: {}", self.indent_width)
        } else {
            format!("Tab Size: {}", self.indent_width)
        }
    }
}
