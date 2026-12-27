//! Pure search and replace engine backed by `regex-lite`.
//!
//! All stored match ranges are capped at [`MAX_MATCHES`] to keep memory bounded
//! (`Requirements.md` R1.2.8). [`replace_all`] streams over the entire document
//! in a single pass regardless of the display cap.

use std::borrow::Cow;

use regex_lite::{NoExpand, Regex, RegexBuilder};

/// Maximum number of match ranges cached for navigation and `N of M` counts.
pub const MAX_MATCHES: usize = 10_000;
/// Files up to this size re-run search live as the user types; larger files
/// refresh on Enter, F3, option toggles, or Replace to stay responsive.
pub const LIVE_SEARCH_MAX_BYTES: usize = 2 * 1024 * 1024;

/// User-configured search query and flags.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SearchOptions {
    pub query: String,
    pub match_case: bool,
    pub whole_word: bool,
    pub use_regex: bool,
}

impl SearchOptions {
    /// Compile the search options into a `Regex`, or `Ok(None)` when the query is empty.
    pub fn compile(&self) -> Result<Option<Regex>, String> {
        if self.query.is_empty() {
            return Ok(None);
        }
        let core = if self.use_regex {
            Cow::Borrowed(self.query.as_str())
        } else {
            Cow::Owned(regex_lite::escape(&self.query))
        };
        let pattern = if self.whole_word {
            format!(r"\b(?:{core})\b")
        } else {
            core.into_owned()
        };
        RegexBuilder::new(&pattern)
            .case_insensitive(!self.match_case)
            .build()
            .map(Some)
            .map_err(|e| format!("Invalid regex: {}", short_regex_err(&e)))
    }
}

/// One match located in a document using UTF-8 byte offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchMatch {
    pub start_line: usize,
    pub start_col: usize,
    pub end_line: usize,
    pub end_col: usize,
    pub start_byte: usize,
    pub end_byte: usize,
}

/// Bounded list of matches found in a document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchResults {
    pub matches: Vec<SearchMatch>,
    /// True when more than [`MAX_MATCHES`] matches exist in the document.
    pub truncated: bool,
}

impl SearchResults {
    /// Compact status label for the Find bar (e.g. `3 of 42`, `10,000+`, `No results`).
    pub fn count_label(&self, active: Option<usize>) -> String {
        if self.matches.is_empty() {
            return "No results".into();
        }
        let total = if self.truncated {
            format!("{}+", format_count(self.matches.len()))
        } else {
            format_count(self.matches.len())
        };
        match active {
            Some(i) => format!("{} of {total}", format_count(i + 1)),
            None => format!("{total} results"),
        }
    }
}

/// Find up to [`MAX_MATCHES`] matches in `text`.
pub fn find_all(text: &str, opts: &SearchOptions) -> Result<SearchResults, String> {
    let Some(re) = opts.compile()? else {
        return Ok(SearchResults::default());
    };

    let bytes = text.as_bytes();
    let mut matches = Vec::new();
    let mut truncated = false;

    let mut scan_pos = 0usize;
    let mut line = 0usize;
    let mut line_start = 0usize;

    for m in re.find_iter(text) {
        if m.start() == m.end() {
            continue;
        }
        if matches.len() >= MAX_MATCHES {
            truncated = true;
            break;
        }

        advance_lines(bytes, scan_pos, m.start(), &mut line, &mut line_start);
        let start_line = line;
        let start_col = m.start() - line_start;

        advance_lines(bytes, m.start(), m.end(), &mut line, &mut line_start);
        let end_line = line;
        let end_col = m.end() - line_start;
        scan_pos = m.end();

        matches.push(SearchMatch {
            start_line,
            start_col,
            end_line,
            end_col,
            start_byte: m.start(),
            end_byte: m.end(),
        });
    }

    Ok(SearchResults { matches, truncated })
}

/// Find the index of the first match starting at or after `byte_offset`, wrapping to `0`.
pub fn find_next_index(matches: &[SearchMatch], byte_offset: usize) -> Option<usize> {
    if matches.is_empty() {
        return None;
    }
    Some(
        matches
            .iter()
            .position(|m| m.start_byte >= byte_offset)
            .unwrap_or(0),
    )
}

/// Find the index of the last match starting strictly before `byte_offset`, wrapping to the end.
pub fn find_prev_index(matches: &[SearchMatch], byte_offset: usize) -> Option<usize> {
    if matches.is_empty() {
        return None;
    }
    Some(
        matches
            .iter()
            .rposition(|m| m.start_byte < byte_offset)
            .unwrap_or(matches.len() - 1),
    )
}

/// Convert a `(line, byte_col)` position to a document byte offset (clamped to bounds).
pub fn line_col_to_byte(text: &str, target_line: usize, target_col: usize) -> usize {
    let bytes = text.as_bytes();
    let mut line = 0usize;
    let mut line_start = 0usize;
    let mut i = 0usize;
    while i < bytes.len() && line < target_line {
        if bytes[i] == b'\n' {
            line += 1;
            line_start = i + 1;
        }
        i += 1;
    }
    let line_end = bytes[line_start..]
        .iter()
        .position(|&b| b == b'\n' || b == b'\r')
        .map_or(bytes.len(), |rel| line_start + rel);
    let max_col = line_end.saturating_sub(line_start);
    let raw = line_start + target_col.min(max_col);
    snap_char_boundary(text, raw)
}

/// Replace a single match range in `text`, returning `(new_text, replacement_end_byte)`.
pub fn replace_one(
    text: &str,
    m: &SearchMatch,
    replacement: &str,
    opts: &SearchOptions,
) -> Result<(String, usize), String> {
    let Some(re) = opts.compile()? else {
        return Ok((text.to_owned(), m.start_byte));
    };
    let slice = text.get(m.start_byte..m.end_byte).unwrap_or_default();
    let replaced = if opts.use_regex {
        re.replace(slice, replacement)
    } else {
        re.replace(slice, NoExpand(replacement))
    };
    let mut out = String::with_capacity(text.len() - slice.len() + replaced.len());
    out.push_str(&text[..m.start_byte]);
    out.push_str(&replaced);
    let end_byte = out.len();
    out.push_str(&text[m.end_byte..]);
    Ok((out, end_byte))
}

/// Replace every match in the entire document in a single streaming pass (no 10k cap).
/// Returns `(new_text, replaced_count)`.
pub fn replace_all(
    text: &str,
    opts: &SearchOptions,
    replacement: &str,
) -> Result<(String, usize), String> {
    let Some(re) = opts.compile()? else {
        return Ok((text.to_owned(), 0));
    };
    let mut count = 0usize;
    let out = if opts.use_regex {
        re.replace_all(text, |caps: &regex_lite::Captures<'_>| {
            count += 1;
            let mut dst = String::new();
            caps.expand(replacement, &mut dst);
            dst
        })
    } else {
        re.replace_all(text, |_: &regex_lite::Captures<'_>| {
            count += 1;
            replacement
        })
    };
    Ok((out.into_owned(), count))
}

fn advance_lines(bytes: &[u8], from: usize, to: usize, line: &mut usize, line_start: &mut usize) {
    for (rel, &b) in bytes[from..to].iter().enumerate() {
        if b == b'\n' {
            *line += 1;
            *line_start = from + rel + 1;
        }
    }
}

fn snap_char_boundary(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn format_count(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn short_regex_err(err: &regex_lite::Error) -> String {
    let s = err.to_string();
    s.lines().last().unwrap_or(&s).trim().to_owned()
}
