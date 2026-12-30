//! Pure, GUI-agnostic Tree-sitter syntax highlighting engine (`F5.1`–`F5.3`, `F5.5`).
//!
//! Enforces strict `R1` memory rules:
//! - Zero grammars or queries loaded at startup (`R1.2.4`).
//! - Only the active tab holds a [`tree_sitter::Tree`] (for files `<= 256 KB`), updated
//!   incrementally via [`EditDelta`] (`F5.2`).
//! - Larger files (`> 256 KB`) use zero-persistent-AST viewport-windowed parsing (`F5.5`).

pub mod highlight;
pub mod line_index;
pub mod registry;
pub mod session;
pub mod theme;

pub use highlight::{HighlightKind, compose_line_highlights, highlight_window};
pub use line_index::EditDelta;
pub use registry::{
    CompiledSyntax, MAX_LOADED_GRAMMARS, MAX_QUERY_BYTES, MAX_UNAVAILABLE_PACKS, SyntaxRegistry,
    load_pack_syntax,
};
pub use session::{FULL_PARSE_MAX_BYTES, SyntaxSession, SyntaxSnapshot, VIEWPORT_MARGIN_LINES};
pub use theme::{SyntaxToken, TokenStyle};
