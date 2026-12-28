//! Unit and child-process tests for external document formatting (`F6.1` / `F6.2`).

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use lite_editor::config::FormatterConfig;
use lite_editor::core::format::{
    FormatterSpec, clamp_cursor, default_formatter, detect_rust_edition, normalize_for_buffer,
    parse_cargo_edition, resolve_formatter, summarize_stderr,
};
use lite_editor::platform::format::{FormatError, run_formatter};

#[test]
fn default_formatters_and_overrides_resolve_and_expand_placeholders() {
    let empty = BTreeMap::new();

    // Built-in Rust expands edition placeholder.
    let rs = resolve_formatter("Rust", &empty, Some(Path::new("src/main.rs")), Some("2024"))
        .expect("rust default");
    assert_eq!(rs.program, "rustfmt");
    assert_eq!(rs.args, vec!["--edition", "2024", "--emit", "stdout"]);

    // Built-in TypeScript expands {file}.
    let ts = resolve_formatter("TypeScript", &empty, Some(Path::new("web/app.ts")), None)
        .expect("ts default");
    assert_eq!(ts.program, "prettier");
    assert_eq!(ts.args, vec!["--stdin-filepath", "web/app.ts"]);

    // Plain Text has no default formatter.
    assert_eq!(resolve_formatter("Plain Text", &empty, None, None), None);
    assert!(default_formatter("python").is_some());
    assert!(default_formatter("c++").is_some());
    assert!(default_formatter("go").is_some());

    // User override takes precedence (case-insensitive key) and expands placeholders.
    let mut overrides = BTreeMap::new();
    overrides.insert(
        "Rust".into(),
        FormatterConfig {
            program: "custom-fmt".into(),
            args: vec![
                "--file".into(),
                "{file}".into(),
                "--ed".into(),
                "{edition}".into(),
            ],
        },
    );
    let custom =
        resolve_formatter("Rust", &overrides, Some(Path::new("a.rs")), Some("2021")).unwrap();
    assert_eq!(custom.program, "custom-fmt");
    assert_eq!(custom.args, vec!["--file", "a.rs", "--ed", "2021"]);

    // Empty program override disables formatting for that language.
    overrides.insert(
        "python".into(),
        FormatterConfig {
            program: "   ".into(),
            args: vec![],
        },
    );
    assert_eq!(resolve_formatter("Python", &overrides, None, None), None);
}

#[test]
fn cargo_edition_parsing_and_detection() {
    assert_eq!(
        parse_cargo_edition("[package]\nname = \"x\"\nedition = \"2024\" # comment\n"),
        Some("2024")
    );
    assert_eq!(parse_cargo_edition("edition = '2021'"), Some("2021"));
    assert_eq!(parse_cargo_edition("# edition = \"2018\"\n"), None);
    assert_eq!(parse_cargo_edition("edition = \"9999\""), None);

    // Detect this workspace's own edition from Cargo.toml.
    let this_repo_main = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/main.rs");
    assert_eq!(detect_rust_edition(Some(&this_repo_main)), Some("2024"));
}

#[test]
fn cursor_clamping_and_buffer_normalization_are_utf8_safe() {
    assert_eq!(normalize_for_buffer("a\r\nb\rc\n"), "a\nb\nc\n");
    assert_eq!(normalize_for_buffer("plain\n"), "plain\n");

    let text = "line 0\nhello ✅ world\nend";
    // Line out of bounds clamps to last line.
    assert_eq!(clamp_cursor(text, 99, 100), (2, 3));
    // Column inside multi-byte emoji (`✅` is 3 bytes starting at byte 6) steps back to char boundary.
    assert_eq!(clamp_cursor(text, 1, 7), (1, 6));
    assert_eq!(clamp_cursor(text, 1, 8), (1, 6));
    assert_eq!(clamp_cursor(text, 1, 9), (1, 9));
}

#[test]
fn summarize_stderr_returns_first_non_empty_line_and_truncates() {
    assert_eq!(
        summarize_stderr("\n  \n  error: unexpected token\n  --> stdin:1:1\n"),
        "error: unexpected token"
    );
    assert_eq!(
        summarize_stderr("   \n\n"),
        "formatter exited with an error"
    );

    let long = "x".repeat(200);
    let summary = summarize_stderr(&long);
    assert!(summary.ends_with('\u{2026}'));
    assert_eq!(summary.chars().count(), 121);
}

#[test]
fn run_formatter_handles_not_found_and_timeout() {
    let missing = FormatterSpec {
        program: "lite-editor-nonexistent-formatter-xyz".into(),
        args: vec![],
    };
    let err = run_formatter(&missing, "hello", None, Duration::from_secs(2)).unwrap_err();
    assert!(matches!(err, FormatError::NotFound(_)));
    assert!(err.to_string().contains("not found on PATH"));

    // Real timeout test: spawn a child that sleeps longer than the timeout and verify kill.
    #[cfg(windows)]
    let slow = FormatterSpec {
        program: "powershell".into(),
        args: vec![
            "-NoProfile".into(),
            "-Command".into(),
            "Start-Sleep 5".into(),
        ],
    };
    #[cfg(not(windows))]
    let slow = FormatterSpec {
        program: "sleep".into(),
        args: vec!["5".into()],
    };
    let err = run_formatter(&slow, "", None, Duration::from_millis(200)).unwrap_err();
    assert!(matches!(err, FormatError::TimedOut { .. }));
}

#[test]
fn run_formatter_formats_rust_via_rustfmt_and_reports_syntax_errors() {
    let spec = FormatterSpec {
        program: "rustfmt".into(),
        args: vec![
            "--edition".into(),
            "2024".into(),
            "--emit".into(),
            "stdout".into(),
        ],
    };
    let messy = "fn main(){let x=1+2;println!(\"{}\",x);}\n";
    match run_formatter(&spec, messy, None, Duration::from_secs(5)) {
        Ok(formatted) => {
            assert!(formatted.contains("fn main() {\n"));
            assert!(formatted.contains("let x = 1 + 2;"));
        }
        Err(FormatError::NotFound(_)) => {
            // Skip gracefully on environments without rustfmt installed.
            return;
        }
        Err(other) => panic!("unexpected rustfmt error: {other}"),
    }

    let broken = "fn main( {\n";
    let err = run_formatter(&spec, broken, None, Duration::from_secs(5)).unwrap_err();
    assert!(matches!(err, FormatError::Failed { .. }));
}
