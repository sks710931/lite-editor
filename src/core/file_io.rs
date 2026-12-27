//! File loading, atomic saving, and path/size formatting helpers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Refuse to load files larger than this into the editor.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;
/// Number of leading bytes scanned for NUL to detect binary files.
const BINARY_SNIFF_BYTES: usize = 8192;

/// Result of reading a text file from disk.
#[derive(Debug, Clone)]
pub struct LoadedFile {
    pub path: PathBuf,
    pub bytes: u64,
    pub text: Arc<String>,
    pub lossy_utf8: bool,
}

/// Read a text file synchronously, enforcing size and binary guards.
pub fn load_file_sync(path: PathBuf) -> Result<LoadedFile, String> {
    let name = path.display().to_string();
    let meta = std::fs::metadata(&path).map_err(|e| format!("{name}: {e}"))?;
    if meta.len() > MAX_FILE_BYTES {
        return Err(format!(
            "{name}: too large ({}, limit {})",
            human_bytes(meta.len()),
            human_bytes(MAX_FILE_BYTES),
        ));
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("{name}: {e}"))?;
    if bytes[..bytes.len().min(BINARY_SNIFF_BYTES)].contains(&0) {
        return Err(format!("{name}: looks like a binary file, not opened"));
    }
    let (text, lossy_utf8) = match String::from_utf8(bytes) {
        Ok(s) => (s, false),
        Err(e) => (String::from_utf8_lossy(e.as_bytes()).into_owned(), true),
    };
    Ok(LoadedFile {
        path,
        bytes: meta.len(),
        text: Arc::new(text),
        lossy_utf8,
    })
}

/// Async wrapper for loading a text file off the UI thread.
pub async fn load_file(path: PathBuf) -> Result<LoadedFile, String> {
    load_file_sync(path)
}

/// Write via a temp file and rename so a failed write cannot truncate the original.
/// Falls back to writing in place if the rename is refused (e.g. file locked by another app).
pub fn write_file_sync(path: PathBuf, text: &str) -> Result<(PathBuf, u64), String> {
    let name = path.display().to_string();
    let tmp = path.with_file_name(format!(".{}.lite-tmp", file_name(&path)));
    let atomic = std::fs::write(&tmp, text.as_bytes()).and_then(|_| std::fs::rename(&tmp, &path));
    if atomic.is_err() {
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(&path, text.as_bytes())
            .map_err(|e| format!("Could not save {name}: {e}"))?;
    }
    Ok((path, text.len() as u64))
}

/// Async wrapper for writing a text file off the UI thread.
pub async fn write_file(path: PathBuf, text: String) -> Result<(PathBuf, u64), String> {
    write_file_sync(path, &text)
}

/// Final path component as lossy UTF-8, or empty string if none.
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Format a byte count for display (e.g., `512 B`, `3.3 KB`, `10.0 MB`).
pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[i])
    }
}
