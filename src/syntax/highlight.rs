//! Viewport-bounded Tree-sitter query execution, nested span splitting, and Find overlay (`F5.2`).

use std::ops::Range;

use regex_lite::Regex;
use streaming_iterator::StreamingIterator;
use tree_sitter::{Node, Point, QueryCursor, Tree};

use super::registry::CompiledSyntax;
use super::theme::SyntaxToken;

/// Final highlight token rendered on a visible line (syntax token or overlaid search match).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HighlightKind {
    Syntax(SyntaxToken),
    SearchMatch,
}

#[derive(Debug, Clone, Copy)]
struct RawSpan {
    start: usize,
    end: usize,
    token: SyntaxToken,
    node_len: usize,
    order: u32,
}

/// Execute `compiled.query` over `[start_line .. start_line + lines.len())` of `tree`
/// and return non-overlapping, UTF-8 char-boundary-aligned spans for each line in `lines`.
pub fn highlight_window(
    compiled: &CompiledSyntax,
    tree: &Tree,
    start_line: usize,
    lines: &[&str],
) -> Vec<Vec<(Range<usize>, SyntaxToken)>> {
    if lines.is_empty() {
        return Vec::new();
    }
    let end_line_excl = start_line + lines.len();
    let mut per_line_raw: Vec<Vec<RawSpan>> = vec![Vec::new(); lines.len()];

    let mut cursor = QueryCursor::new();
    cursor.set_point_range(Point::new(start_line, 0)..Point::new(end_line_excl, 0));

    let mut order: u32 = 0;
    let mut captures = cursor.captures(&compiled.query, tree.root_node(), |node: Node<'_>| {
        node_text_slice(node, start_line, lines).into_iter()
    });

    while let Some((mat, capture_ix)) = captures.next() {
        let cap = mat.captures()[*capture_ix];
        let Some(Some(token)) = compiled.capture_tokens.get(cap.index as usize).copied() else {
            continue;
        };
        let node = cap.node;
        let s_pt = node.start_position();
        let e_pt = node.end_position();
        let node_len = node.end_byte().saturating_sub(node.start_byte());
        if node_len == 0 {
            continue;
        }
        order = order.saturating_add(1);

        let first_row = s_pt.row.max(start_line);
        let last_row = e_pt.row.min(end_line_excl.saturating_sub(1));
        if first_row > last_row {
            continue;
        }

        for row in first_row..=last_row {
            let rel = row - start_line;
            let line_str = lines[rel];
            let line_len = line_str.len();
            let raw_s = if row == s_pt.row {
                s_pt.column.min(line_len)
            } else {
                0
            };
            let raw_e = if row == e_pt.row {
                e_pt.column.min(line_len)
            } else {
                line_len
            };
            let s = clamp_char_floor(line_str, raw_s);
            let e = clamp_char_floor(line_str, raw_e);
            if s < e {
                per_line_raw[rel].push(RawSpan {
                    start: s,
                    end: e,
                    token,
                    node_len,
                    order,
                });
            }
        }
    }

    per_line_raw
        .into_iter()
        .map(|raw| flatten_line_spans(&raw))
        .collect()
}

/// Overlay `Ctrl+F` regex matches on top of base `syntax_spans` for a single line,
/// splitting partially covered syntax tokens so match characters stand out cleanly.
pub fn compose_line_highlights(
    syntax_spans: &[(Range<usize>, SyntaxToken)],
    line_text: &str,
    search_regex: Option<&Regex>,
) -> Vec<(Range<usize>, HighlightKind)> {
    let match_ranges: Vec<Range<usize>> = match search_regex {
        Some(re) => re
            .find_iter(line_text)
            .filter(|m| m.start() < m.end())
            .map(|m| m.start()..m.end())
            .collect(),
        None => Vec::new(),
    };

    if match_ranges.is_empty() {
        return syntax_spans
            .iter()
            .map(|(r, tok)| (r.clone(), HighlightKind::Syntax(*tok)))
            .collect();
    }
    if syntax_spans.is_empty() {
        return match_ranges
            .into_iter()
            .map(|r| (r, HighlightKind::SearchMatch))
            .collect();
    }

    let mut out = Vec::with_capacity(syntax_spans.len() + match_ranges.len());
    let mut syn_ix = 0usize;

    for m in match_ranges {
        while syn_ix < syntax_spans.len() && syntax_spans[syn_ix].0.end <= m.start {
            let (ref r, tok) = syntax_spans[syn_ix];
            out.push((r.clone(), HighlightKind::Syntax(tok)));
            syn_ix += 1;
        }
        if syn_ix < syntax_spans.len() && syntax_spans[syn_ix].0.start < m.start {
            let tok = syntax_spans[syn_ix].1;
            out.push((
                syntax_spans[syn_ix].0.start..m.start,
                HighlightKind::Syntax(tok),
            ));
        }
        out.push((m.clone(), HighlightKind::SearchMatch));

        while syn_ix < syntax_spans.len() && syntax_spans[syn_ix].0.end <= m.end {
            syn_ix += 1;
        }
    }

    if syn_ix < syntax_spans.len() {
        let last_end = out.last().map(|(r, _)| r.end).unwrap_or(0);
        let (ref first_r, first_tok) = syntax_spans[syn_ix];
        let start = first_r.start.max(last_end);
        if start < first_r.end {
            out.push((start..first_r.end, HighlightKind::Syntax(first_tok)));
        }
        for (r, tok) in &syntax_spans[syn_ix + 1..] {
            out.push((r.clone(), HighlightKind::Syntax(*tok)));
        }
    }

    out
}

fn node_text_slice<'a>(node: Node<'_>, start_line: usize, lines: &[&'a str]) -> Option<&'a [u8]> {
    let s = node.start_position();
    let e = node.end_position();
    if s.row != e.row || s.row < start_line {
        return None;
    }
    let line = *lines.get(s.row - start_line)?;
    let start = s.column.min(line.len());
    let end = e.column.min(line.len());
    (start <= end).then(|| &line.as_bytes()[start..end])
}

fn clamp_char_floor(s: &str, mut idx: usize) -> usize {
    idx = idx.min(s.len());
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

/// Resolve potentially overlapping captures on a single line into sorted, disjoint spans.
///
/// Innermost AST nodes (`smaller node_len`) win over enclosing nodes (e.g. `@escape` inside
/// `@string`); equal-length captures break ties by specificity and later query pattern order.
fn flatten_line_spans(raw: &[RawSpan]) -> Vec<(Range<usize>, SyntaxToken)> {
    if raw.is_empty() {
        return Vec::new();
    }
    if raw.len() == 1 {
        let s = raw[0];
        return vec![(s.start..s.end, s.token)];
    }

    let mut boundaries: Vec<usize> = Vec::with_capacity(raw.len() * 2);
    for s in raw {
        boundaries.push(s.start);
        boundaries.push(s.end);
    }
    boundaries.sort_unstable();
    boundaries.dedup();

    let mut merged: Vec<(Range<usize>, SyntaxToken)> = Vec::with_capacity(boundaries.len());
    for pair in boundaries.windows(2) {
        let (seg_s, seg_e) = (pair[0], pair[1]);
        let winner = raw
            .iter()
            .filter(|s| s.start <= seg_s && seg_e <= s.end)
            .max_by(|a, b| {
                b.node_len
                    .cmp(&a.node_len)
                    .then_with(|| a.token.specificity().cmp(&b.token.specificity()))
                    .then_with(|| a.order.cmp(&b.order))
            });
        if let Some(w) = winner {
            if let Some((last_r, last_tok)) = merged.last_mut()
                && *last_tok == w.token
                && last_r.end == seg_s
            {
                last_r.end = seg_e;
            } else {
                merged.push((seg_s..seg_e, w.token));
            }
        }
    }
    merged
}
