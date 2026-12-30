//! Hybrid active-tab Tree-sitter session (`F5.2`, `F5.5`, `R1.1`).
//!
//! - Files `<= FULL_PARSE_MAX_BYTES` (`256 KB`, ~7,500 lines): maintain a full-document
//!   [`Tree`] on the active tab only, updated incrementally via [`Tree::edit`] + [`InputEdit`].
//! - Files `> FULL_PARSE_MAX_BYTES` (e.g. `1mb.rs`, `10mb.rs`, `50mb.rs`): hold zero full-file
//!   AST in memory (`0 MB`) and parse only the visible `viewport ± VIEWPORT_MARGIN_LINES` slice,
//!   preventing multi-megabyte Tree-sitter GLR subtree allocations (`R1.1`, `F5.5`).

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;

use tree_sitter::{InputEdit, Parser, Point, Tree};

use super::highlight::highlight_window;
use super::line_index::{EditDelta, LineIndex, estimate_bytes, parse_lines};
use super::registry::{CompiledSyntax, SyntaxRegistry};
use super::theme::SyntaxToken;
use crate::plugins::LanguagePack;

/// Files up to 256 KB (~7,500 lines) keep an incremental full-document [`Tree`]; larger
/// files use viewport-windowed parsing so AST memory never scales to tens of MB (`F5.5`).
pub const FULL_PARSE_MAX_BYTES: usize = 256 * 1024;
/// Extra context lines parsed/queried above and below the visible viewport (`F5.2`).
pub const VIEWPORT_MARGIN_LINES: usize = 32;

/// Immutable, `O(1)`-comparable snapshot shared with the UI highlighter.
#[derive(Debug, Clone, Default)]
pub struct SyntaxSnapshot {
    revision: u64,
    mode: SnapshotMode,
}

/// Drop order note: `tree` is declared before `compiled` so any `TSTree` referencing the
/// grammar drops before `CompiledSyntax` unloads `grammar.dll` via `FreeLibrary`.
#[derive(Debug, Clone, Default)]
enum SnapshotMode {
    #[default]
    Disabled,
    Full {
        tree: Tree,
        compiled: Arc<CompiledSyntax>,
    },
    Windowed {
        compiled: Arc<CompiledSyntax>,
    },
}

impl PartialEq for SyntaxSnapshot {
    fn eq(&self, other: &Self) -> bool {
        self.revision == other.revision
            && matches!(
                (&self.mode, &other.mode),
                (SnapshotMode::Disabled, SnapshotMode::Disabled)
                    | (SnapshotMode::Full { .. }, SnapshotMode::Full { .. })
                    | (SnapshotMode::Windowed { .. }, SnapshotMode::Windowed { .. })
            )
    }
}

impl Eq for SyntaxSnapshot {}

impl SyntaxSnapshot {
    /// Whether Tree-sitter syntax highlighting is active for this document.
    pub fn is_active(&self) -> bool {
        !matches!(self.mode, SnapshotMode::Disabled)
    }

    /// True when the active document exceeds [`FULL_PARSE_MAX_BYTES`] and uses windowed parsing.
    pub fn is_windowed(&self) -> bool {
        matches!(self.mode, SnapshotMode::Windowed { .. })
    }

    /// Revision counter bumped on every document switch, edit, or toggle.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Highlight `[start_line .. start_line + lines.len())` using either the incremental
    /// full-document [`Tree`] or a fast transient parse of the viewport window (`> 2 MB`).
    pub fn highlight_lines(
        &self,
        start_line: usize,
        lines: &[&str],
    ) -> Vec<Vec<(Range<usize>, SyntaxToken)>> {
        if lines.is_empty() {
            return Vec::new();
        }
        match &self.mode {
            SnapshotMode::Disabled => vec![Vec::new(); lines.len()],
            SnapshotMode::Full { tree, compiled } => {
                highlight_window(compiled, tree, start_line, lines)
            }
            SnapshotMode::Windowed { compiled } => {
                let Some(window_tree) = parse_lines(&compiled.language, lines, None) else {
                    return vec![Vec::new(); lines.len()];
                };
                highlight_window(compiled, &window_tree, 0, lines)
            }
        }
    }
}

enum ActiveState {
    Disabled,
    Full {
        tree: Tree,
        compiled: Arc<CompiledSyntax>,
        index: LineIndex,
    },
    Windowed {
        compiled: Arc<CompiledSyntax>,
    },
}

/// Active-document syntax session owning the lazy [`SyntaxRegistry`] and incremental [`Tree`].
pub struct SyntaxSession {
    pub registry: SyntaxRegistry,
    parser: Option<Parser>,
    state: ActiveState,
    revision: u64,
}

impl Default for SyntaxSession {
    fn default() -> Self {
        Self::new()
    }
}

impl SyntaxSession {
    /// Create an idle session with zero grammars or parsers allocated (`R1.2.4`).
    pub fn new() -> Self {
        Self {
            registry: SyntaxRegistry::new(),
            parser: None,
            state: ActiveState::Disabled,
            revision: 0,
        }
    }

    /// Drop any active [`Tree`] (e.g. when switching to a plain-text tab or disabling highlighting).
    pub fn clear(&mut self) {
        if !matches!(self.state, ActiveState::Disabled) {
            self.state = ActiveState::Disabled;
            self.bump_revision();
        }
    }

    /// Snapshot the current highlight state (`O(1)` atomic refcount clone on [`Tree`]).
    pub fn snapshot(&self) -> SyntaxSnapshot {
        let mode = match &self.state {
            ActiveState::Disabled => SnapshotMode::Disabled,
            ActiveState::Full { tree, compiled, .. } => SnapshotMode::Full {
                tree: tree.clone(),
                compiled: Arc::clone(compiled),
            },
            ActiveState::Windowed { compiled } => SnapshotMode::Windowed {
                compiled: Arc::clone(compiled),
            },
        };
        SyntaxSnapshot {
            revision: self.revision,
            mode,
        }
    }

    /// Parse (or switch to windowed mode for `> 256 KB`) the active buffer using `pack`'s
    /// external `grammar.dll` and `highlights.scm` without allocating a full-document `String`.
    pub fn sync_document<'a>(
        &mut self,
        pack: Option<&LanguagePack>,
        enabled: bool,
        line_count: usize,
        line_at: impl Fn(usize) -> Option<Cow<'a, str>>,
    ) {
        if !enabled {
            self.clear();
            return;
        }
        let Some(pack) = pack else {
            self.clear();
            return;
        };
        let Some(compiled) = self.registry.get_or_load(pack) else {
            self.clear();
            return;
        };

        let approx_bytes = estimate_bytes(line_count, &line_at);
        if approx_bytes > FULL_PARSE_MAX_BYTES {
            self.state = ActiveState::Windowed { compiled };
            self.bump_revision();
            return;
        }

        let index = LineIndex::build(line_count, &line_at);
        let Some(tree) = self.parse_from_accessor(&compiled.language, line_count, &line_at, None)
        else {
            self.clear();
            return;
        };
        self.state = ActiveState::Full {
            tree,
            compiled,
            index,
        };
        self.bump_revision();
    }

    /// Apply a single incremental [`EditDelta`] to the active [`Tree`] (`F5.2`).
    pub fn apply_incremental_edit<'a>(
        &mut self,
        delta: EditDelta,
        line_count: usize,
        line_at: impl Fn(usize) -> Option<Cow<'a, str>>,
    ) {
        let ActiveState::Full {
            tree,
            compiled,
            index,
        } = &mut self.state
        else {
            if matches!(self.state, ActiveState::Windowed { .. }) {
                self.bump_revision();
            }
            return;
        };

        let start_byte = index.point_to_byte(delta.start);
        let old_end_byte = start_byte.saturating_add(delta.deleted_bytes);
        let new_end_byte = start_byte.saturating_add(delta.inserted_bytes);

        let new_total = index
            .total_bytes
            .saturating_sub(delta.deleted_bytes)
            .saturating_add(delta.inserted_bytes);
        if new_total > FULL_PARSE_MAX_BYTES {
            let compiled = Arc::clone(compiled);
            self.state = ActiveState::Windowed { compiled };
            self.bump_revision();
            return;
        }

        tree.edit(&InputEdit {
            start_byte,
            old_end_byte,
            new_end_byte,
            start_position: delta.start,
            old_end_position: delta.old_end,
            new_end_position: delta.new_end,
        });

        let compiled_clone = Arc::clone(compiled);
        let old_tree = tree.clone();
        let new_index = LineIndex::build(line_count, &line_at);
        if let Some(reparsed) = self.parse_from_accessor(
            &compiled_clone.language,
            line_count,
            &line_at,
            Some(&old_tree),
        ) {
            self.state = ActiveState::Full {
                tree: reparsed,
                compiled: compiled_clone,
                index: new_index,
            };
        }
        self.bump_revision();
    }

    fn parse_from_accessor<'a>(
        &mut self,
        language: &tree_sitter::Language,
        line_count: usize,
        line_at: &dyn Fn(usize) -> Option<Cow<'a, str>>,
        old_tree: Option<&Tree>,
    ) -> Option<Tree> {
        let parser = self.parser.get_or_insert_with(Parser::new);
        parser.set_language(language).ok()?;
        let count = line_count.max(1);
        parser.parse_with_options(
            &mut |_byte_offset: usize, pt: Point| -> Vec<u8> {
                if pt.row >= count {
                    return Vec::new();
                }
                if let Some(line) = line_at(pt.row) {
                    if pt.column < line.len() {
                        let rest = &line.as_bytes()[pt.column..];
                        let mut out = Vec::with_capacity(rest.len() + 1);
                        out.extend_from_slice(rest);
                        if pt.row + 1 < count {
                            out.push(b'\n');
                        }
                        return out;
                    } else if pt.column == line.len() && pt.row + 1 < count {
                        return vec![b'\n'];
                    }
                }
                Vec::new()
            },
            old_tree,
            None,
        )
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.wrapping_add(1);
    }
}
