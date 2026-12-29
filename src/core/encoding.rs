//! Text encoding (UTF-8, UTF-8 BOM, UTF-16 LE/BE), line-ending detection/normalization,
//! and lightweight file-extension language identification.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Number of leading bytes (UTF-8) or code units (UTF-16) inspected for NUL to reject binary files.
const BINARY_SNIFF_LEN: usize = 8192;
const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];
const UTF16_LE_BOM: &[u8] = &[0xFF, 0xFE];
const UTF16_BE_BOM: &[u8] = &[0xFE, 0xFF];

/// Supported text file encodings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

impl Encoding {
    /// Human-readable status-bar label.
    pub fn label(self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
        }
    }
}

/// Line ending style for a document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LineEnding {
    CrLf,
    Lf,
}

impl Default for LineEnding {
    fn default() -> Self {
        Self::default_for_platform()
    }
}

impl LineEnding {
    /// Platform default (`CRLF` on Windows, `LF` elsewhere).
    pub const fn default_for_platform() -> Self {
        if cfg!(windows) {
            LineEnding::CrLf
        } else {
            LineEnding::Lf
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LineEnding::CrLf => "CRLF",
            LineEnding::Lf => "LF",
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            LineEnding::CrLf => "\r\n",
            LineEnding::Lf => "\n",
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            LineEnding::CrLf => LineEnding::Lf,
            LineEnding::Lf => LineEnding::CrLf,
        }
    }

    /// Detect the dominant line ending in `text`, falling back to the platform default
    /// when `text` has no newlines.
    pub fn detect(text: &str) -> Self {
        let bytes = text.as_bytes();
        let mut crlf = 0usize;
        let mut lf = 0usize;
        for (i, &b) in bytes.iter().enumerate() {
            if b == b'\n' {
                if i > 0 && bytes[i - 1] == b'\r' {
                    crlf += 1;
                } else {
                    lf += 1;
                }
            }
        }
        if crlf == 0 && lf == 0 {
            Self::default_for_platform()
        } else if crlf >= lf {
            LineEnding::CrLf
        } else {
            LineEnding::Lf
        }
    }
}

/// Decoded text plus detected encoding metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedText {
    pub text: String,
    pub encoding: Encoding,
    pub line_ending: LineEnding,
    pub lossy: bool,
}

/// Decode raw file bytes into UTF-8 text, detecting BOM-marked UTF-8 / UTF-16 LE / UTF-16 BE.
/// Returns `Err` if the payload looks like a binary file (contains a NUL code unit).
pub fn decode_bytes(bytes: &[u8]) -> Result<DecodedText, &'static str> {
    if let Some(rest) = bytes.strip_prefix(UTF8_BOM) {
        return decode_utf8(rest, Encoding::Utf8Bom);
    }
    if let Some(rest) = bytes.strip_prefix(UTF16_LE_BOM) {
        return decode_utf16(rest, Encoding::Utf16Le);
    }
    if let Some(rest) = bytes.strip_prefix(UTF16_BE_BOM) {
        return decode_utf16(rest, Encoding::Utf16Be);
    }
    decode_utf8(bytes, Encoding::Utf8)
}

fn decode_utf8(bytes: &[u8], encoding: Encoding) -> Result<DecodedText, &'static str> {
    if bytes[..bytes.len().min(BINARY_SNIFF_LEN)].contains(&0) {
        return Err("looks like a binary file, not opened");
    }
    let (text, lossy) = match std::str::from_utf8(bytes) {
        Ok(s) => (s.to_owned(), false),
        Err(_) => (String::from_utf8_lossy(bytes).into_owned(), true),
    };
    let line_ending = LineEnding::detect(&text);
    Ok(DecodedText {
        text,
        encoding,
        line_ending,
        lossy,
    })
}

fn decode_utf16(bytes: &[u8], encoding: Encoding) -> Result<DecodedText, &'static str> {
    let (pairs, remainder) = bytes.as_chunks::<2>();
    let has_trailing_byte = !remainder.is_empty();
    let read_u16 = |pair: &[u8; 2]| match encoding {
        Encoding::Utf16Le => u16::from_le_bytes(*pair),
        Encoding::Utf16Be => u16::from_be_bytes(*pair),
        Encoding::Utf8 | Encoding::Utf8Bom => unreachable!(),
    };

    // Sniff decoded UTF-16 code units for NUL (not raw bytes, because ASCII in UTF-16 has 0x00 bytes).
    let sniff_pairs = pairs.len().min(BINARY_SNIFF_LEN / 2);
    if pairs[..sniff_pairs].iter().any(|p| read_u16(p) == 0) {
        return Err("looks like a binary file, not opened");
    }

    let mut text = String::with_capacity(pairs.len());
    let mut lossy = has_trailing_byte;
    for ch in char::decode_utf16(pairs.iter().map(read_u16)) {
        match ch {
            Ok(c) => text.push(c),
            Err(_) => {
                text.push('\u{FFFD}');
                lossy = true;
            }
        }
    }
    if has_trailing_byte {
        text.push('\u{FFFD}');
    }

    let line_ending = LineEnding::detect(&text);
    Ok(DecodedText {
        text,
        encoding,
        line_ending,
        lossy,
    })
}

/// Normalize all line breaks (`\r\n`, `\n`, `\r`) in `text` to `eol`.
pub fn normalize_line_endings(text: &str, eol: LineEnding) -> String {
    let target = eol.as_str();
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' {
            if chars.peek() == Some(&'\n') {
                let _ = chars.next();
            }
            out.push_str(target);
        } else if c == '\n' {
            out.push_str(target);
        } else {
            out.push(c);
        }
    }
    out
}

/// Encode `text` with normalized line endings into raw bytes for `encoding`.
pub fn encode_text(text: &str, encoding: Encoding, eol: LineEnding) -> Vec<u8> {
    let normalized = normalize_line_endings(text, eol);
    match encoding {
        Encoding::Utf8 => normalized.into_bytes(),
        Encoding::Utf8Bom => {
            let mut out = Vec::with_capacity(UTF8_BOM.len() + normalized.len());
            out.extend_from_slice(UTF8_BOM);
            out.extend_from_slice(normalized.as_bytes());
            out
        }
        Encoding::Utf16Le => encode_utf16(&normalized, UTF16_LE_BOM, u16::to_le_bytes),
        Encoding::Utf16Be => encode_utf16(&normalized, UTF16_BE_BOM, u16::to_be_bytes),
    }
}

fn encode_utf16(text: &str, bom: &[u8], to_bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bom.len() + text.len() * 2);
    out.extend_from_slice(bom);
    for unit in text.encode_utf16() {
        out.extend_from_slice(&to_bytes(unit));
    }
    out
}

/// Lightweight language display label from a file's name or extension (zero heap allocations).
pub fn language_for_path(path: Option<&Path>) -> &'static str {
    let Some(path) = path else {
        return "Plain Text";
    };
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        if name.eq_ignore_ascii_case("makefile") {
            return "Makefile";
        }
        if name.eq_ignore_ascii_case("dockerfile") {
            return "Dockerfile";
        }
        if name.eq_ignore_ascii_case("cmakelists.txt") {
            return "CMake";
        }
    }
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return "Plain Text";
    };
    match ext.to_ascii_lowercase().as_str() {
        "rs" => "Rust",
        "py" | "pyi" | "pyw" => "Python",
        "js" | "mjs" | "cjs" | "jsx" => "JavaScript",
        "ts" | "mts" | "cts" | "tsx" => "TypeScript",
        "json" | "jsonc" => "JSON",
        "toml" => "TOML",
        "md" | "markdown" => "Markdown",
        "c" | "h" => "C",
        "cc" | "cpp" | "cxx" | "hpp" | "hh" | "hxx" => "C++",
        "cs" => "C#",
        "go" => "Go",
        "java" => "Java",
        "kt" | "kts" => "Kotlin",
        "html" | "htm" => "HTML",
        "css" | "scss" | "less" => "CSS",
        "xml" | "svg" => "XML",
        "yaml" | "yml" => "YAML",
        "ps1" | "psm1" | "psd1" => "PowerShell",
        "bat" | "cmd" => "Batch",
        "sh" | "bash" | "zsh" => "Shell",
        "sql" => "SQL",
        "ini" | "cfg" | "conf" => "INI",
        "lua" => "Lua",
        "zig" => "Zig",
        _ => "Plain Text",
    }
}
