//! Tests for settings persistence, renderer parsing, and CLI argument parsing.

use std::fs;
use std::path::PathBuf;

use lite_editor::config::cli::{parse_paths, parse_renderer};
use lite_editor::config::{Renderer, Settings};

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
    assert_eq!(Settings::load_from(&path), Settings::default());

    // Save & reload round-trip.
    let saved = Settings {
        renderer: Renderer::Gpu,
    };
    saved.save_to(&path).unwrap();
    assert_eq!(Settings::load_from(&path), saved);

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
        "E:\\proj",
        "--unknown",
        "E:\\proj\\a.rs",
    ]);
    assert_eq!(
        paths,
        vec![PathBuf::from("E:\\proj"), PathBuf::from("E:\\proj\\a.rs")]
    );
}
