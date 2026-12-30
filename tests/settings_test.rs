//! Tests for settings persistence, renderer parsing, indent options, and CLI parsing.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use lite_editor::config::cli::{parse_backup_dir, parse_no_restore, parse_paths, parse_renderer};
use lite_editor::config::{
    DEFAULT_FORMAT_TIMEOUT_MS, DEFAULT_INDENT_WIDTH, FormatterConfig, MAX_FORMAT_TIMEOUT_MS,
    MIN_FORMAT_TIMEOUT_MS, Renderer, Settings, normalize_format_timeout_ms, normalize_indent_width,
};

#[test]
fn renderer_defaults_and_parsing() {
    assert_eq!(Renderer::default(), Renderer::Cpu);
    assert_eq!(Renderer::Cpu.toggled(), Renderer::Gpu);
    assert_eq!(Renderer::Gpu.toggled(), Renderer::Cpu);
    assert_eq!(Renderer::Cpu.iced_backend(), "tiny-skia");
    assert_eq!(Renderer::Gpu.iced_backend(), "wgpu,tiny-skia");

    assert_eq!(Renderer::parse("cpu"), Some(Renderer::Cpu));
    assert_eq!(Renderer::parse("TINY-SKIA"), Some(Renderer::Cpu));
    assert_eq!(Renderer::parse("GPU"), Some(Renderer::Gpu));
    assert_eq!(Renderer::parse("wgpu"), Some(Renderer::Gpu));
    assert_eq!(Renderer::parse("opengl"), None);
}

#[test]
fn settings_save_load_and_fallback() {
    let dir = std::env::temp_dir().join(format!("lite-editor-cfg-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let path = dir.join("nested/settings.json");

    // Missing file yields defaults.
    let def = Settings::default();
    assert!(def.insert_spaces);
    assert_eq!(def.indent_width, 4);
    assert!(def.show_line_numbers);
    assert!(def.highlight_current_line);
    assert!(def.syntax_highlighting);
    assert_eq!(def.format_timeout_ms, DEFAULT_FORMAT_TIMEOUT_MS);
    assert!(def.formatters.is_empty());
    assert_eq!(def.indent_label(), "Spaces: 4");
    assert_eq!(Settings::load_from(&path), def);

    // Save & reload round-trip.
    let mut formatters = BTreeMap::new();
    formatters.insert(
        "rust".into(),
        FormatterConfig {
            program: "rustfmt".into(),
            args: vec!["--emit".into(), "stdout".into()],
        },
    );
    let saved = Settings {
        renderer: Renderer::Gpu,
        insert_spaces: false,
        indent_width: 2,
        show_line_numbers: false,
        highlight_current_line: false,
        syntax_highlighting: false,
        format_timeout_ms: 8_000,
        formatters,
    };
    assert_eq!(saved.indent_label(), "Tab Size: 2");
    saved.save_to(&path).unwrap();
    assert_eq!(Settings::load_from(&path), saved);

    // Legacy JSON without newer fields stays valid and picks up defaults.
    fs::write(&path, r#"{ "renderer": "gpu" }"#).unwrap();
    let legacy = Settings::load_from(&path);
    assert_eq!(legacy.renderer, Renderer::Gpu);
    assert!(legacy.insert_spaces);
    assert_eq!(legacy.indent_width, DEFAULT_INDENT_WIDTH);
    assert!(legacy.show_line_numbers);
    assert!(legacy.highlight_current_line);
    assert!(legacy.syntax_highlighting);
    assert_eq!(legacy.format_timeout_ms, DEFAULT_FORMAT_TIMEOUT_MS);
    assert!(legacy.formatters.is_empty());

    // Formatter timeout clamps into [MIN_FORMAT_TIMEOUT_MS, MAX_FORMAT_TIMEOUT_MS].
    assert_eq!(normalize_format_timeout_ms(0), MIN_FORMAT_TIMEOUT_MS);
    assert_eq!(normalize_format_timeout_ms(999_999), MAX_FORMAT_TIMEOUT_MS);

    // Unsupported indent_width values fall back to 4.
    assert_eq!(normalize_indent_width(2), 2);
    assert_eq!(normalize_indent_width(4), 4);
    assert_eq!(normalize_indent_width(8), 8);
    assert_eq!(normalize_indent_width(0), 4);
    assert_eq!(normalize_indent_width(3), 4);
    assert_eq!(normalize_indent_width(12), 4);

    fs::write(&path, r#"{ "insert_spaces": false, "indent_width": 3 }"#).unwrap();
    let invalid_width = Settings::load_from(&path);
    assert!(!invalid_width.insert_spaces);
    assert_eq!(invalid_width.indent_width, 4);

    // Corrupt JSON falls back to defaults.
    fs::write(&path, "{not valid json").unwrap();
    assert_eq!(Settings::load_from(&path), Settings::default());

    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cli_parsing_handles_flags_and_paths() {
    assert_eq!(
        parse_renderer(["--renderer", "gpu", "src"]),
        Some(Renderer::Gpu)
    );
    assert_eq!(
        parse_renderer(["--renderer=cpu", "src"]),
        Some(Renderer::Cpu)
    );
    assert_eq!(parse_renderer(["src/main.rs"]), None);
    assert_eq!(parse_renderer(["--renderer", "invalid"]), None);

    let paths = parse_paths([
        "--renderer",
        "gpu",
        "--no-restore",
        "--backup-dir",
        "C:\\tmp\\bkp",
        "E:\\proj",
        "--unknown",
        "E:\\proj\\a.rs",
    ]);
    assert_eq!(
        paths,
        vec![PathBuf::from("E:\\proj"), PathBuf::from("E:\\proj\\a.rs")]
    );
    assert!(parse_no_restore(["--renderer", "cpu", "--no-restore"]));
    assert!(!parse_no_restore(["--renderer", "cpu", "src/main.rs"]));
    assert_eq!(
        parse_backup_dir(["--backup-dir", "C:\\tmp\\bkp"]),
        Some(PathBuf::from("C:\\tmp\\bkp"))
    );
    assert_eq!(
        parse_backup_dir(["--backup-dir=C:\\tmp\\bkp2"]),
        Some(PathBuf::from("C:\\tmp\\bkp2"))
    );
}
