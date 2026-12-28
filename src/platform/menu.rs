//! Native Windows menu bar (via `muda`), generated from [`crate::core::commands::MENUS`].
//!
//! Menu items are not `Send`, so they live in a thread-local on the UI thread.
//! Shortcuts are shown in the menu, but key presses themselves are handled by the app's
//! keyboard subscription (winit's message loop does not run `TranslateAccelerator`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use iced::Subscription;
use iced::futures::{SinkExt, StreamExt, channel::mpsc};
use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{Menu, MenuEvent, MenuItem, MenuTheme, PredefinedMenuItem, Submenu};

use crate::core::commands::{Command, Key, MENUS, Shortcut};

struct AppMenu {
    _menu: Menu,
    items: HashMap<Command, MenuItem>,
    enabled: HashMap<Command, bool>,
    hwnd: isize,
    /// Native WM_COMMAND id of each item, for graying (muda only sets MF_DISABLED).
    native_ids: HashMap<Command, u32>,
}

thread_local! {
    static MENU: RefCell<Option<AppMenu>> = const { RefCell::new(None) };
}

/// Build the menu bar and attach it to the window.
pub fn install(hwnd: isize) -> Result<(), String> {
    let menu = Menu::new();
    let mut items = HashMap::new();

    for (title, entries) in MENUS {
        let submenu = Submenu::new(*title, true);
        for entry in *entries {
            match entry {
                Some(cmd) => {
                    let item = MenuItem::with_id(
                        cmd.id(),
                        cmd.label(),
                        true,
                        cmd.shortcut().and_then(accelerator),
                    );
                    submenu.append(&item).map_err(|e| e.to_string())?;
                    items.insert(*cmd, item);
                }
                None => submenu
                    .append(&PredefinedMenuItem::separator())
                    .map_err(|e| e.to_string())?,
            }
        }
        menu.append(&submenu).map_err(|e| e.to_string())?;
    }

    // SAFETY: `hwnd` is the live iced window, and we are on its UI thread.
    unsafe { menu.init_for_hwnd_with_theme(hwnd, MenuTheme::Dark) }.map_err(|e| e.to_string())?;
    install_alt_shift_filter(hwnd);

    let enabled = items.keys().map(|c| (*c, true)).collect();
    let native_ids = native_ids(hwnd);
    MENU.with(|m| {
        *m.borrow_mut() = Some(AppMenu {
            _menu: menu,
            items,
            enabled,
            hwnd,
            native_ids,
        });
    });
    Ok(())
}

/// Map commands to native menu item ids by walking the window's menu bar.
fn native_ids(hwnd: isize) -> HashMap<Command, u32> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetMenu, GetMenuItemCount, GetMenuItemID, GetMenuStringW, GetSubMenu, MF_BYPOSITION,
    };

    let mut out = HashMap::new();
    // SAFETY: read-only queries on the live window's menu.
    unsafe {
        let bar = GetMenu(hwnd as _);
        for i in 0..GetMenuItemCount(bar) {
            let sub = GetSubMenu(bar, i);
            for j in 0..GetMenuItemCount(sub) {
                let mut buf = [0u16; 128];
                let n = GetMenuStringW(
                    sub,
                    j as u32,
                    buf.as_mut_ptr(),
                    buf.len() as i32,
                    MF_BYPOSITION,
                );
                let label = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                let label = label.split('\t').next().unwrap_or_default();
                if let Some(cmd) = Command::ALL.into_iter().find(|c| c.label() == label) {
                    out.insert(cmd, GetMenuItemID(sub, j));
                }
            }
        }
    }
    out
}

/// Enable or disable a menu item. Only touches the native menu when the state changes.
pub fn set_enabled(cmd: Command, enabled: bool) {
    MENU.with(|m| {
        let mut guard = m.borrow_mut();
        let Some(menu) = guard.as_mut() else { return };
        if menu.enabled.get(&cmd) == Some(&enabled) {
            return;
        }
        if let Some(item) = menu.items.get(&cmd) {
            item.set_enabled(enabled);
        }
        if let Some(&id) = menu.native_ids.get(&cmd) {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                EnableMenuItem, GetMenu, MF_BYCOMMAND, MF_ENABLED, MF_GRAYED,
            };
            let flags = if enabled {
                MF_BYCOMMAND | MF_ENABLED
            } else {
                MF_BYCOMMAND | MF_GRAYED
            };
            // SAFETY: the menu belongs to our live window.
            unsafe {
                EnableMenuItem(GetMenu(menu.hwnd as _), id, flags);
            }
        }
        menu.enabled.insert(cmd, enabled);
    });
}

/// Native menu clicks, delivered as [`Command`]s.
pub fn events() -> Subscription<Command> {
    Subscription::run(menu_stream)
}

fn menu_stream() -> impl iced::futures::Stream<Item = Command> {
    iced::stream::channel(32, async |mut output| {
        let (tx, mut rx) = mpsc::unbounded::<MenuEvent>();
        MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
            let _ = tx.unbounded_send(event);
        })));
        while let Some(event) = rx.next().await {
            if let Some(cmd) = Command::from_id(&event.id.0) {
                let _ = output.send(cmd).await;
            }
        }
    })
}

fn accelerator(s: Shortcut) -> Option<Accelerator> {
    let mut mods = Modifiers::empty();
    if s.ctrl {
        mods |= Modifiers::CONTROL;
    }
    if s.shift {
        mods |= Modifiers::SHIFT;
    }
    if s.alt {
        mods |= Modifiers::ALT;
    }
    let code = match s.key {
        Key::F3 => Code::F3,
        Key::F4 => Code::F4,
        Key::Tab => Code::Tab,
        Key::Char(c) => match c {
            'a' => Code::KeyA,
            'c' => Code::KeyC,
            'f' => Code::KeyF,
            'g' => Code::KeyG,
            'h' => Code::KeyH,
            'n' => Code::KeyN,
            'o' => Code::KeyO,
            's' => Code::KeyS,
            'v' => Code::KeyV,
            'w' => Code::KeyW,
            'x' => Code::KeyX,
            'y' => Code::KeyY,
            'z' => Code::KeyZ,
            _ => return None,
        },
    };
    Some(Accelerator::new(mods, code))
}

/// Prevent `Shift+Alt+<key>` shortcuts (such as `Shift+Alt+F` for Format Document) from
/// being hijacked by Win32 menu mnemonics (`&File`, `&Edit`, `&About`), while leaving
/// plain `Alt+<key>` mnemonics intact.
fn install_alt_shift_filter(hwnd: isize) {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_SHIFT};
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{SC_KEYMENU, WM_SYSCOMMAND};

    const SUBCLASS_ID: usize = 0x4C45_0001;

    unsafe extern "system" fn subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _uid_subclass: usize,
        _dw_ref_data: usize,
    ) -> LRESULT {
        // SAFETY: `GetKeyState` and `DefSubclassProc` are called on the window's UI thread
        // for messages dispatched to this live subclassed HWND.
        unsafe {
            // Let `WM_SYSCHAR` pass through to `winit`'s `key_event_builder` so it emits
            // the `Shift+Alt+<key>` keyboard event, then cancel the resulting `SC_KEYMENU`
            // system command so Win32 does not open the `&File`/`&Edit`/`&About` menu bar.
            if msg == WM_SYSCOMMAND && (wparam & 0xFFF0) == SC_KEYMENU as usize {
                let shift_down = (GetKeyState(i32::from(VK_SHIFT)) as u16 & 0x8000) != 0;
                if shift_down {
                    return 0;
                }
            }
            DefSubclassProc(hwnd, msg, wparam, lparam)
        }
    }

    // SAFETY: `hwnd` is the live top-level window on the UI thread; `subclass_proc` has
    // static lifetime and chains cleanly via `DefSubclassProc`.
    unsafe {
        let _ = SetWindowSubclass(hwnd as HWND, Some(subclass_proc), SUBCLASS_ID, 0);
    }
}
