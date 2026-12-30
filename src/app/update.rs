//! Message handling, document lifecycle, saving, and unsaved-changes prompts.

use std::path::PathBuf;
use std::sync::Arc;

use iced::Task;
use iced::widget::text_editor::{Action, Edit};
use rfd::MessageDialogResult;

use super::{Editor, Message, Pending};
use crate::core::backup;
use crate::core::commands::Command;
use crate::core::file_io;
use crate::core::tabs::TabId;
use crate::platform::{menu, process};

impl Editor {
    pub(super) fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        self.sync_menu();
        task
    }

    fn sync_menu(&self) {
        menu::set_enabled(Command::Undo, self.active_tab().history.can_undo());
        menu::set_enabled(Command::Redo, self.active_tab().history.can_redo());
        menu::set_enabled(Command::CloseFolder, self.explorer.is_some());
        let multi = self.tabs.len() > 1;
        menu::set_enabled(Command::NextTab, multi);
        menu::set_enabled(Command::PrevTab, multi);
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
            Message::CloseRequested => self.continue_pending(Pending::Exit {
                skipped: Vec::new(),
            }),
            Message::Edit(action) => match action {
                Action::Edit(edit) => self.apply_edit(edit),
                other => {
                    self.active_tab_mut().history.observe(&other);
                    self.content.perform(other);
                    Task::none()
                }
            },
            Message::SelectTab(tab_id) => {
                if !self.dialog_open
                    && let Some(idx) = self.find_tab_by_id(tab_id)
                {
                    self.activate_tab(idx);
                }
                Task::none()
            }
            Message::CloseTab(tab_id) => self.request_close_tab(tab_id),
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
                    Some(path) => self.open_path(path),
                    None => Task::none(),
                }
            }
            Message::SaveAsPicked(tab_id, path) => {
                self.dialog_open = false;
                match path {
                    Some(path) => self.save_tab_to(tab_id, path),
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
                        Some(Pending::CloseTab(id)) => self.continue_pending(Pending::CloseTab(id)),
                        Some(Pending::CloseFolder { mut skipped }) => {
                            skipped.push(self.active_tab().id);
                            self.continue_pending(Pending::CloseFolder { skipped })
                        }
                        Some(Pending::Exit { mut skipped }) => {
                            skipped.push(self.active_tab().id);
                            self.continue_pending(Pending::Exit { skipped })
                        }
                        Some(Pending::SwitchRenderer { mut skipped }) => {
                            skipped.push(self.active_tab().id);
                            self.continue_pending(Pending::SwitchRenderer { skipped })
                        }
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
                    return self.apply_edit(Edit::Paste(Arc::new(text)));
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
            Message::TreeOpen(path) => self.open_path(path),
            Message::FileLoaded {
                result,
                reuse_clean_active,
            } => {
                match result {
                    Ok(loaded) => self.open_loaded_file(loaded, reuse_clean_active),
                    Err(e) => self.status = Some(e),
                }
                Task::none()
            }
            Message::Saved(tab_id, result, id, saved_eol) => match result {
                Ok((path, bytes)) => {
                    let mut cleanup = Task::none();
                    if let Some(idx) = self.find_tab_by_id(tab_id) {
                        let mtime = backup::file_mtime(&path);
                        let path_changed = self.tabs[idx].doc.path.as_ref() != Some(&path);
                        let tab = &mut self.tabs[idx];
                        tab.history.mark_saved_id(id);
                        tab.restored_dirty = false;
                        tab.backup_dirty_since = None;
                        tab.doc.path = Some(path.clone());
                        tab.doc.bytes = bytes;
                        tab.doc.saved_line_ending = saved_eol;
                        tab.source_mtime = mtime;
                        if !tab.is_modified() {
                            cleanup = self.remove_tab_backup_async(idx);
                        }
                        if path_changed {
                            if idx == self.active {
                                self.sync_active_syntax();
                            }
                            self.prune_unused_grammars();
                        }
                    }
                    self.status = Some(format!("Saved {}", path.display()));
                    let next = match self.pending.take() {
                        Some(p) => self.continue_pending(p),
                        None => Task::none(),
                    };
                    Task::batch([cleanup, next])
                }
                Err(e) => {
                    self.pending = None;
                    self.status = Some(e);
                    Task::none()
                }
            },
            Message::Formatted(tab_id, rev, result) => self.handle_formatted(tab_id, rev, result),
            Message::BackupTick => self.handle_backup_tick(),
            Message::BackupWritten(tab_id, rev, result) => {
                self.handle_backup_written(tab_id, rev, result)
            }
            Message::BackupCleaned => Task::none(),
            Message::ToggleLineEnding => {
                let doc = &mut self.active_tab_mut().doc;
                doc.line_ending = doc.line_ending.toggled();
                let label = doc.line_ending.label();
                self.status = Some(format!("Line endings set to {label}"));
                self.sync_tab_backup(self.active)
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
            Message::SwitchRenderer => self.begin_switch_renderer(),
        }
    }

    pub(super) fn save(&mut self) -> Task<Message> {
        let tab_id = self.active_tab().id;
        match self.active_doc().path.clone() {
            Some(path) => self.save_tab_to(tab_id, path),
            None => self.save_as_dialog(),
        }
    }

    pub(super) fn save_as_dialog(&mut self) -> Task<Message> {
        if self.dialog_open {
            return Task::none();
        }
        self.dialog_open = true;
        let tab_id = self.active_tab().id;
        let dialog = self.file_dialog("Save As").set_file_name(self.doc_name());
        Task::perform(
            async move { dialog.save_file().await.map(|h| h.path().to_path_buf()) },
            move |path| Message::SaveAsPicked(tab_id, path),
        )
    }

    fn save_tab_to(&mut self, tab_id: TabId, path: PathBuf) -> Task<Message> {
        let Some(idx) = self.find_tab_by_id(tab_id) else {
            return Task::none();
        };
        let (id, encoding, eol, text) = if idx == self.active {
            let tab = &mut self.tabs[idx];
            (
                tab.history.checkpoint(),
                tab.doc.encoding,
                tab.doc.line_ending,
                self.content.text(),
            )
        } else {
            let tab = &mut self.tabs[idx];
            let text = match tab.inactive.as_ref() {
                Some(super::tabs::InactiveBuffer::Live(c)) => c.text(),
                Some(super::tabs::InactiveBuffer::Dehydrated { text, .. }) => text.clone(),
                None => String::new(),
            };
            (
                tab.history.checkpoint(),
                tab.doc.encoding,
                tab.doc.line_ending,
                text,
            )
        };
        Task::perform(file_io::write_file(path, text, encoding, eol), move |r| {
            Message::Saved(tab_id, r, id, eol)
        })
    }

    pub(super) fn switch_renderer(&mut self) -> Task<Message> {
        let next = self.active_renderer.toggled();
        self.settings.renderer = next;
        if let Err(e) = self.settings.save() {
            self.status = Some(format!("Could not save settings: {e}"));
            return Task::none();
        }
        // The renderer is fixed once the window exists, so relaunch with the new
        // setting, reopening the same folder and all file-backed tabs (dirty tabs
        // restore seamlessly via handoff backups).
        let mut args = Vec::new();
        if self.custom_backup_dir
            && let Some(dir) = &self.backup_dir
        {
            args.push(PathBuf::from("--backup-dir"));
            args.push(dir.clone());
        }
        if let Some(ex) = &self.explorer {
            args.push(ex.root.clone());
        }
        for tab in &self.tabs {
            if let Some(p) = &tab.doc.path {
                args.push(p.clone());
            }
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
