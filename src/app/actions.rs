//! Command dispatch (File / Edit / About) and undo-tracked edit helpers.

use iced::Task;
use iced::widget::text_editor::{self, Action, Edit};
use rfd::{MessageButtons, MessageLevel};

use super::{Editor, Message, Pending};
use crate::config::Settings;
use crate::core::commands::{self, Command};
use crate::core::history::{self, Snapshot};

impl Editor {
    pub(super) fn command(&mut self, cmd: Command) -> Task<Message> {
        // Native dialogs are modal; ignore commands that would stack another one.
        if self.dialog_open {
            return Task::none();
        }
        match cmd {
            Command::NewFile | Command::CloseFile => self.guard(Pending::NewFile),
            Command::OpenFile => {
                self.dialog_open = true;
                let d = self.file_dialog("Open File");
                Task::perform(
                    async move { d.pick_file().await.map(|h| h.path().to_path_buf()) },
                    Message::FilePicked,
                )
            }
            Command::OpenFolder => {
                self.dialog_open = true;
                let d = self.file_dialog("Open Folder");
                Task::perform(
                    async move { d.pick_folder().await.map(|h| h.path().to_path_buf()) },
                    Message::FolderPicked,
                )
            }
            Command::Save => self.save(),
            Command::SaveAs => self.save_as_dialog(),
            Command::CloseFolder => {
                self.explorer = None;
                Task::none()
            }
            Command::Exit => self.guard(Pending::Exit),
            Command::Undo => {
                if self.history.can_undo() {
                    let current = (self.content.text(), self.content.cursor());
                    if let Some(snap) = self.history.undo(current) {
                        self.restore(snap);
                    }
                }
                Task::none()
            }
            Command::Redo => {
                if self.history.can_redo() {
                    let current = (self.content.text(), self.content.cursor());
                    if let Some(snap) = self.history.redo(current) {
                        self.restore(snap);
                    }
                }
                Task::none()
            }
            Command::Cut => match self.content.selection() {
                Some(sel) => {
                    self.apply_edit(Edit::Delete);
                    iced::clipboard::write(sel)
                }
                None => Task::none(),
            },
            Command::Copy => match self.content.selection() {
                Some(sel) => iced::clipboard::write(sel),
                None => Task::none(),
            },
            Command::Paste => iced::clipboard::read().map(Message::PasteText),
            Command::SelectAll => {
                self.history.observe(&Action::SelectAll);
                self.content.perform(Action::SelectAll);
                Task::none()
            }
            Command::Shortcuts => {
                self.dialog_open = true;
                let d = self.message_dialog(
                    MessageLevel::Info,
                    "Keyboard Shortcuts",
                    commands::shortcuts_text(),
                    MessageButtons::Ok,
                );
                Task::perform(async move { d.show().await }, |_| Message::DialogClosed)
            }
            Command::About => {
                self.dialog_open = true;
                let d = self.message_dialog(
                    MessageLevel::Info,
                    "About Lite Editor",
                    self.about_body(),
                    MessageButtons::Ok,
                );
                Task::perform(async move { d.show().await }, |_| Message::DialogClosed)
            }
        }
    }

    /// Apply an edit, recording undo history first.
    pub(super) fn apply_edit(&mut self, edit: Edit) {
        let Self {
            history, content, ..
        } = self;
        history.before_edit(&edit, || (content.text(), content.cursor()));
        content.perform(Action::Edit(edit));
        if history.too_large {
            self.status = Some(format!(
                "Undo is off for files over {} MB",
                history::MAX_HISTORY_BYTES / (1024 * 1024),
            ));
        }
    }

    fn restore(&mut self, snap: Snapshot) {
        self.content = text_editor::Content::with_text(&snap.text);
        self.content.move_to(snap.cursor);
    }

    fn about_body(&self) -> String {
        format!(
            "Lite Editor {}\n\nA lightweight native code editor for Windows.\nBuilt with Rust and iced 0.14.\n\nRenderer: {}\nSettings: {}",
            env!("CARGO_PKG_VERSION"),
            self.active_renderer.description(),
            Settings::path()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "unavailable".into()),
        )
    }
}
