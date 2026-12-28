//! Every user command, with its menu label and keyboard shortcut.
//!
//! This table is the single source of truth: the native menu bar, the keyboard
//! handler, and the "Keyboard Shortcuts" dialog are all generated from it.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Command {
    NewFile,
    OpenFile,
    OpenFolder,
    Save,
    SaveAs,
    CloseFile,
    CloseFolder,
    NextTab,
    PrevTab,
    Exit,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    Indent,
    Unindent,
    FormatDocument,
    SelectAll,
    GoToLine,
    Find,
    Replace,
    FindNext,
    FindPrev,
    Shortcuts,
    About,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Tab,
    F3,
    F4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub key: Key,
}

const fn ctrl(c: char) -> Option<Shortcut> {
    Some(Shortcut {
        ctrl: true,
        shift: false,
        alt: false,
        key: Key::Char(c),
    })
}

const fn ctrl_shift(c: char) -> Option<Shortcut> {
    Some(Shortcut {
        ctrl: true,
        shift: true,
        alt: false,
        key: Key::Char(c),
    })
}

/// Menu layout: `(menu title, items)`. `None` is a separator.
pub const MENUS: &[(&str, &[Option<Command>])] = &[
    (
        "&File",
        &[
            Some(Command::NewFile),
            Some(Command::OpenFile),
            Some(Command::OpenFolder),
            None,
            Some(Command::Save),
            Some(Command::SaveAs),
            None,
            Some(Command::CloseFile),
            Some(Command::CloseFolder),
            None,
            Some(Command::NextTab),
            Some(Command::PrevTab),
            None,
            Some(Command::Exit),
        ],
    ),
    (
        "&Edit",
        &[
            Some(Command::Undo),
            Some(Command::Redo),
            None,
            Some(Command::Cut),
            Some(Command::Copy),
            Some(Command::Paste),
            None,
            Some(Command::Indent),
            Some(Command::Unindent),
            Some(Command::FormatDocument),
            None,
            Some(Command::SelectAll),
            None,
            Some(Command::Find),
            Some(Command::Replace),
            Some(Command::FindNext),
            Some(Command::FindPrev),
            None,
            Some(Command::GoToLine),
        ],
    ),
    (
        "&About",
        &[Some(Command::Shortcuts), None, Some(Command::About)],
    ),
];

impl Command {
    pub const ALL: [Command; 26] = [
        Command::NewFile,
        Command::OpenFile,
        Command::OpenFolder,
        Command::Save,
        Command::SaveAs,
        Command::CloseFile,
        Command::CloseFolder,
        Command::NextTab,
        Command::PrevTab,
        Command::Exit,
        Command::Undo,
        Command::Redo,
        Command::Cut,
        Command::Copy,
        Command::Paste,
        Command::Indent,
        Command::Unindent,
        Command::FormatDocument,
        Command::SelectAll,
        Command::Find,
        Command::Replace,
        Command::FindNext,
        Command::FindPrev,
        Command::GoToLine,
        Command::Shortcuts,
        Command::About,
    ];

    /// Stable id used for native menu items.
    pub fn id(self) -> &'static str {
        match self {
            Command::NewFile => "file.new",
            Command::OpenFile => "file.open",
            Command::OpenFolder => "file.open_folder",
            Command::Save => "file.save",
            Command::SaveAs => "file.save_as",
            Command::CloseFile => "file.close",
            Command::CloseFolder => "file.close_folder",
            Command::NextTab => "file.next_tab",
            Command::PrevTab => "file.prev_tab",
            Command::Exit => "file.exit",
            Command::Undo => "edit.undo",
            Command::Redo => "edit.redo",
            Command::Cut => "edit.cut",
            Command::Copy => "edit.copy",
            Command::Paste => "edit.paste",
            Command::Indent => "edit.indent",
            Command::Unindent => "edit.unindent",
            Command::FormatDocument => "edit.format_document",
            Command::SelectAll => "edit.select_all",
            Command::GoToLine => "edit.goto_line",
            Command::Find => "edit.find",
            Command::Replace => "edit.replace",
            Command::FindNext => "edit.find_next",
            Command::FindPrev => "edit.find_prev",
            Command::Shortcuts => "about.shortcuts",
            Command::About => "about.about",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }

    /// Menu label; `&` marks the Alt mnemonic.
    pub fn label(self) -> &'static str {
        match self {
            Command::NewFile => "&New File",
            Command::OpenFile => "&Open File...",
            Command::OpenFolder => "Open &Folder...",
            Command::Save => "&Save",
            Command::SaveAs => "Save &As...",
            Command::CloseFile => "&Close File",
            Command::CloseFolder => "Close Fol&der",
            Command::NextTab => "Ne&xt Tab",
            Command::PrevTab => "Pre&vious Tab",
            Command::Exit => "E&xit",
            Command::Undo => "&Undo",
            Command::Redo => "&Redo",
            Command::Cut => "Cu&t",
            Command::Copy => "&Copy",
            Command::Paste => "&Paste",
            Command::Indent => "&Indent Line",
            Command::Unindent => "&Outdent Line",
            Command::FormatDocument => "Format &Document",
            Command::SelectAll => "Select &All",
            Command::GoToLine => "&Go to Line...",
            Command::Find => "&Find...",
            Command::Replace => "&Replace...",
            Command::FindNext => "Find Ne&xt",
            Command::FindPrev => "Find Pre&vious",
            Command::Shortcuts => "&Keyboard Shortcuts",
            Command::About => "&About Lite Editor",
        }
    }

    pub fn plain_label(self) -> String {
        self.label().replace('&', "")
    }

    pub fn shortcut(self) -> Option<Shortcut> {
        match self {
            Command::NewFile => ctrl('n'),
            Command::OpenFile => ctrl('o'),
            Command::OpenFolder => ctrl_shift('o'),
            Command::Save => ctrl('s'),
            Command::SaveAs => ctrl_shift('s'),
            Command::CloseFile => ctrl('w'),
            Command::CloseFolder => None,
            Command::NextTab => Some(Shortcut {
                ctrl: true,
                shift: false,
                alt: false,
                key: Key::Tab,
            }),
            Command::PrevTab => Some(Shortcut {
                ctrl: true,
                shift: true,
                alt: false,
                key: Key::Tab,
            }),
            Command::Exit => Some(Shortcut {
                ctrl: false,
                shift: false,
                alt: true,
                key: Key::F4,
            }),
            Command::Undo => ctrl('z'),
            Command::Redo => ctrl('y'),
            Command::Cut => ctrl('x'),
            Command::Copy => ctrl('c'),
            Command::Paste => ctrl('v'),
            Command::Indent => Some(Shortcut {
                ctrl: false,
                shift: false,
                alt: false,
                key: Key::Tab,
            }),
            Command::Unindent => Some(Shortcut {
                ctrl: false,
                shift: true,
                alt: false,
                key: Key::Tab,
            }),
            Command::FormatDocument => Some(Shortcut {
                ctrl: false,
                shift: true,
                alt: true,
                key: Key::Char('f'),
            }),
            Command::SelectAll => ctrl('a'),
            Command::GoToLine => ctrl('g'),
            Command::Find => ctrl('f'),
            Command::Replace => ctrl('h'),
            Command::FindNext => Some(Shortcut {
                ctrl: false,
                shift: false,
                alt: false,
                key: Key::F3,
            }),
            Command::FindPrev => Some(Shortcut {
                ctrl: false,
                shift: true,
                alt: false,
                key: Key::F3,
            }),
            Command::Shortcuts => None,
            Command::About => None,
        }
    }
}

impl Shortcut {
    pub fn display(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.shift {
            s.push_str("Shift+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        match self.key {
            Key::Char(c) => s.push(c.to_ascii_uppercase()),
            Key::Tab => s.push_str("Tab"),
            Key::F3 => s.push_str("F3"),
            Key::F4 => s.push_str("F4"),
        }
        s
    }
}

/// Map a key press (latin character plus modifiers) to a command.
/// Alt+F4 is left to Windows, which turns it into a close request.
pub fn match_key(c: char, ctrl: bool, shift: bool, alt: bool) -> Option<Command> {
    let c = c.to_ascii_lowercase();
    // Common alternative: Ctrl+Shift+Z for redo.
    if ctrl && shift && !alt && c == 'z' {
        return Some(Command::Redo);
    }
    Command::ALL.into_iter().find(|cmd| {
        cmd.shortcut().is_some_and(|s| {
            s.key == Key::Char(c) && s.ctrl == ctrl && s.shift == shift && s.alt == alt
        })
    })
}

/// Text for the "Keyboard Shortcuts" dialog.
pub fn shortcuts_text() -> String {
    let mut out = String::new();
    for (menu, items) in MENUS {
        out.push_str(&menu.replace('&', ""));
        out.push('\n');
        for cmd in items.iter().flatten() {
            if let Some(s) = cmd.shortcut() {
                out.push_str(&format!(
                    "    {}  \u{2014}  {}\n",
                    s.display(),
                    cmd.plain_label()
                ));
            }
        }
        out.push('\n');
    }
    out.push_str("Redo also works with Ctrl+Shift+Z.");
    out
}
