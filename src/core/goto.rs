//! Pure parsing and clamping helpers for Go to Line (`Ctrl+G`).
//!
//! Accepts 1-based `line` or `line:col` inputs. Lines are clamped to `1..=line_count`
//! and character columns are converted to safe UTF-8 byte offsets.

/// Parsed 0-based cursor target from a Go to Line input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GotoTarget {
    /// Zero-based line index, clamped to `0..line_count.max(1)`.
    pub line: usize,
    /// Optional zero-based Unicode scalar (`char`) column offset.
    pub column_chars: Option<usize>,
}

/// Parse a 1-based `line` or `line:col` query and clamp `line` to `1..=line_count`.
/// Returns a concise user-facing error message for empty or malformed input.
pub fn parse_target(input: &str, line_count: usize) -> Result<GotoTarget, &'static str> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Enter a line number (e.g. 42 or 42:10)");
    }

    let max_line = line_count.max(1);
    let mut parts = trimmed.split(':');
    let line_part = parts.next().unwrap_or_default().trim();
    let col_part = parts.next().map(str::trim);
    if parts.next().is_some() {
        return Err("Use line or line:col (e.g. 42 or 42:10)");
    }

    let line_1based = line_part
        .parse::<usize>()
        .map_err(|_| "Enter a valid line number")?;
    let clamped_line = line_1based.clamp(1, max_line) - 1;

    let column_chars = match col_part {
        None | Some("") => None,
        Some(c) => {
            let col_1based = c
                .parse::<usize>()
                .map_err(|_| "Enter a valid column number")?;
            Some(col_1based.saturating_sub(1))
        }
    };

    Ok(GotoTarget {
        line: clamped_line,
        column_chars,
    })
}

/// Convert an optional 0-based character column into a UTF-8 char-boundary byte offset
/// within `line_text`, clamped to `line_text.len()`.
pub fn resolve_byte_column(line_text: &str, column_chars: Option<usize>) -> usize {
    let Some(col) = column_chars else {
        return 0;
    };
    line_text
        .char_indices()
        .nth(col)
        .map_or(line_text.len(), |(byte_idx, _)| byte_idx)
}

/// Placeholder text showing the valid 1-based line range.
pub fn placeholder(line_count: usize) -> String {
    format!("Line 1\u{2013}{} or line:col", line_count.max(1))
}
