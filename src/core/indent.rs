//! Pure, GUI-agnostic indentation, outdentation, and auto-indent logic.
//!
//! All column offsets are Unicode scalar (`char`) indices matching iced's
//! `text_editor::Position::column`, so multi-byte UTF-8 characters are handled safely.

/// Zero-based line and char-column coordinates (mirrors `text_editor::Position`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextPos {
    pub line: usize,
    pub column: usize,
}

/// Cursor and optional selection anchor (mirrors `text_editor::Cursor`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSelection {
    pub position: TextPos,
    pub selection: Option<TextPos>,
}

/// Result of a whole-document indent or outdent transform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndentResult {
    pub text: String,
    pub cursor: TextSelection,
    pub changed: bool,
}

/// Indentation configuration for an edit operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndentConfig {
    pub insert_spaces: bool,
    pub width: u8,
}

impl IndentConfig {
    /// Spaces needed to advance from `col` to the next tab stop (`1..=width`).
    pub fn spaces_to_next_stop(self, col: usize) -> usize {
        let w = self.width.max(1) as usize;
        w - (col % w)
    }

    /// Full single-level indent unit (`"    "` or `"\t"`).
    pub fn unit(self) -> String {
        if self.insert_spaces {
            " ".repeat(self.width.max(1) as usize)
        } else {
            "\t".to_owned()
        }
    }

    /// Inline indent string at `col` (spaces to next tab stop, or `"\t"` in tab mode).
    pub fn inline_at(self, col: usize) -> String {
        if self.insert_spaces {
            " ".repeat(self.spaces_to_next_stop(col))
        } else {
            "\t".to_owned()
        }
    }
}

/// Leading whitespace prefix (`' '` and `'\t'` only) of `line` up to char column `max_col`.
pub fn leading_whitespace(line: &str, max_col: usize) -> &str {
    let mut end_byte = 0;
    for (col, (byte_idx, ch)) in line.char_indices().enumerate() {
        if col >= max_col || (ch != ' ' && ch != '\t') {
            break;
        }
        end_byte = byte_idx + ch.len_utf8();
    }
    &line[..end_byte]
}

/// Compute the ordered `(start, end)` bounds of a selection.
fn ordered(cursor: TextSelection) -> (TextPos, TextPos) {
    let Some(sel) = cursor.selection else {
        return (cursor.position, cursor.position);
    };
    if (sel.line, sel.column) <= (cursor.position.line, cursor.position.column) {
        (sel, cursor.position)
    } else {
        (cursor.position, sel)
    }
}

/// Inclusive `(first_line, last_line)` covered by a multi-line or cursor selection.
/// Excludes a trailing line when the selection ends at column 0 of that line.
pub fn covered_lines(cursor: TextSelection) -> (usize, usize) {
    let (start, end) = ordered(cursor);
    let last = if end.line > start.line && end.column == 0 {
        end.line - 1
    } else {
        end.line
    };
    (start.line, last)
}

/// Split `text` into `(content, ending)` pairs while preserving each line's exact ending.
fn split_lines_preserving_endings(text: &str) -> Vec<(&str, &str)> {
    if text.is_empty() {
        return vec![("", "")];
    }
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
            lines.push((&text[start..i], &text[i..i + 2]));
            i += 2;
            start = i;
        } else if bytes[i] == b'\n' || bytes[i] == b'\r' {
            lines.push((&text[start..i], &text[i..i + 1]));
            i += 1;
            start = i;
        } else {
            i += 1;
        }
    }
    // Always preserve a trailing empty line after a final newline (matches editor line count).
    lines.push((&text[start..], ""));
    lines
}

/// Convert a char column to a safe byte index within `s`, clamped to `s.len()`.
fn char_to_byte(s: &str, col: usize) -> usize {
    s.char_indices()
        .nth(col)
        .map_or(s.len(), |(byte_idx, _)| byte_idx)
}

/// Indent at the cursor/selection:
/// - Collapsed cursor: insert spaces to next tab stop (or `\t` in Tab mode).
/// - Single-line selection: replace selection with the indent string at selection start.
/// - Multi-line selection: prefix each covered line with one indent unit.
pub fn indent_text(text: &str, cursor: TextSelection, cfg: IndentConfig) -> IndentResult {
    let (start, end) = ordered(cursor);
    if start.line == end.line {
        let mut lines = split_lines_preserving_endings(text);
        let line_idx = start.line.min(lines.len() - 1);
        let (line_body, ending) = lines[line_idx];
        let s_byte = char_to_byte(line_body, start.column);
        let e_byte = char_to_byte(line_body, end.column);
        let insert = cfg.inline_at(start.column);
        let insert_chars = insert.chars().count();

        let mut updated_line = String::with_capacity(line_body.len() + insert.len());
        updated_line.push_str(&line_body[..s_byte]);
        updated_line.push_str(&insert);
        updated_line.push_str(&line_body[e_byte..]);

        let mut out = String::with_capacity(text.len() + insert.len());
        for (i, (body, eol)) in lines.drain(..).enumerate() {
            if i == line_idx {
                out.push_str(&updated_line);
                out.push_str(ending);
            } else {
                out.push_str(body);
                out.push_str(eol);
            }
        }
        let new_pos = TextPos {
            line: line_idx,
            column: start.column + insert_chars,
        };
        return IndentResult {
            text: out,
            cursor: TextSelection {
                position: new_pos,
                selection: None,
            },
            changed: true,
        };
    }

    let (first_line, last_line) = covered_lines(cursor);
    let prefix = cfg.unit();
    let prefix_chars = prefix.chars().count();
    let lines = split_lines_preserving_endings(text);
    let mut out = String::with_capacity(text.len() + (last_line - first_line + 1) * prefix.len());
    for (i, (body, eol)) in lines.into_iter().enumerate() {
        if i >= first_line && i <= last_line {
            out.push_str(&prefix);
        }
        out.push_str(body);
        out.push_str(eol);
    }

    let shift = |pos: TextPos| {
        if pos.line >= first_line && pos.line <= last_line {
            TextPos {
                line: pos.line,
                column: pos.column + prefix_chars,
            }
        } else {
            pos
        }
    };
    IndentResult {
        text: out,
        cursor: TextSelection {
            position: shift(cursor.position),
            selection: cursor.selection.map(shift),
        },
        changed: true,
    }
}

/// Remove either one leading `\t` or up to `width` leading `' '` characters from `line`.
/// Returns `(bytes_removed, chars_removed)`.
pub fn strip_one_indent(line: &str, width: u8) -> (usize, usize) {
    if line.starts_with('\t') {
        return (1, 1);
    }
    let max = width.max(1) as usize;
    let spaces = line.bytes().take(max).take_while(|&b| b == b' ').count();
    (spaces, spaces)
}

/// Outdent the current line or all covered lines of a selection.
/// Removes either one leading `\t` or up to `cfg.width` leading spaces per line.
pub fn unindent_text(text: &str, cursor: TextSelection, cfg: IndentConfig) -> IndentResult {
    let (first_line, last_line) = covered_lines(cursor);
    let lines = split_lines_preserving_endings(text);
    let mut removed_by_line = vec![0usize; lines.len()];
    let mut changed = false;
    let mut out = String::with_capacity(text.len());

    for (i, (body, eol)) in lines.into_iter().enumerate() {
        if i >= first_line && i <= last_line {
            let (rm_bytes, rm_chars) = strip_one_indent(body, cfg.width);
            if rm_bytes > 0 {
                changed = true;
                removed_by_line[i] = rm_chars;
            }
            out.push_str(&body[rm_bytes..]);
        } else {
            out.push_str(body);
        }
        out.push_str(eol);
    }

    if !changed {
        return IndentResult {
            text: out,
            cursor,
            changed: false,
        };
    }

    let shift = |pos: TextPos| {
        let rm = removed_by_line.get(pos.line).copied().unwrap_or(0);
        TextPos {
            line: pos.line,
            column: pos.column.saturating_sub(rm),
        }
    };
    IndentResult {
        text: out,
        cursor: TextSelection {
            position: shift(cursor.position),
            selection: cursor.selection.map(shift),
        },
        changed: true,
    }
}
