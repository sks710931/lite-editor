//! Tests for encoding detection/round-trip, line-ending normalization, and language lookup.

use std::path::Path;

use lite_editor::core::encoding::{
    Encoding, LineEnding, decode_bytes, encode_text, language_for_path, normalize_line_endings,
};

#[test]
fn utf8_and_utf8_bom_round_trip() {
    let sample = "hello 世界\r\nsecond line\r\n";

    let raw = encode_text(sample, Encoding::Utf8, LineEnding::CrLf);
    assert!(!raw.starts_with(&[0xEF, 0xBB, 0xBF]));
    let dec = decode_bytes(&raw).unwrap();
    assert_eq!(dec.encoding, Encoding::Utf8);
    assert_eq!(dec.line_ending, LineEnding::CrLf);
    assert_eq!(dec.text, sample);
    assert!(!dec.lossy);

    let bom_raw = encode_text(sample, Encoding::Utf8Bom, LineEnding::Lf);
    assert!(bom_raw.starts_with(&[0xEF, 0xBB, 0xBF]));
    let dec = decode_bytes(&bom_raw).unwrap();
    assert_eq!(dec.encoding, Encoding::Utf8Bom);
    assert_eq!(dec.line_ending, LineEnding::Lf);
    assert_eq!(dec.text, "hello 世界\nsecond line\n");
    assert!(!dec.lossy);
}

#[test]
fn utf16_le_and_be_not_flagged_as_binary_and_round_trip() {
    // ASCII + multi-byte Unicode (including emoji surrogate pair).
    let sample = "let x = \"café 🚀\";\r\nline 2\r\n";

    for (enc, bom) in [
        (Encoding::Utf16Le, [0xFFu8, 0xFE]),
        (Encoding::Utf16Be, [0xFEu8, 0xFF]),
    ] {
        let raw = encode_text(sample, enc, LineEnding::CrLf);
        assert_eq!(&raw[..2], &bom);
        // Confirm raw bytes actually contain 0x00 (which must NOT trigger binary rejection).
        assert!(raw.contains(&0));

        let dec = decode_bytes(&raw).unwrap();
        assert_eq!(dec.encoding, enc);
        assert_eq!(dec.line_ending, LineEnding::CrLf);
        assert_eq!(dec.text, sample);
        assert!(!dec.lossy);
    }
}

#[test]
fn utf16_with_nul_code_unit_is_rejected_as_binary() {
    let mut payload = vec![0xFF, 0xFE]; // UTF-16 LE BOM
    payload.extend_from_slice(&[b'A', 0x00, 0x00, 0x00]); // 'A' followed by U+0000
    assert!(decode_bytes(&payload).is_err());
}

#[test]
fn utf16_odd_length_or_lone_surrogate_is_lossy() {
    // Trailing single byte after valid UTF-16 LE 'A'
    let raw = [0xFF, 0xFE, b'A', 0x00, 0x42];
    let dec = decode_bytes(&raw).unwrap();
    assert!(dec.lossy);
    assert_eq!(dec.text, "A\u{FFFD}");

    // Unpaired high surrogate 0xD800 in UTF-16 BE
    let raw_surrogate = [0xFE, 0xFF, 0xD8, 0x00, 0x00, b'B'];
    let dec = decode_bytes(&raw_surrogate).unwrap();
    assert!(dec.lossy);
    assert_eq!(dec.text, "\u{FFFD}B");
}

#[test]
fn line_ending_detection_and_normalization() {
    assert_eq!(LineEnding::detect("a\r\nb\r\n"), LineEnding::CrLf);
    assert_eq!(LineEnding::detect("a\nb\n"), LineEnding::Lf);
    assert_eq!(LineEnding::detect("a\r\nb\nc\r\n"), LineEnding::CrLf);
    assert_eq!(LineEnding::detect("a\nb\nc\r\n"), LineEnding::Lf);
    assert_eq!(
        LineEnding::detect("no newline"),
        LineEnding::default_for_platform()
    );

    assert_eq!(
        normalize_line_endings("a\r\nb\nc\rd", LineEnding::Lf),
        "a\nb\nc\nd"
    );
    assert_eq!(
        normalize_line_endings("a\nb\r\nc\rd", LineEnding::CrLf),
        "a\r\nb\r\nc\r\nd"
    );
    assert_eq!(LineEnding::CrLf.toggled(), LineEnding::Lf);
    assert_eq!(LineEnding::Lf.toggled(), LineEnding::CrLf);
}

#[test]
fn language_detection_by_extension_and_filename() {
    assert_eq!(language_for_path(None), "Plain Text");
    assert_eq!(language_for_path(Some(Path::new("src/main.rs"))), "Rust");
    assert_eq!(language_for_path(Some(Path::new("SCRIPT.PY"))), "Python");
    assert_eq!(language_for_path(Some(Path::new("app.tsx"))), "TypeScript");
    assert_eq!(language_for_path(Some(Path::new("Cargo.toml"))), "TOML");
    assert_eq!(language_for_path(Some(Path::new("README.md"))), "Markdown");
    assert_eq!(language_for_path(Some(Path::new("Makefile"))), "Makefile");
    assert_eq!(
        language_for_path(Some(Path::new("Dockerfile"))),
        "Dockerfile"
    );
    assert_eq!(
        language_for_path(Some(Path::new("notes.unknown"))),
        "Plain Text"
    );
}
