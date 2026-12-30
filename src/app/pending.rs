//! Unsaved-changes confirmation workflow for Close File, Close Folder, Exit, and Renderer Switch.

use iced::Task;
use iced::widget::text_editor;
use rfd::{MessageButtons, MessageLevel};

use super::tabs::Tab;
use super::{Editor, Message, Pending};

impl Editor {
    /// Walk dirty tabs sequentially for Close Folder, Exit, or Renderer Switch.
    pub(super) fn continue_pending(&mut self, pending: Pending) -> Task<Message> {
        match pending {
            Pending::CloseTab(tab_id) => {
                if let Some(idx) = self.find_tab_by_id(tab_id) {
                    self.remove_tab_at(idx);
                }
                Task::none()
            }
            Pending::CloseFolder { ref skipped }
            | Pending::Exit { ref skipped }
            | Pending::SwitchRenderer { ref skipped } => {
                if let Some(idx) = self
                    .tabs
                    .iter()
                    .position(|t| t.is_modified() && !skipped.contains(&t.id))
                {
                    if self.dialog_open {
                        return Task::none();
                    }
                    self.activate_tab(idx);
                    return self.prompt_save_active(pending);
                }
                match pending {
                    Pending::CloseFolder { .. } => {
                        self.finish_close_folder();
                        Task::none()
                    }
                    Pending::Exit { .. } => {
                        self.cleanup_all_backups_sync();
                        iced::exit()
                    }
                    Pending::SwitchRenderer { .. } => {
                        self.cleanup_all_backups_sync();
                        self.switch_renderer()
                    }
                    Pending::CloseTab(_) => Task::none(),
                }
            }
        }
    }

    pub(super) fn prompt_save_active(&mut self, pending: Pending) -> Task<Message> {
        self.pending = Some(pending);
        self.dialog_open = true;
        let dialog = self.message_dialog(
            MessageLevel::Warning,
            "Lite Editor",
            format!("Do you want to save the changes to {}?", self.doc_name()),
            MessageButtons::YesNoCancel,
        );
        Task::perform(async move { dialog.show().await }, Message::Confirm)
    }

    fn finish_close_folder(&mut self) {
        self.cleanup_all_backups_sync();
        let id = self.alloc_tab_id();
        let stamp = self.bump_use_counter();
        let key = self.alloc_backup_key(id);
        self.tabs.clear();
        self.tabs.push(Tab::new_untitled(id, stamp, key));
        self.active = 0;
        self.content = text_editor::Content::new();
        self.explorer = None;
        self.tree_scroll = 0.0;
        self.status = None;
        self.on_active_tab_changed();
        self.prune_unused_grammars();
    }
}
