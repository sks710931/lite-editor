//! Tests for file loading, encoding/EOL preservation, binary detection, and atomic saving.

use std::fs;
use std::path::PathBuf;

use lite_editor::core::encoding::{Encoding, LineEnding};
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

    let (_, written) =
        write_file_sync(path.clone(), original, Encoding::Utf8, LineEnding::CrLf).unwrap();
    assert_eq!(written, original.len() as u64);

    let loaded = load_file_sync(path.clone()).unwrap();
    assert_eq!(loaded.path, path);
    assert_eq!(loaded.bytes, original.len() as u64);
    assert_eq!(*loaded.text, original);
    assert_eq!(loaded.encoding, Encoding::Utf8);
    assert_eq!(loaded.line_ending, LineEnding::CrLf);
    assert!(!loaded.lossy_decode);

    // Temp file must not remain after atomic save.
    assert!(!dir.join(".hello.rs.lite-tmp").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn preserves_utf8_bom_and_utf16_on_disk() {
    let dir = scratch_dir("encodings");
    for (name, enc, eol) in [
        ("bom.txt", Encoding::Utf8Bom, LineEnding::Lf),
        ("le.txt", Encoding::Utf16Le, LineEnding::CrLf),
        ("be.txt", Encoding::Utf16Be, LineEnding::Lf),
    ] {
        let path = dir.join(name);
        let text = "alpha\nbeta\n";
        let (_, written) = write_file_sync(path.clone(), text, enc, eol).unwrap();
        let loaded = load_file_sync(path).unwrap();
        assert_eq!(loaded.encoding, enc);
        assert_eq!(loaded.line_ending, eol);
        assert_eq!(loaded.bytes, written);
        assert!(!loaded.lossy_decode);
        let expected = if eol == LineEnding::CrLf {
            "alpha\r\nbeta\r\n"
        } else {
            text
        };
        assert_eq!(*loaded.text, expected);
    }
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
    assert!(loaded.lossy_decode);
    assert_eq!(loaded.encoding, Encoding::Utf8);
    assert_eq!(loaded.line_ending, LineEnding::Lf);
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
