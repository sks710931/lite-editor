//! Pure atomic backup storage and recovery for unsaved buffers (`F12.3`).
//!
//! Each backed-up tab is stored as two sibling files in `%APPDATA%\LiteEditor\backups\`:
//! - `<key>.content`: raw UTF-8 buffer text (no JSON escaping overhead)
//! - `<key>.meta.json`: path, encoding, EOL, cursor, source file `mtime`, and owner PID
//!
//! Content is written atomically before metadata so a sudden crash never leaves a
//! metadata file pointing to truncated text.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::encoding::{Encoding, LineEnding};
use super::tabs::TabId;

/// Current backup metadata schema version.
pub const BACKUP_SCHEMA_VERSION: u32 = 1;
/// Per-tab backup size cap (`R1` guardrail, matches formatter cap).
pub const MAX_BACKUP_BYTES: usize = 10 * 1024 * 1024;
/// Debounce delay in seconds between an edit and its background backup write.
pub const BACKUP_DEBOUNCE_SECS: u64 = 2;

const META_SUFFIX: &str = ".meta.json";
const CONTENT_SUFFIX: &str = ".content";

/// Metadata stored alongside each backed-up tab's raw UTF-8 content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupMeta {
    pub version: u32,
    pub owner_pid: u32,
    /// True when flushed intentionally during a renderer relaunch handoff.
    #[serde(default)]
    pub handoff: bool,
    pub path: Option<PathBuf>,
    pub encoding: Encoding,
    pub line_ending: LineEnding,
    pub saved_line_ending: LineEnding,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub source_mtime_secs: Option<u64>,
    pub source_mtime_nanos: Option<u32>,
    pub updated_at_secs: u64,
}

/// A recovered backup ready to be opened as a dirty tab on startup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredBackup {
    pub key: String,
    pub meta: BackupMeta,
    pub text: String,
    /// True when the original file on disk has a newer/different mtime than when backed up.
    pub disk_changed: bool,
}

/// Default backup directory (`%APPDATA%\LiteEditor\backups\`).
pub fn default_backup_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("LiteEditor").join("backups"))
}

/// Generate a collision-free backup filename stem for a tab.
pub fn new_backup_key(pid: u32, tab_id: TabId, nonce: u64) -> String {
    format!("tab-{pid}-{tab_id}-{nonce}")
}

/// Current Unix timestamp in whole seconds.
pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Extract `(secs, subsec_nanos)` since `UNIX_EPOCH` for a file on disk.
pub fn file_mtime(path: &Path) -> Option<(u64, u32)> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let dur = modified.duration_since(UNIX_EPOCH).ok()?;
    Some((dur.as_secs(), dur.subsec_nanos()))
}

/// Atomically persist `text` and `meta` for `key` inside `dir`.
pub fn write_backup_sync(
    dir: &Path,
    key: &str,
    meta: &BackupMeta,
    text: &str,
) -> Result<(), String> {
    if text.len() > MAX_BACKUP_BYTES {
        return Err(format!(
            "backup skipped: exceeds {} MB limit",
            MAX_BACKUP_BYTES / (1024 * 1024)
        ));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("create backup dir: {e}"))?;

    let content_path = dir.join(format!("{key}{CONTENT_SUFFIX}"));
    let meta_path = dir.join(format!("{key}{META_SUFFIX}"));
    let json =
        serde_json::to_string_pretty(meta).map_err(|e| format!("encode backup meta: {e}"))?;

    // Write content before metadata so a crash mid-write never leaves valid meta with bad content.
    write_atomic(&content_path, text.as_bytes())?;
    write_atomic(&meta_path, json.as_bytes())?;
    Ok(())
}

/// Async wrapper for [`write_backup_sync`] so disk writes stay off the UI thread.
pub async fn write_backup_async(
    dir: PathBuf,
    key: String,
    meta: BackupMeta,
    text: String,
) -> Result<(), String> {
    write_backup_sync(&dir, &key, &meta, &text)
}

/// Best-effort deletion of a tab's backup files (both `.meta.json` and `.content`).
pub fn remove_backup_sync(dir: &Path, key: &str) {
    let _ = std::fs::remove_file(dir.join(format!("{key}{META_SUFFIX}")));
    let _ = std::fs::remove_file(dir.join(format!("{key}{CONTENT_SUFFIX}")));
}

/// Async wrapper for [`remove_backup_sync`].
pub async fn remove_backup_async(dir: PathBuf, key: String) {
    remove_backup_sync(&dir, &key);
}

/// Scan `dir` on startup, recovering backups whose owner process is dead or marked `handoff`.
///
/// Re-stamps recovered metadata with `new_owner_pid` (`handoff = false`) so no other
/// instance can steal them while this window runs, and cleans up corrupt or orphan files.
pub fn load_recoverable_backups(
    dir: &Path,
    new_owner_pid: u32,
    is_pid_alive: impl Fn(u32) -> bool,
) -> Vec<RestoredBackup> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut meta_keys = Vec::new();
    let mut content_keys = HashSet::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".lite-tmp") {
            let _ = std::fs::remove_file(entry.path());
        } else if let Some(key) = name.strip_suffix(META_SUFFIX) {
            meta_keys.push(key.to_owned());
        } else if let Some(key) = name.strip_suffix(CONTENT_SUFFIX) {
            content_keys.insert(key.to_owned());
        }
    }

    let mut restored = Vec::new();
    let mut valid_keys = HashSet::new();

    for key in meta_keys {
        let meta_path = dir.join(format!("{key}{META_SUFFIX}"));
        let content_path = dir.join(format!("{key}{CONTENT_SUFFIX}"));

        let Ok(raw_meta) = std::fs::read_to_string(&meta_path) else {
            remove_backup_sync(dir, &key);
            continue;
        };
        let Ok(mut meta) = serde_json::from_str::<BackupMeta>(&raw_meta) else {
            remove_backup_sync(dir, &key);
            continue;
        };
        if meta.version != BACKUP_SCHEMA_VERSION || !content_path.is_file() {
            remove_backup_sync(dir, &key);
            continue;
        }

        // Leave live backups owned by another running Lite Editor window untouched.
        if !meta.handoff && meta.owner_pid != new_owner_pid && is_pid_alive(meta.owner_pid) {
            valid_keys.insert(key);
            continue;
        }

        let Ok(file_len) = std::fs::metadata(&content_path).map(|m| m.len()) else {
            remove_backup_sync(dir, &key);
            continue;
        };
        if file_len as usize > MAX_BACKUP_BYTES {
            remove_backup_sync(dir, &key);
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&content_path) else {
            remove_backup_sync(dir, &key);
            continue;
        };

        let disk_changed = meta.path.as_deref().is_some_and(|p| {
            let current = file_mtime(p);
            let saved = meta.source_mtime_secs.zip(meta.source_mtime_nanos);
            match (saved, current) {
                (Some(s), Some(c)) => c != s,
                _ => false,
            }
        });

        // Claim ownership for this running instance.
        meta.owner_pid = new_owner_pid;
        meta.handoff = false;
        if let Ok(json) = serde_json::to_string_pretty(&meta) {
            let _ = write_atomic(&meta_path, json.as_bytes());
        }

        valid_keys.insert(key.clone());
        restored.push(RestoredBackup {
            key,
            meta,
            text,
            disk_changed,
        });
    }

    // Remove orphaned `.content` files with no matching `.meta.json`.
    for key in content_keys {
        if !valid_keys.contains(&key) {
            let _ = std::fs::remove_file(dir.join(format!("{key}{CONTENT_SUFFIX}")));
        }
    }

    restored.sort_by(|a, b| {
        a.meta
            .updated_at_secs
            .cmp(&b.meta.updated_at_secs)
            .then_with(|| a.key.cmp(&b.key))
    });
    restored
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "backup".into());
    let tmp = path.with_file_name(format!(".{name}.lite-tmp"));
    let res = std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, path));
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(path, bytes).map_err(|e| format!("write {name}: {e}"))?;
    }
    Ok(())
}
