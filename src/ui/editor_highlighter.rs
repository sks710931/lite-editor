//! Unified viewport-only syntax + search-match highlighter implementing iced's [`Highlighter`].
//!
//! When both Tree-sitter syntax highlighting and `Ctrl+F` search are inactive, `current_line()`
//! returns `usize::MAX` so `iced_graphics` performs zero per-line work (`R1.2.5`).

use std::ops::Range;

use iced::{Color, Font, Theme};
use iced_graphics::core::text::highlighter::{self, Highlighter};
use iced_graphics::text::editor::{self as gfx_editor, HIGHLIGHTER_CLEAN_SENTINEL};
use regex_lite::Regex;

use crate::core::search::SearchOptions;
use crate::syntax::{HighlightKind, SyntaxSnapshot, SyntaxToken, compose_line_highlights};

/// Combined inputs driving [`EditorHighlighter`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EditorHighlightSettings {
    pub syntax: SyntaxSnapshot,
    pub search: Option<SearchOptions>,
}

/// Viewport highlighter composing Tree-sitter syntax spans with `Ctrl+F` search matches.
#[derive(Debug, Default)]
pub struct EditorHighlighter {
    settings: EditorHighlightSettings,
    search_regex: Option<Regex>,
    cached_revision: u64,
    cached_start: usize,
    cached_lines: Vec<Vec<(Range<usize>, SyntaxToken)>>,
    dirty_line: usize,
    line_cursor: usize,
}

impl EditorHighlighter {
    /// Convert a [`HighlightKind`] token into an iced text format.
    pub fn to_format(highlight: &HighlightKind, _theme: &Theme) -> highlighter::Format<Font> {
        match highlight {
            HighlightKind::SearchMatch => highlighter::Format {
                color: Some(Color::from_rgb8(0xFF, 0xC8, 0x57)),
                font: Some(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::MONOSPACE
                }),
            },
            HighlightKind::Syntax(token) => {
                let style = token.dark_style();
                let [r, g, b] = style.rgb;
                highlighter::Format {
                    color: Some(Color::from_rgb8(r, g, b)),
                    font: style.italic.then_some(Font {
                        style: iced::font::Style::Italic,
                        ..Font::MONOSPACE
                    }),
                }
            }
        }
    }

    fn is_active(&self) -> bool {
        self.settings.syntax.is_active() || self.search_regex.is_some()
    }

    fn recompile_search(&mut self) {
        self.search_regex = self
            .settings
            .search
            .as_ref()
            .and_then(|opts| opts.compile().ok().flatten());
    }

    fn syntax_spans_for_line(
        &mut self,
        target_line: usize,
        fallback_line: &str,
    ) -> &[(Range<usize>, SyntaxToken)] {
        if !self.settings.syntax.is_active() {
            return &[];
        }
        let rev = self.settings.syntax.revision();
        let in_cache = self.cached_revision == rev
            && target_line >= self.cached_start
            && target_line < self.cached_start + self.cached_lines.len();

        if !in_cache {
            let populated = gfx_editor::with_highlight_window(|win| {
                if win.lines.is_empty()
                    || target_line < win.start_line
                    || target_line >= win.start_line + win.lines.len()
                {
                    return false;
                }
                let refs: Vec<&str> = win.lines.iter().map(String::as_str).collect();
                self.cached_start = win.start_line;
                self.cached_lines = self.settings.syntax.highlight_lines(win.start_line, &refs);
                self.cached_revision = rev;
                true
            });

            if !populated {
                self.cached_start = target_line;
                self.cached_lines = self
                    .settings
                    .syntax
                    .highlight_lines(target_line, &[fallback_line]);
                self.cached_revision = 0;
            }
        }

        self.cached_lines
            .get(target_line.saturating_sub(self.cached_start))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

impl Highlighter for EditorHighlighter {
    type Settings = EditorHighlightSettings;
    type Highlight = HighlightKind;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, HighlightKind)>;

    fn new(settings: &Self::Settings) -> Self {
        let mut h = Self {
            settings: settings.clone(),
            search_regex: None,
            cached_revision: 0,
            cached_start: 0,
            cached_lines: Vec::new(),
            dirty_line: usize::MAX,
            line_cursor: 0,
        };
        if h.settings.search.is_some() {
            h.recompile_search();
        }
        if h.is_active() {
            h.dirty_line = 0;
        }
        h
    }

    fn update(&mut self, new_settings: &Self::Settings) {
        if &self.settings == new_settings {
            return;
        }
        let search_changed = self.settings.search != new_settings.search;
        let syntax_changed = self.settings.syntax != new_settings.syntax;
        self.settings = new_settings.clone();

        if search_changed {
            self.recompile_search();
        }
        if syntax_changed {
            self.cached_revision = 0;
            self.cached_lines = Vec::new();
        }
        self.dirty_line = if self.is_active() { 0 } else { usize::MAX };
        self.line_cursor = 0;
    }

    fn change_line(&mut self, line: usize) {
        if !self.is_active() {
            self.dirty_line = usize::MAX;
            return;
        }
        if line == HIGHLIGHTER_CLEAN_SENTINEL {
            self.dirty_line = HIGHLIGHTER_CLEAN_SENTINEL;
            return;
        }
        self.line_cursor = line;
        if line < self.dirty_line {
            self.dirty_line = line;
        }
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        let target_line = self.line_cursor;
        self.line_cursor = self.line_cursor.saturating_add(1);
        if !self.is_active() {
            return Vec::new().into_iter();
        }
        let search_re = self.search_regex.clone();
        let syntax_spans = self.syntax_spans_for_line(target_line, line);
        compose_line_highlights(syntax_spans, line, search_re.as_ref()).into_iter()
    }

    fn current_line(&self) -> usize {
        if !self.is_active() {
            usize::MAX
        } else {
            self.dirty_line
        }
    }
}
