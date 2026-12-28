//! Tests for the single command/menu/shortcut table.

use lite_editor::core::commands::{Command, MENUS, match_key, shortcuts_text};

#[test]
fn ids_round_trip_and_are_unique() {
    for c in Command::ALL {
        assert_eq!(Command::from_id(c.id()), Some(c));
    }
    let mut ids: Vec<_> = Command::ALL.iter().map(|c| c.id()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), Command::ALL.len());
}

#[test]
fn shortcuts_are_unique() {
    let all: Vec<_> = Command::ALL.iter().filter_map(|c| c.shortcut()).collect();
    for (i, a) in all.iter().enumerate() {
        assert!(
            !all[i + 1..].contains(a),
            "duplicate shortcut {}",
            a.display()
        );
    }
}

#[test]
fn key_matching() {
    assert_eq!(match_key('o', true, false, false), Some(Command::OpenFile));
    assert_eq!(match_key('O', true, true, false), Some(Command::OpenFolder));
    assert_eq!(match_key('s', true, true, false), Some(Command::SaveAs));
    assert_eq!(match_key('z', true, true, false), Some(Command::Redo));
    assert_eq!(match_key('z', true, false, false), Some(Command::Undo));
    assert_eq!(
        match_key('f', false, true, true),
        Some(Command::FormatDocument)
    );
    assert_eq!(match_key('o', false, false, false), None);
    assert_eq!(match_key('q', true, false, false), None);
}

#[test]
fn every_command_is_in_a_menu() {
    for c in Command::ALL {
        assert!(
            MENUS.iter().any(|(_, items)| items.contains(&Some(c))),
            "{c:?} missing"
        );
    }
}

#[test]
fn shortcuts_dialog_lists_menus_and_key_bindings() {
    let text = shortcuts_text();
    assert!(text.contains("File"));
    assert!(text.contains("Edit"));
    assert!(text.contains("Ctrl+O"));
    assert!(text.contains("Ctrl+Shift+O"));
    assert!(text.contains("Ctrl+Tab"));
    assert!(text.contains("Ctrl+Shift+Tab"));
    assert!(text.contains("Shift+Alt+F"));
    assert!(text.contains("Ctrl+Shift+Z"));
}
