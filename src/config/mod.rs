//! Persistent app settings, stored as JSON in `%APPDATA%\LiteEditor\settings.json`.

pub mod cli;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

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

/// User-configurable editor settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub renderer: Renderer,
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
}
