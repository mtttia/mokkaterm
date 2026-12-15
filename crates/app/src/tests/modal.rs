use super::*;

#[test]
fn tab_bar_visibility_tracks_platform_fullscreen_and_tab_count() {
    assert!(tab_bar_visible(1, true, false));
    assert!(!tab_bar_visible(1, true, true));
    assert!(tab_bar_visible(2, true, true));
    assert!(tab_bar_visible(2, true, false));
    assert!(!tab_bar_visible(1, false, false));
    assert!(!tab_bar_visible(1, false, true));
    assert!(tab_bar_visible(2, false, false));
    assert!(tab_bar_visible(2, false, true));
    assert_eq!(tab_bar_height(1, true), 0.);
    assert_eq!(tab_bar_height(2, true), TAB_BAR_HEIGHT);
}

#[test]
fn tab_focus_after_a_session_ends_preserves_remaining_tab() {
    assert_eq!(active_index_after_removing_tab(0, 0, 0), None);
    assert_eq!(active_index_after_removing_tab(2, 0, 2), Some(1));
    assert_eq!(active_index_after_removing_tab(0, 2, 2), Some(0));
    assert_eq!(active_index_after_removing_tab(1, 1, 2), Some(1));
    assert_eq!(active_index_after_removing_tab(2, 2, 2), Some(1));
}
#[test]
fn tab_neighbors_and_merge_bookkeeping() {
    assert_eq!(neighbor_tab(0, 3, Side::Left), None);
    assert_eq!(neighbor_tab(1, 3, Side::Left), Some(0));
    assert_eq!(neighbor_tab(1, 3, Side::Right), Some(2));
    assert_eq!(neighbor_tab(2, 3, Side::Right), None);
    assert_eq!(neighbor_tab(0, 1, Side::Right), None);
    assert_eq!(neighbor_tab(0, 0, Side::Left), None);
    assert_eq!(neighbor_tab(5, 3, Side::Left), None);
    // Merging into the left neighbour: it keeps its index; into the right
    // one: the removed source frees its index for the merged tab.
    assert_eq!(active_index_after_merging_tab(2, 1), 1);
    assert_eq!(active_index_after_merging_tab(1, 2), 1);
    assert_eq!(active_index_after_merging_tab(0, 1), 0);
    assert_eq!(merge_ratio(1, 1), 0.5);
    assert_eq!(merge_ratio(3, 1), 0.75);
    assert_eq!(merge_ratio(1, 30), 0.2);
    assert_eq!(merge_ratio(30, 1), 0.8);
}
#[test]
fn tab_move_keys_repeat_but_merging_leaves_the_menu() {
    let key = |name: &str| gpui::Keystroke {
        key: name.into(),
        ..Default::default()
    };
    let mut mode = CommandMode::Tab;
    assert_eq!(
        take_mode_action(&mut mode, &key("l")),
        Some(ModeAction::MoveTab(Side::Right))
    );
    assert_eq!(mode, CommandMode::Tab);
    assert_eq!(
        take_mode_action(&mut mode, &key("j")),
        Some(ModeAction::TabToPane(Side::Left))
    );
    assert_eq!(mode, CommandMode::Normal);
    // j / k keep their own meaning in the other menus.
    assert_eq!(
        mode_action(CommandMode::Resize, &key("j")),
        Some(ModeAction::Resize(Direction::Down, false))
    );
    assert_eq!(
        mode_action(CommandMode::Pane, &key("k")),
        Some(ModeAction::Focus(Direction::Up))
    );
}
#[test]
fn modal_keybindings_are_isolated_and_directional() {
    let key = |name: &str| gpui::Keystroke {
        key: name.into(),
        ..Default::default()
    };
    for (mode, key_name, expected) in [
        (CommandMode::Tab, "n", ModeAction::NewTab),
        (CommandMode::Tab, "left", ModeAction::PreviousTab),
        (CommandMode::Tab, "right", ModeAction::NextTab),
        (CommandMode::Tab, "x", ModeAction::CloseTab),
        (CommandMode::Tab, "r", ModeAction::RenameTab),
        (CommandMode::Tab, "h", ModeAction::MoveTab(Side::Left)),
        (CommandMode::Tab, "l", ModeAction::MoveTab(Side::Right)),
        (CommandMode::Tab, "j", ModeAction::TabToPane(Side::Left)),
        (CommandMode::Tab, "k", ModeAction::TabToPane(Side::Right)),
        (CommandMode::Pane, "n", ModeAction::NewPane),
        (CommandMode::Pane, "x", ModeAction::ClosePane),
        (CommandMode::Pane, "c", ModeAction::RenamePane),
        (CommandMode::Pane, "t", ModeAction::PaneToTab),
        (CommandMode::Pane, "h", ModeAction::Focus(Direction::Left)),
        (CommandMode::Pane, "j", ModeAction::Focus(Direction::Down)),
        (CommandMode::Pane, "k", ModeAction::Focus(Direction::Up)),
        (CommandMode::Pane, "l", ModeAction::Focus(Direction::Right)),
        (CommandMode::Pane, "up", ModeAction::Move(Direction::Up)),
        (CommandMode::Pane, "down", ModeAction::Move(Direction::Down)),
        (CommandMode::Pane, "left", ModeAction::Move(Direction::Left)),
        (
            CommandMode::Pane,
            "right",
            ModeAction::Move(Direction::Right),
        ),
        (
            CommandMode::Resize,
            "left",
            ModeAction::Resize(Direction::Left, true),
        ),
        (
            CommandMode::Resize,
            "up",
            ModeAction::Resize(Direction::Up, true),
        ),
        (
            CommandMode::Resize,
            "down",
            ModeAction::Resize(Direction::Down, true),
        ),
        (
            CommandMode::Resize,
            "right",
            ModeAction::Resize(Direction::Right, true),
        ),
        (
            CommandMode::Resize,
            "h",
            ModeAction::Resize(Direction::Left, false),
        ),
        (
            CommandMode::Resize,
            "j",
            ModeAction::Resize(Direction::Down, false),
        ),
        (
            CommandMode::Resize,
            "k",
            ModeAction::Resize(Direction::Up, false),
        ),
        (
            CommandMode::Resize,
            "l",
            ModeAction::Resize(Direction::Right, false),
        ),
    ] {
        assert_eq!(
            mode_action(mode, &key(key_name)),
            Some(expected),
            "{mode:?} {key_name}"
        );
    }
    for mode in [CommandMode::Tab, CommandMode::Pane, CommandMode::Resize] {
        assert_eq!(mode_action(mode, &key("escape")), Some(ModeAction::Exit));
        assert_eq!(mode_action(mode, &key("enter")), Some(ModeAction::Exit));
    }
    assert_eq!(
        mode_action(CommandMode::Resize, &key("H")),
        Some(ModeAction::Resize(Direction::Left, false))
    );
    let mut chord = key("t");
    chord.modifiers.alt = true;
    assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::ModeTab));
    chord.key = "p".into();
    assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::ModePane));
    chord.key = "n".into();
    assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::ModeResize));
    assert_eq!(mode_action(CommandMode::Tab, &chord), None);
    chord.modifiers.alt = false;
    chord.modifiers.control = true;
    for (name, expected) in [("t", 20), ("p", 16), ("n", 14)] {
        chord.key = name.into();
        assert_eq!(global_shortcut(&chord), None);
        assert_eq!(key_bytes(&chord, false), Some(vec![expected]));
    }
    let mut mode = CommandMode::Tab;
    assert_eq!(take_mode_action(&mut mode, &key("?")), None);
    assert_eq!(mode, CommandMode::Tab);
    assert_eq!(
        take_mode_action(&mut mode, &key("n")),
        Some(ModeAction::NewTab)
    );
    assert_eq!(mode, CommandMode::Normal);
    assert_eq!(take_mode_action(&mut mode, &key("n")), None);
    for mode_value in [CommandMode::Pane, CommandMode::Resize] {
        let mut mode = mode_value;
        assert!(take_mode_action(&mut mode, &key("left")).is_some());
        assert_eq!(mode, mode_value);
        assert!(take_mode_action(&mut mode, &key("right")).is_some());
        assert_eq!(mode, mode_value);
        assert_eq!(
            take_mode_action(&mut mode, &key("escape")),
            Some(ModeAction::Exit)
        );
        assert_eq!(mode, CommandMode::Normal);
    }
    for mode_value in [CommandMode::Pane, CommandMode::Resize] {
        let mut mode = mode_value;
        for key_name in ["h", "j", "k", "l", "H", "J", "K", "L"] {
            assert!(take_mode_action(&mut mode, &key(key_name)).is_some());
            assert_eq!(mode, mode_value, "{mode_value:?} {key_name}");
        }
        assert_eq!(
            take_mode_action(&mut mode, &key("escape")),
            Some(ModeAction::Exit)
        );
        assert_eq!(mode, CommandMode::Normal);
    }
    // Arrows in tab mode switch tabs without leaving the menu until Escape.
    let mut tab = CommandMode::Tab;
    assert_eq!(
        take_mode_action(&mut tab, &key("left")),
        Some(ModeAction::PreviousTab)
    );
    assert_eq!(tab, CommandMode::Tab);
    assert_eq!(
        take_mode_action(&mut tab, &key("right")),
        Some(ModeAction::NextTab)
    );
    assert_eq!(tab, CommandMode::Tab);
    assert_eq!(
        take_mode_action(&mut tab, &key("escape")),
        Some(ModeAction::Exit)
    );
    assert_eq!(tab, CommandMode::Normal);
}
#[test]
fn font_zoom_shortcuts_and_resize_menu_keys() {
    let key = |name: &str| gpui::Keystroke {
        key: name.into(),
        ..Default::default()
    };
    let mut chord = gpui::Keystroke {
        key: "=".into(),
        ..Default::default()
    };
    if cfg!(target_os = "macos") {
        chord.modifiers.platform = true;
    } else {
        chord.modifiers.control = true;
        chord.modifiers.shift = true;
    }
    for name in ["=", "+"] {
        chord.key = name.into();
        assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::FontIncrease));
    }
    for name in ["-", "_"] {
        chord.key = name.into();
        assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::FontDecrease));
    }
    // Plain keys stay terminal input.
    assert_eq!(global_shortcut(&key("-")), None);
    assert_eq!(global_shortcut(&key("=")), None);

    // In the resize menu + and - zoom and keep the menu open until Esc / Enter.
    let mut mode = CommandMode::Resize;
    for (name, expected) in [
        ("+", ModeAction::FontIncrease),
        ("=", ModeAction::FontIncrease),
        ("-", ModeAction::FontDecrease),
    ] {
        assert_eq!(take_mode_action(&mut mode, &key(name)), Some(expected));
        assert_eq!(mode, CommandMode::Resize);
    }
    assert_eq!(
        take_mode_action(&mut mode, &key("enter")),
        Some(ModeAction::Exit)
    );
    assert_eq!(mode, CommandMode::Normal);
    // The other menus do not zoom.
    for other in [CommandMode::Tab, CommandMode::Pane] {
        assert_eq!(mode_action(other, &key("+")), None);
    }
    assert_eq!(stepped_font_size(14., FONT_STEP), 15.);
    assert_eq!(stepped_font_size(MAX_FONT_SIZE, FONT_STEP), MAX_FONT_SIZE);
    assert_eq!(stepped_font_size(MIN_FONT_SIZE, -FONT_STEP), MIN_FONT_SIZE);
}

#[test]
fn e_resets_the_name_in_the_tab_and_pane_menus_only() {
    let key = gpui::Keystroke {
        key: "e".into(),
        ..Default::default()
    };
    assert_eq!(
        mode_action(CommandMode::Tab, &key),
        Some(ModeAction::ResetTabName)
    );
    assert_eq!(
        mode_action(CommandMode::Pane, &key),
        Some(ModeAction::ResetPaneName)
    );
    assert_eq!(mode_action(CommandMode::Resize, &key), None);
}
