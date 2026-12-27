//! Viewport-only search match highlighter implementing iced's [`Highlighter`] trait.
//!
//! When search highlighting is inactive (`None`), `current_line()` returns `usize::MAX`
//! so `iced_graphics` performs zero per-line work.

use std::ops::Range;

use iced::{Color, Font, Theme};
use iced_graphics::core::text::highlighter::{self, Highlighter};
use regex_lite::Regex;

use crate::core::search::SearchOptions;

/// Highlight token emitted for matching spans within a visible line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchHighlight {
    Match,
}

/// Settings driving [`SearchHighlighter`].
pub type Settings = Option<SearchOptions>;

/// Stateless-per-line highlighter that colors matches on visible lines only.
#[derive(Debug, Default)]
pub struct SearchHighlighter {
    settings: Settings,
    regex: Option<Regex>,
    current_line: usize,
}

impl SearchHighlighter {
    /// Convert a [`MatchHighlight`] token into an iced text format.
    pub fn to_format(highlight: &MatchHighlight, _theme: &Theme) -> highlighter::Format<Font> {
        match highlight {
            MatchHighlight::Match => highlighter::Format {
                color: Some(Color::from_rgb8(0xFF, 0xC8, 0x57)),
                font: Some(Font {
                    weight: iced::font::Weight::Bold,
                    ..Font::MONOSPACE
                }),
            },
        }
    }

    fn recompile(&mut self) {
        self.regex = self
            .settings
            .as_ref()
            .and_then(|opts| opts.compile().ok().flatten());
        // Reset so visible lines are re-highlighted; `iced_graphics` only touches visible lines.
        self.current_line = 0;
    }
}

impl Highlighter for SearchHighlighter {
    type Settings = Settings;
    type Highlight = MatchHighlight;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, MatchHighlight)>;

    fn new(settings: &Self::Settings) -> Self {
        let mut h = Self {
            settings: settings.clone(),
            regex: None,
            current_line: usize::MAX,
        };
        if settings.is_some() {
            h.recompile();
        }
        h
    }

    fn update(&mut self, new_settings: &Self::Settings) {
        if &self.settings != new_settings {
            self.settings = new_settings.clone();
            self.recompile();
        }
    }

    fn change_line(&mut self, line: usize) {
        if self.regex.is_some() && line < self.current_line {
            self.current_line = line;
        }
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        self.current_line = self.current_line.saturating_add(1);
        let Some(re) = &self.regex else {
            return Vec::new().into_iter();
        };
        let ranges: Vec<_> = re
            .find_iter(line)
            .filter(|m| m.start() != m.end())
            .map(|m| (m.start()..m.end(), MatchHighlight::Match))
            .collect();
        ranges.into_iter()
    }

    fn current_line(&self) -> usize {
        if self.settings.is_none() && self.current_line == usize::MAX {
            usize::MAX
        } else {
            self.current_line
        }
    }
}
