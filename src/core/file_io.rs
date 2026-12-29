//! File loading, atomic saving, and path/size formatting helpers.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::encoding::{self, Encoding, LineEnding};

/// Refuse to load files larger than this into the editor.
pub const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Result of reading a text file from disk.
#[derive(Debug, Clone)]
pub struct LoadedFile {
    pub path: PathBuf,
    pub bytes: u64,
    pub text: Arc<String>,
    pub encoding: Encoding,
    pub line_ending: LineEnding,
    pub lossy_decode: bool,
    pub mtime: Option<(u64, u32)>,
}

/// Read a text file synchronously, enforcing size and binary guards while preserving encoding.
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
    let decoded = encoding::decode_bytes(&bytes).map_err(|msg| format!("{name}: {msg}"))?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| (d.as_secs(), d.subsec_nanos()));
    Ok(LoadedFile {
        path,
        bytes: meta.len(),
        text: Arc::new(decoded.text),
        encoding: decoded.encoding,
        line_ending: decoded.line_ending,
        lossy_decode: decoded.lossy,
        mtime,
    })
}

/// Async wrapper for loading a text file off the UI thread.
pub async fn load_file(path: PathBuf) -> Result<LoadedFile, String> {
    load_file_sync(path)
}

/// Write via a temp file and rename so a failed write cannot truncate the original.
/// Falls back to writing in place if the rename is refused (e.g. file locked by another app).
pub fn write_file_sync(
    path: PathBuf,
    text: &str,
    encoding: Encoding,
    line_ending: LineEnding,
) -> Result<(PathBuf, u64), String> {
    let name = path.display().to_string();
    let encoded = encoding::encode_text(text, encoding, line_ending);
    let tmp = path.with_file_name(format!(".{}.lite-tmp", file_name(&path)));
    let atomic = std::fs::write(&tmp, &encoded).and_then(|_| std::fs::rename(&tmp, &path));
    if atomic.is_err() {
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(&path, &encoded).map_err(|e| format!("Could not save {name}: {e}"))?;
    }
    Ok((path, encoded.len() as u64))
}

/// Async wrapper for writing a text file off the UI thread.
pub async fn write_file(
    path: PathBuf,
    text: String,
    encoding: Encoding,
    line_ending: LineEnding,
) -> Result<(PathBuf, u64), String> {
    write_file_sync(path, &text, encoding, line_ending)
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
