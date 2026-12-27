//! Tests for file loading, binary detection, atomic saving, and size formatting.

use std::fs;
use std::path::PathBuf;

use lite_editor::core::file_io::{file_name, human_bytes, load_file_sync, write_file_sync};

fn scratch_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lite-editor-io-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn load_valid_utf8_and_atomic_save_round_trip() {
    let dir = scratch_dir("utf8");
    let path = dir.join("hello.rs");
    let original = "fn main() {\r\n    println!(\"héllo 世界\");\r\n}\r\n";

    let (_, written) = write_file_sync(path.clone(), original).unwrap();
    assert_eq!(written, original.len() as u64);

    let loaded = load_file_sync(path.clone()).unwrap();
    assert_eq!(loaded.path, path);
    assert_eq!(loaded.bytes, original.len() as u64);
    assert_eq!(*loaded.text, original);
    assert!(!loaded.lossy_utf8);

    // Temp file must not remain after atomic save.
    assert!(!dir.join(".hello.rs.lite-tmp").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn binary_files_are_refused() {
    let dir = scratch_dir("bin");
    let path = dir.join("blob.bin");
    fs::write(&path, b"\x7fELF\x00\x01\x02").unwrap();

    let err = load_file_sync(path).unwrap_err();
    assert!(err.contains("binary"), "unexpected error: {err}");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn invalid_utf8_loads_lossily_with_flag() {
    let dir = scratch_dir("lossy");
    let path = dir.join("latin1.txt");
    fs::write(&path, b"caf\xe9\n").unwrap();

    let loaded = load_file_sync(path).unwrap();
    assert!(loaded.lossy_utf8);
    assert!(loaded.text.contains('\u{FFFD}'));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn formatting_helpers() {
    assert_eq!(human_bytes(0), "0 B");
    assert_eq!(human_bytes(512), "512 B");
    assert_eq!(human_bytes(1024), "1.0 KB");
    assert_eq!(human_bytes(10 * 1024 * 1024), "10.0 MB");
    assert_eq!(file_name(&PathBuf::from("a/b/main.rs")), "main.rs");
}
