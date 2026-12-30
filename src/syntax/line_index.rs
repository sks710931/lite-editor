//! Line-offset byte indexing and streaming line-slice parsing helpers for Tree-sitter (`F5.2`).

use std::borrow::Cow;

use tree_sitter::{Language, Parser, Point, Tree};

use super::session::FULL_PARSE_MAX_BYTES;

/// Byte and `(row, column)` description of a single buffer edit for incremental Tree-sitter reparse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditDelta {
    pub start: Point,
    pub old_end: Point,
    pub new_end: Point,
    pub deleted_bytes: usize,
    pub inserted_bytes: usize,
}

/// Compact line-start byte offset index for the active `<= 256 KB` document.
#[derive(Debug, Clone, Default)]
pub(super) struct LineIndex {
    starts: Vec<usize>,
    pub(super) total_bytes: usize,
}

impl LineIndex {
    pub(super) fn build<'a>(
        line_count: usize,
        line_at: &dyn Fn(usize) -> Option<Cow<'a, str>>,
    ) -> Self {
        let count = line_count.max(1);
        let mut starts = Vec::with_capacity(count);
        let mut offset = 0usize;
        for row in 0..count {
            starts.push(offset);
            let len = line_at(row).map(|l| l.len()).unwrap_or(0);
            offset += len;
            if row + 1 < count {
                offset += 1; // internal `\n` separator between logical lines
            }
        }
        Self {
            starts,
            total_bytes: offset,
        }
    }

    pub(super) fn point_to_byte(&self, pt: Point) -> usize {
        match self.starts.get(pt.row) {
            Some(&line_start) => (line_start + pt.column).min(self.total_bytes),
            None => self.total_bytes,
        }
    }
}

/// Estimate total UTF-8 byte count, stopping early once [`FULL_PARSE_MAX_BYTES`] is exceeded.
pub(super) fn estimate_bytes<'a>(
    line_count: usize,
    line_at: &dyn Fn(usize) -> Option<Cow<'a, str>>,
) -> usize {
    let mut total = 0usize;
    for row in 0..line_count {
        total = total.saturating_add(line_at(row).map(|l| l.len() + 1).unwrap_or(1));
        if total > FULL_PARSE_MAX_BYTES {
            return total;
        }
    }
    total
}

/// Parse a bounded `&[&str]` window without allocating a joined `String` (`> 256 KB` windowed mode).
pub(super) fn parse_lines(
    language: &Language,
    lines: &[&str],
    old_tree: Option<&Tree>,
) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(language).ok()?;
    let count = lines.len();
    parser.parse_with_options(
        &mut |_byte_offset: usize, pt: Point| -> &[u8] {
            if pt.row >= count {
                return &[];
            }
            let line = lines[pt.row];
            if pt.column < line.len() {
                &line.as_bytes()[pt.column..]
            } else if pt.column == line.len() && pt.row + 1 < count {
                b"\n"
            } else {
                &[]
            }
        },
        old_tree,
        None,
    )
}
