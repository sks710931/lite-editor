//! Application state machine, subscriptions, and iced bootstrap.

mod actions;
pub(crate) mod find;
pub(crate) mod goto;
mod update;

use std::path::{Path, PathBuf};

use iced::widget::text_editor::{self, Action};
use iced::{Element, Size, Subscription, Task, Theme, event, keyboard, window};
use rfd::{AsyncFileDialog, AsyncMessageDialog, MessageButtons, MessageDialogResult, MessageLevel};

use self::find::FindState;
use self::goto::GotoState;
use crate::config::{Renderer, Settings};
use crate::core::commands::{self, Command};
use crate::core::encoding::{Encoding, LineEnding};
use crate::core::explorer::Explorer;
use crate::core::file_io::{self, LoadedFile};
use crate::core::history::History;
use crate::platform::{dialogs, menu, process};
use crate::ui;

/// Launch the iced application window.
pub fn run(settings: Settings, active_renderer: Renderer, paths: Vec<PathBuf>) -> iced::Result {
    iced_graphics::text::editor::set_default_tab_width(u16::from(settings.indent_width));
    // Search highlighting is stateless; restrict `highlight()` to the visible viewport.
    iced_graphics::text::editor::set_viewport_only_highlight(true);
    iced::application(
        move || Editor::new(settings.clone(), active_renderer, paths.clone()),
        Editor::update,
        Editor::view,
    )
    .title(Editor::title)
    .subscription(Editor::subscription)
    .theme(Editor::theme)
    .window_size(Size::new(1100.0, 720.0))
    // Closing the window asks about unsaved changes first.
    .exit_on_close_request(false)
    .run()
}

/// Metadata for the currently open file (`path == None` for an untitled buffer).
#[derive(Default)]
pub struct Document {
    pub path: Option<PathBuf>,
    pub bytes: u64,
    pub encoding: Encoding,
    pub line_ending: LineEnding,
    pub saved_line_ending: LineEnding,
}

/// An action that would discard unsaved changes, waiting on the "save changes?" prompt.
#[derive(Debug, Clone)]
pub(super) enum Pending {
    NewFile,
    OpenPath(PathBuf),
    Exit,
    SwitchRenderer,
}

/// Top-level editor state held by iced.
pub struct Editor {
    pub(super) settings: Settings,
    /// Renderer this process was started with. Changing it requires a relaunch.
    pub(crate) active_renderer: Renderer,
    pub(super) hwnd: Option<isize>,
    pub(crate) explorer: Option<Explorer>,
    pub(crate) doc: Document,
    pub(crate) content: text_editor::Content,
    pub(super) history: History,
    pub(crate) status: Option<String>,
    pub(super) dialog_open: bool,
    pub(super) pending: Option<Pending>,
    pub(crate) goto: GotoState,
    pub(crate) find: FindState,
    /// Explorer scroll offset and viewport height, for rendering only visible rows.
    pub(crate) tree_scroll: f32,
    pub(crate) tree_view_h: f32,
}

/// All events handled by [`Editor::update`].
#[derive(Debug, Clone)]
pub enum Message {
    WindowReady(Option<isize>),
    Command(Command),
    CloseRequested,
    Edit(Action),
    FolderPicked(Option<PathBuf>),
    FilePicked(Option<PathBuf>),
    SaveAsPicked(Option<PathBuf>),
    Confirm(MessageDialogResult),
    DialogClosed,
    PasteText(Option<String>),
    ToggleDir(PathBuf),
    TreeScrolled(f32, f32),
    TreeOpen(PathBuf),
    FileLoaded(Result<LoadedFile, String>),
    Saved(Result<(PathBuf, u64), String>, u64, LineEnding),
    ToggleLineEnding,
    ToggleIndentMode,
    GotoChanged(String),
    GotoSubmit,
    GotoClose,
    EscapePressed,
    FindQueryChanged(String),
    FindReplaceChanged(String),
    FindSubmit,
    FindNext,
    FindPrev,
    FindToggleCase,
    FindToggleWholeWord,
    FindToggleRegex,
    FindClose,
    ReplaceCurrent,
    ReplaceAll,
    SwitchRenderer,
}

impl Editor {
    fn new(
        settings: Settings,
        active_renderer: Renderer,
        paths: Vec<PathBuf>,
    ) -> (Self, Task<Message>) {
        let mut editor = Self {
            settings,
            active_renderer,
            hwnd: None,
            explorer: None,
            doc: Document::default(),
            content: text_editor::Content::new(),
            history: History::default(),
            status: None,
            dialog_open: false,
            pending: None,
            goto: GotoState::default(),
            find: FindState::default(),
            tree_scroll: 0.0,
            tree_view_h: 1200.0,
        };

        // Find the native window handle so the menu bar can be attached to it.
        let mut tasks = vec![
            window::oldest()
                .then(|id| match id {
                    Some(id) => window::run(id, process::hwnd_of),
                    None => Task::done(None),
                })
                .map(Message::WindowReady),
        ];

        // Paths from the command line: a folder sets the explorer root, a file is opened.
        for path in paths {
            if path.is_dir() {
                editor.set_folder(path);
            } else {
                tasks.push(Task::perform(file_io::load_file(path), Message::FileLoaded));
            }
        }
        (editor, Task::batch(tasks))
    }

    pub(super) fn doc_name(&self) -> String {
        self.doc
            .path
            .as_deref()
            .map(file_io::file_name)
            .unwrap_or_else(|| "Untitled".into())
    }

    pub(super) fn is_modified(&self) -> bool {
        self.history.is_modified() || self.doc.line_ending != self.doc.saved_line_ending
    }

    fn title(&self) -> String {
        let name = self.doc_name();
        let mut parts = vec![if self.is_modified() {
            format!("\u{25CF} {name}")
        } else {
            name
        }];
        if let Some(ex) = &self.explorer {
            parts.push(ex.root_name());
        }
        parts.push("Lite Editor".into());
        parts.join(" \u{2014} ")
    }

    pub(super) fn set_folder(&mut self, path: PathBuf) {
        match Explorer::open(path) {
            Ok(ex) => {
                self.status = None;
                self.explorer = Some(ex);
                self.tree_scroll = 0.0;
            }
            Err(e) => self.status = Some(format!("Could not open folder: {e}")),
        }
    }

    pub(super) fn file_dialog(&self, title: &str) -> AsyncFileDialog {
        let start = self
            .doc
            .path
            .as_ref()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .or_else(|| self.explorer.as_ref().map(|e| e.root.clone()));
        dialogs::file_dialog(self.hwnd, title, start)
    }

    pub(super) fn message_dialog(
        &self,
        level: MessageLevel,
        title: &str,
        body: String,
        buttons: MessageButtons,
    ) -> AsyncMessageDialog {
        dialogs::message_dialog(self.hwnd, level, title, body, buttons)
    }

    fn subscription(&self) -> Subscription<Message> {
        let special_keys = event::listen_with(|ev, _status, _id| match ev {
            iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) => {
                match key.as_ref() {
                    keyboard::Key::Named(keyboard::key::Named::Escape) => {
                        Some(Message::EscapePressed)
                    }
                    keyboard::Key::Named(keyboard::key::Named::F3) => {
                        Some(Message::Command(if modifiers.shift() {
                            Command::FindPrev
                        } else {
                            Command::FindNext
                        }))
                    }
                    _ => None,
                }
            }
            _ => None,
        });

        Subscription::batch([
            menu::events().map(Message::Command),
            window::close_requests().map(|_| Message::CloseRequested),
            special_keys,
            // Only key presses no widget handled reach here. The editor handles
            // Ctrl+C/X/V/A itself while focused; everything else comes to us.
            keyboard::listen().filter_map(|event| match event {
                keyboard::Event::KeyPressed {
                    key,
                    physical_key,
                    modifiers,
                    ..
                } => {
                    let c = key.to_latin(physical_key)?;
                    commands::match_key(c, modifiers.control(), modifiers.shift(), modifiers.alt())
                        .map(Message::Command)
                }
                _ => None,
            }),
        ])
    }

    fn view(&self) -> Element<'_, Message> {
        ui::view(self)
    }

    fn theme(&self) -> Theme {
        Theme::Dark
    }
}
