//! Message handling, document lifecycle, saving, and unsaved-changes prompts.

use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use iced::widget::text_editor::{self, Action, Edit};
use rfd::{MessageButtons, MessageDialogResult, MessageLevel};

use super::{Document, Editor, Message, Pending};
use crate::core::commands::Command;
use crate::core::file_io;
use crate::core::history::History;
use crate::platform::{menu, process};

impl Editor {
    pub(super) fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        self.sync_menu();
        task
    }

    fn sync_menu(&self) {
        menu::set_enabled(Command::Undo, self.history.can_undo());
        menu::set_enabled(Command::Redo, self.history.can_redo());
        menu::set_enabled(Command::CloseFolder, self.explorer.is_some());
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowReady(hwnd) => {
                self.hwnd = hwnd;
                match hwnd {
                    Some(h) => {
                        if let Err(e) = menu::install(h) {
                            self.status = Some(format!("Menu unavailable: {e}"));
                        }
                    }
                    None => self.status = Some("Menu unavailable: no window handle".into()),
                }
                Task::none()
            }
            Message::Command(cmd) => self.command(cmd),
            Message::CloseRequested => self.guard(Pending::Exit),
            Message::Edit(action) => {
                match action {
                    Action::Edit(edit) => self.apply_edit(edit),
                    other => {
                        self.history.observe(&other);
                        self.content.perform(other);
                    }
                }
                Task::none()
            }
            Message::FolderPicked(path) => {
                self.dialog_open = false;
                if let Some(path) = path {
                    self.set_folder(path);
                }
                Task::none()
            }
            Message::FilePicked(path) => {
                self.dialog_open = false;
                match path {
                    Some(path) => self.guard(Pending::OpenPath(path)),
                    None => Task::none(),
                }
            }
            Message::SaveAsPicked(path) => {
                self.dialog_open = false;
                match path {
                    Some(path) => self.save_to(path),
                    None => {
                        self.pending = None;
                        Task::none()
                    }
                }
            }
            Message::Confirm(result) => {
                self.dialog_open = false;
                match result {
                    MessageDialogResult::Yes => self.save(),
                    MessageDialogResult::No => match self.pending.take() {
                        Some(p) => self.run_pending(p),
                        None => Task::none(),
                    },
                    MessageDialogResult::Ok
                    | MessageDialogResult::Cancel
                    | MessageDialogResult::Custom(_) => {
                        self.pending = None;
                        Task::none()
                    }
                }
            }
            Message::DialogClosed => {
                self.dialog_open = false;
                Task::none()
            }
            Message::PasteText(text) => {
                if let Some(text) = text.filter(|t| !t.is_empty()) {
                    self.apply_edit(Edit::Paste(Arc::new(text)));
                }
                Task::none()
            }
            Message::ToggleDir(dir) => {
                if let Some(ex) = &mut self.explorer
                    && let Err(e) = ex.toggle(&dir)
                {
                    self.status = Some(format!("Could not read folder: {e}"));
                }
                Task::none()
            }
            Message::TreeScrolled(offset, height) => {
                self.tree_scroll = offset;
                self.tree_view_h = height;
                Task::none()
            }
            Message::TreeOpen(path) => {
                if self.doc.path.as_deref() == Some(path.as_path()) {
                    return Task::none();
                }
                self.guard(Pending::OpenPath(path))
            }
            Message::FileLoaded(result) => {
                match result {
                    Ok(loaded) => {
                        self.content = text_editor::Content::with_text(&loaded.text);
                        self.doc = Document {
                            path: Some(loaded.path),
                            bytes: loaded.bytes,
                            encoding: loaded.encoding,
                            line_ending: loaded.line_ending,
                            saved_line_ending: loaded.line_ending,
                        };
                        self.history = History::default();
                        self.status = loaded.lossy_decode.then(|| {
                            format!(
                                "Invalid {} bytes were replaced with \u{FFFD}",
                                loaded.encoding.label(),
                            )
                        });
                    }
                    Err(e) => self.status = Some(e),
                }
                Task::none()
            }
            Message::Saved(result, id, saved_eol) => match result {
                Ok((path, bytes)) => {
                    self.history.mark_saved_id(id);
                    self.status = Some(format!("Saved {}", path.display()));
                    self.doc.path = Some(path);
                    self.doc.bytes = bytes;
                    self.doc.saved_line_ending = saved_eol;
                    match self.pending.take() {
                        Some(p) => self.run_pending(p),
                        None => Task::none(),
                    }
                }
                Err(e) => {
                    self.pending = None;
                    self.status = Some(e);
                    Task::none()
                }
            },
            Message::ToggleLineEnding => {
                self.doc.line_ending = self.doc.line_ending.toggled();
                self.status = Some(format!(
                    "Line endings set to {}",
                    self.doc.line_ending.label()
                ));
                Task::none()
            }
            Message::ToggleIndentMode => {
                self.settings.insert_spaces = !self.settings.insert_spaces;
                match self.settings.save() {
                    Ok(()) => {
                        self.status = Some(format!(
                            "Indentation set to {}",
                            self.settings.indent_label()
                        ));
                    }
                    Err(e) => {
                        self.status = Some(format!("Could not save settings: {e}"));
                    }
                }
                Task::none()
            }
            Message::GotoChanged(value) => {
                self.goto.input = value;
                self.goto.error = None;
                Task::none()
            }
            Message::GotoSubmit => self.submit_goto(),
            Message::GotoClose => self.close_goto(),
            Message::EscapePressed => {
                if self.find.open {
                    self.close_find()
                } else if self.goto.open {
                    self.close_goto()
                } else {
                    Task::none()
                }
            }
            other @ (Message::FindQueryChanged(_)
            | Message::FindReplaceChanged(_)
            | Message::FindSubmit
            | Message::FindNext
            | Message::FindPrev
            | Message::FindToggleCase
            | Message::FindToggleWholeWord
            | Message::FindToggleRegex
            | Message::FindClose
            | Message::ReplaceCurrent
            | Message::ReplaceAll) => self.handle_find_message(other),
            Message::SwitchRenderer => self.guard(Pending::SwitchRenderer),
        }
    }

    /// Run `p` now, or ask to save first if there are unsaved changes.
    pub(super) fn guard(&mut self, p: Pending) -> Task<Message> {
        if !self.is_modified() {
            return self.run_pending(p);
        }
        if self.dialog_open {
            return Task::none();
        }
        self.pending = Some(p);
        self.dialog_open = true;
        let dialog = self.message_dialog(
            MessageLevel::Warning,
            "Lite Editor",
            format!("Do you want to save the changes to {}?", self.doc_name()),
            MessageButtons::YesNoCancel,
        );
        Task::perform(async move { dialog.show().await }, Message::Confirm)
    }

    fn run_pending(&mut self, p: Pending) -> Task<Message> {
        match p {
            Pending::NewFile => {
                self.content = text_editor::Content::new();
                self.doc = Document::default();
                self.history = History::default();
                self.status = None;
                Task::none()
            }
            Pending::OpenPath(path) => Task::perform(file_io::load_file(path), Message::FileLoaded),
            Pending::Exit => iced::exit(),
            Pending::SwitchRenderer => self.switch_renderer(),
        }
    }

    pub(super) fn save(&mut self) -> Task<Message> {
        match self.doc.path.clone() {
            Some(path) => self.save_to(path),
            None => self.save_as_dialog(),
        }
    }

    pub(super) fn save_as_dialog(&mut self) -> Task<Message> {
        if self.dialog_open {
            return Task::none();
        }
        self.dialog_open = true;
        let dialog = self.file_dialog("Save As").set_file_name(self.doc_name());
        Task::perform(
            async move { dialog.save_file().await.map(|h| h.path().to_path_buf()) },
            Message::SaveAsPicked,
        )
    }

    fn save_to(&mut self, path: PathBuf) -> Task<Message> {
        let id = self.history.checkpoint();
        let text = self.content.text();
        let encoding = self.doc.encoding;
        let eol = self.doc.line_ending;
        Task::perform(file_io::write_file(path, text, encoding, eol), move |r| {
            Message::Saved(r, id, eol)
        })
    }

    fn switch_renderer(&mut self) -> Task<Message> {
        let next = self.active_renderer.toggled();
        self.settings.renderer = next;
        if let Err(e) = self.settings.save() {
            self.status = Some(format!("Could not save settings: {e}"));
            return Task::none();
        }
        // The renderer is fixed once the window exists, so relaunch with the new
        // setting, reopening the same folder and file.
        let mut args = Vec::new();
        if let Some(ex) = &self.explorer {
            args.push(ex.root.clone());
        }
        if let Some(p) = &self.doc.path {
            args.push(p.clone());
        }
        match process::relaunch(&args) {
            Ok(()) => iced::exit(),
            Err(e) => {
                self.status = Some(format!(
                    "Saved {} renderer; restart manually ({e})",
                    next.label()
                ));
                Task::none()
            }
        }
    }
}
