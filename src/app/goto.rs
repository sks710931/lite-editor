//! Go to Line (`Ctrl+G`) UI state and focus/jump actions.

use iced::Task;
use iced::widget::operation;
use iced::widget::text_editor::{Cursor, Position};

use super::{Editor, Message};
use crate::core::goto;

/// Widget id for the Go to Line text input.
pub const GOTO_INPUT_ID: &str = "goto-line-input";
/// Widget id for the main text editor.
pub const EDITOR_INPUT_ID: &str = "main-editor";

/// Ephemeral state for the inline Go to Line bar.
#[derive(Debug, Default)]
pub struct GotoState {
    pub open: bool,
    pub input: String,
    pub error: Option<&'static str>,
}

impl Editor {
    /// Open (or re-focus and select all in) the inline Go to Line bar.
    pub(super) fn open_goto(&mut self) -> Task<Message> {
        self.find.open = false;
        self.find.error = None;
        self.goto.error = None;
        if self.goto.open {
            return Task::batch([
                operation::focus(GOTO_INPUT_ID),
                operation::select_all(GOTO_INPUT_ID),
            ]);
        }
        self.goto.open = true;
        self.goto.input.clear();
        operation::focus(GOTO_INPUT_ID)
    }

    /// Close the Go to Line bar and return focus to the editor.
    pub(super) fn close_goto(&mut self) -> Task<Message> {
        self.goto.open = false;
        self.goto.input.clear();
        self.goto.error = None;
        operation::focus(EDITOR_INPUT_ID)
    }

    /// Parse the Go to Line input, jump the cursor (clearing selection), and close the bar.
    pub(super) fn submit_goto(&mut self) -> Task<Message> {
        let line_count = self.content.line_count();
        let target = match goto::parse_target(&self.goto.input, line_count) {
            Ok(t) => t,
            Err(msg) => {
                self.goto.error = Some(msg);
                return operation::focus(GOTO_INPUT_ID);
            }
        };

        let col_bytes = self
            .content
            .line(target.line)
            .map(|l| goto::resolve_byte_column(&l.text, target.column_chars))
            .unwrap_or(0);

        self.content.move_to(Cursor {
            position: Position {
                line: target.line,
                column: col_bytes,
            },
            selection: None,
        });
        self.active_tab_mut()
            .history
            .observe(&iced::widget::text_editor::Action::Move(
                iced::widget::text_editor::Motion::Home,
            ));
        self.close_goto()
    }
}
