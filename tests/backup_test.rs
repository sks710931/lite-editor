//! Unit tests for hot-exit backup storage, crash recovery, PID isolation,
//! mtime conflict detection, and cleanup (`F12.3`).

use std::fs;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use lite_editor::core::backup::{
    BACKUP_SCHEMA_VERSION, BackupMeta, MAX_BACKUP_BYTES, file_mtime, load_recoverable_backups,
    new_backup_key, remove_backup_sync, write_backup_sync,
};
use lite_editor::core::encoding::{Encoding, LineEnding};
use lite_editor::platform::process::is_process_alive;

fn temp_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("lite-editor-backup-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_meta(owner_pid: u32, handoff: bool, path: Option<PathBuf>) -> BackupMeta {
    let mtime = path.as_deref().and_then(file_mtime);
    BackupMeta {
        version: BACKUP_SCHEMA_VERSION,
        owner_pid,
        handoff,
        path,
        encoding: Encoding::Utf8Bom,
        line_ending: LineEnding::CrLf,
        saved_line_ending: LineEnding::Lf,
        cursor_line: 3,
        cursor_col: 7,
        source_mtime_secs: mtime.map(|(s, _)| s),
        source_mtime_nanos: mtime.map(|(_, n)| n),
        updated_at_secs: 1_700_000_000,
    }
}

#[test]
fn write_recover_and_cleanup_round_trip() {
    let dir = temp_dir("roundtrip");
    let src = dir.join("note.rs");
    fs::write(&src, "fn main() {}\n").unwrap();

    let key = new_backup_key(99999, 1, 1);
    let meta = sample_meta(99999, false, Some(src.clone()));
    let unsaved = "fn main() { println!(\"hello ✅\"); }\n";
    write_backup_sync(&dir, &key, &meta, unsaved).unwrap();

    // Dead owner PID -> recovered and re-stamped to current PID.
    let restored = load_recoverable_backups(&dir, 4242, |_| false);
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].key, key);
    assert_eq!(restored[0].text, unsaved);
    assert_eq!(restored[0].meta.owner_pid, 4242);
    assert!(!restored[0].meta.handoff);
    assert_eq!(restored[0].meta.encoding, Encoding::Utf8Bom);
    assert_eq!(restored[0].meta.line_ending, LineEnding::CrLf);
    assert_eq!(restored[0].meta.saved_line_ending, LineEnding::Lf);
    assert_eq!(restored[0].meta.cursor_line, 3);
    assert_eq!(restored[0].meta.cursor_col, 7);
    assert!(!restored[0].disk_changed);

    // Cleanup deletes both `.meta.json` and `.content`.
    remove_backup_sync(&dir, &key);
    assert!(load_recoverable_backups(&dir, 4242, |_| false).is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn live_pid_backups_are_skipped_while_handoff_backups_restore() {
    let dir = temp_dir("pid");

    let live_key = new_backup_key(1111, 1, 1);
    write_backup_sync(
        &dir,
        &live_key,
        &sample_meta(1111, false, None),
        "live draft",
    )
    .unwrap();

    let handoff_key = new_backup_key(1111, 2, 2);
    write_backup_sync(
        &dir,
        &handoff_key,
        &sample_meta(1111, true, None),
        "handoff draft",
    )
    .unwrap();

    // PID 1111 is still alive: only the `handoff: true` backup should be recovered.
    let restored = load_recoverable_backups(&dir, 2222, |pid| pid == 1111);
    assert_eq!(restored.len(), 1);
    assert_eq!(restored[0].key, handoff_key);
    assert_eq!(restored[0].text, "handoff draft");
    assert_eq!(restored[0].meta.owner_pid, 2222);
    assert!(!restored[0].meta.handoff);

    // Once PID 1111 dies, the other backup becomes recoverable too.
    let restored_after = load_recoverable_backups(&dir, 3333, |pid| pid == 2222);
    assert_eq!(restored_after.len(), 1);
    assert_eq!(restored_after[0].key, live_key);
    assert_eq!(restored_after[0].text, "live draft");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn detects_disk_mtime_change_and_cleans_corrupt_or_orphan_files() {
    let dir = temp_dir("conflict");
    let src = dir.join("watched.txt");
    fs::write(&src, "v1").unwrap();

    let key = new_backup_key(5555, 1, 1);
    let meta = sample_meta(5555, false, Some(src.clone()));
    write_backup_sync(&dir, &key, &meta, "unsaved v1 edit").unwrap();

    // Modify the original file on disk so its mtime changes.
    thread::sleep(Duration::from_millis(30));
    fs::write(&src, "v2 external edit").unwrap();

    // Plant corrupt metadata, an orphaned content file, and a stale temp file.
    fs::write(dir.join("broken.meta.json"), "{not json").unwrap();
    fs::write(dir.join("broken.content"), "junk").unwrap();
    fs::write(dir.join("orphan.content"), "orphan").unwrap();
    fs::write(dir.join(".partial.lite-tmp"), "tmp").unwrap();

    let restored = load_recoverable_backups(&dir, 6666, |_| false);
    assert_eq!(restored.len(), 1);
    assert!(restored[0].disk_changed);

    // Corrupt, orphan, and temp files must have been removed.
    assert!(!dir.join("broken.meta.json").exists());
    assert!(!dir.join("broken.content").exists());
    assert!(!dir.join("orphan.content").exists());
    assert!(!dir.join(".partial.lite-tmp").exists());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn oversized_backup_is_refused_and_process_liveness_checks_current_pid() {
    let dir = temp_dir("oversize");
    let key = new_backup_key(1, 1, 1);
    let meta = sample_meta(1, false, None);
    let huge = "a".repeat(MAX_BACKUP_BYTES + 1);
    assert!(write_backup_sync(&dir, &key, &meta, &huge).is_err());

    assert!(is_process_alive(std::process::id()));
    assert!(!is_process_alive(0));

    let _ = fs::remove_dir_all(&dir);
}
