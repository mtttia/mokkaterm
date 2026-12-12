use super::*;
/// Legacy encoding (no keyboard protocol requested).
fn key_bytes(k: &gpui::Keystroke, application_cursor: bool) -> Option<Vec<u8>> {
    keyboard::encode(
        k,
        false,
        keyboard::KeyModes {
            application_cursor,
            ..Default::default()
        },
    )
}

/// Shortcut for a key press with the default bindings of the current platform.
fn global_shortcut(k: &gpui::Keystroke) -> Option<GlobalShortcut> {
    Bindings::new(&Preferences::default()).lookup(k)
}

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
fn capslock_upper_cases_letters_only() {
    let typed = |key: &str, ch: &str, shift: bool, control: bool| {
        let mut k = gpui::Keystroke {
            key: key.into(),
            key_char: (!control).then(|| ch.into()),
            ..Default::default()
        };
        k.modifiers.shift = shift;
        k.modifiers.control = control;
        k
    };
    let bytes = |k: &gpui::Keystroke, caps| key_bytes(&with_capslock(k, caps), false);
    assert_eq!(
        bytes(&typed("a", "a", false, false), true),
        Some(b"A".to_vec())
    );
    assert_eq!(
        bytes(&typed("a", "a", false, false), false),
        Some(b"a".to_vec())
    );
    // Shift with Caps Lock still gives upper case on macOS.
    assert_eq!(
        bytes(&typed("a", "A", true, false), true),
        Some(b"A".to_vec())
    );
    assert_eq!(
        bytes(&typed("è", "è", false, false), true),
        Some("È".as_bytes().to_vec())
    );
    assert_eq!(
        bytes(&typed("1", "1", false, false), true),
        Some(b"1".to_vec())
    );
    assert_eq!(
        bytes(&typed(";", ";", false, false), true),
        Some(b";".to_vec())
    );
    // Control chords are unchanged: Ctrl-C is still ETX.
    assert_eq!(bytes(&typed("c", "", false, true), true), Some(vec![3]));
    // Keys without text keep their escape sequences.
    let mut up = typed("up", "", false, false);
    up.key_char = None;
    assert_eq!(bytes(&up, true), Some(b"\x1b[A".to_vec()));
}

#[test]
fn keyboard_encodes_control_and_text() {
    let mut key = gpui::Keystroke {
        key: "c".into(),
        ..Default::default()
    };
    key.modifiers.control = true;
    assert_eq!(key_bytes(&key, false), Some(vec![3]));
    key.modifiers.control = false;
    key.key_char = Some("è".into());
    assert_eq!(key_bytes(&key, false), Some("è".as_bytes().to_vec()));
    key.modifiers.platform = true;
    assert_eq!(key_bytes(&key, false), None);
}

#[test]
fn palette_maps_indexed_and_true_color() {
    assert_eq!(color(Color::Indexed(1), 0), 0xd7786c);
    assert_eq!(color(Color::Indexed(196), 0), 0xff0000);
    assert_eq!(
        color(
            Color::Spec(alacritty_terminal::vte::ansi::Rgb { r: 1, g: 2, b: 3 }),
            0
        ),
        0x010203
    );
}
#[test]
fn paste_rejects_unsafe_multiline_and_wraps_bracketed_text() {
    assert!(paste_bytes("one\ntwo", false).is_none());
    assert_eq!(
        paste_bytes("a\x1b[201~b\nc", true),
        Some(b"\x1b[200~a[201~b\rc\x1b[201~".to_vec())
    );
    assert!(paste_bytes(&"a".repeat(65_537), true).is_none());
}
#[test]
fn arrows_follow_application_cursor_mode() {
    let key = gpui::Keystroke {
        key: "up".into(),
        ..Default::default()
    };
    assert_eq!(key_bytes(&key, false), Some(b"\x1b[A".to_vec()));
    assert_eq!(key_bytes(&key, true), Some(b"\x1bOA".to_vec()));
}
#[test]
fn option_arrows_send_word_motion_in_both_cursor_modes() {
    let mut key = gpui::Keystroke {
        key: "left".into(),
        ..Default::default()
    };
    key.modifiers.alt = true;
    for mode in [false, true] {
        assert_eq!(key_bytes(&key, mode), Some(b"\x1bb".to_vec()));
        key.key = "right".into();
        assert_eq!(key_bytes(&key, mode), Some(b"\x1bf".to_vec()));
        key.key = "left".into();
    }
    key.modifiers.alt = false;
    assert_eq!(key_bytes(&key, false), Some(b"\x1b[D".to_vec()));
    assert_eq!(key_bytes(&key, true), Some(b"\x1bOD".to_vec()));
}
#[test]
fn multiplexing_shortcuts_leave_option_arrows_for_shell_navigation() {
    let mut key = gpui::Keystroke {
        key: "d".into(),
        ..Default::default()
    };
    if cfg!(target_os = "macos") {
        key.modifiers.platform = true;
    } else {
        key.modifiers.control = true;
        key.modifiers.shift = true;
    }
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::SplitHorizontal));
    if cfg!(target_os = "macos") {
        key.modifiers.shift = true;
    } else {
        key.modifiers.alt = true;
    }
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::SplitVertical));
    key.key = "left".into();
    key.modifiers.alt = true;
    assert_eq!(
        global_shortcut(&key),
        Some(GlobalShortcut::MovePanePrevious)
    );
    key.modifiers = Default::default();
    key.modifiers.alt = true;
    assert_eq!(global_shortcut(&key), None);
    assert_eq!(key_bytes(&key, false), Some(b"\x1bb".to_vec()));
}
#[test]
#[cfg(unix)]
fn option_arrows_edit_a_zsh_command_over_a_pty() -> anyhow::Result<()> {
    use std::io::{Read, Write};
    use std::time::{Duration, Instant};

    if !std::path::Path::new("/bin/zsh").exists() {
        return Ok(());
    }
    let mut command = CommandBuilder::new("/bin/zsh");
    command.args(["-f", "-i"]);
    command.env("TERM", "xterm-256color");
    let session = mokkaterm_pty::PtySession::spawn(command, PtySize::default())?;
    let mut reader = session.reader()?;
    let mut writer = session.take_writer()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = [0; 1024];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    writer.write_all(b"PS1='MOKKA_READY> '\r")?;
    writer.flush()?;
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut observed = Vec::new();
    while !observed
        .windows(b"MOKKA_READY> ".len())
        .any(|w| w == b"MOKKA_READY> ")
    {
        observed.extend(rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))?);
    }
    let mut key = gpui::Keystroke {
        key: "left".into(),
        ..Default::default()
    };
    key.modifiers.alt = true;
    writer.write_all(b"echo RESULT:one two")?;
    writer.write_all(&key_bytes(&key, true).unwrap())?;
    writer.write_all(b"X")?;
    key.key = "right".into();
    writer.write_all(&key_bytes(&key, true).unwrap())?;
    writer.write_all(b"Y\r")?;
    writer.flush()?;
    observed.clear();
    while !observed
        .windows(b"\r\nRESULT:one XtwoY\r\n".len())
        .any(|w| w == b"\r\nRESULT:one XtwoY\r\n")
    {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(bytes) => observed.extend(bytes),
            Err(error) => anyhow::bail!(
                "zsh word motion failed: {error}; output: {:?}",
                String::from_utf8_lossy(&observed)
            ),
        }
    }
    Ok(())
}
#[test]
fn wheel_routes_follow_terminal_modes() {
    let mut terminal = Terminal::new(Size {
        columns: 80,
        lines: 24,
    })
    .unwrap();
    assert_eq!(
        wheel_route(*terminal.term().mode(), false),
        WheelRoute::History
    );
    terminal.advance(b"\x1b[?1049h");
    assert_eq!(
        wheel_route(*terminal.term().mode(), false),
        WheelRoute::Alternate
    );
    assert_eq!(alternate_scroll_bytes(true, false), b"\x1b[A");
    assert_eq!(alternate_scroll_bytes(false, true), b"\x1bOB");
    terminal.advance(b"\x1b[?1000h\x1b[?1006h");
    let mode = *terminal.term().mode();
    assert_eq!(wheel_route(mode, false), WheelRoute::Mouse);
    assert_eq!(wheel_route(mode, true), WheelRoute::History);
    terminal.advance(b"\x1b[?1000l\x1b[?1007l");
    assert_eq!(
        wheel_route(*terminal.term().mode(), false),
        WheelRoute::History
    );
}

#[test]
fn wheel_reports_sgr_legacy_utf8_and_modifiers() {
    let point = Point::new(Line(7), Column(12));
    let mut modifiers = gpui::Modifiers::default();
    assert_eq!(
        wheel_mouse_bytes(point, TermMode::SGR_MOUSE, true, modifiers),
        Some(b"\x1b[<64;13;8M".to_vec())
    );
    modifiers.alt = true;
    modifiers.control = true;
    assert_eq!(
        wheel_mouse_bytes(point, TermMode::SGR_MOUSE, false, modifiers),
        Some(b"\x1b[<89;13;8M".to_vec())
    );
    assert_eq!(
        wheel_mouse_bytes(point, TermMode::empty(), true, gpui::Modifiers::default()),
        Some(vec![27, b'[', b'M', 96, 45, 40])
    );
    let wide = Point::new(Line(0), Column(250));
    assert_eq!(
        wheel_mouse_bytes(wide, TermMode::empty(), true, gpui::Modifiers::default()),
        None
    );
    assert_eq!(
        wheel_mouse_bytes(wide, TermMode::UTF8_MOUSE, true, gpui::Modifiers::default()),
        Some("\x1b[M`ě!".as_bytes().to_vec())
    );
}

#[test]
fn wheel_accumulates_fractions_and_resets_on_direction_or_route_change() {
    let mut wheel = WheelAccumulator::default();
    assert_eq!(wheel.consume(WheelRoute::Mouse, 0.4), 0);
    assert_eq!(wheel.consume(WheelRoute::Mouse, 0.7), 1);
    assert_eq!(wheel.consume(WheelRoute::Mouse, -0.5), 0);
    assert_eq!(wheel.consume(WheelRoute::Mouse, -0.5), -1);
    assert_eq!(wheel.consume(WheelRoute::Mouse, 0.8), 0);
    assert_eq!(wheel.consume(WheelRoute::History, 0.4), 0);
    assert_eq!(wheel.consume(WheelRoute::History, 0.6), 1);
    assert_eq!(wheel.consume(WheelRoute::History, 500.), 100);
}

#[test]
fn mouse_encodes_sgr_and_legacy_events() {
    let point = Point::new(Line(1), Column(2));
    assert_eq!(
        mouse_bytes(point, true, false, false),
        Some(b"\x1b[<0;3;2M".to_vec())
    );
    assert_eq!(
        mouse_bytes(point, true, true, false),
        Some(b"\x1b[<0;3;2m".to_vec())
    );
    assert_eq!(
        mouse_bytes(point, false, false, false),
        Some(vec![27, b'[', b'M', 32, 35, 34])
    );
}
#[test]
fn automatic_font_prefers_installed_nerd_and_respects_explicit() {
    let fonts = vec!["Menlo".to_string(), "MesloLGS Nerd Font Mono".to_string()];
    assert_eq!(choose_font("auto", &fonts), "MesloLGS Nerd Font Mono");
    assert_eq!(choose_font("My Custom Font", &fonts), "My Custom Font");
    assert_eq!(
        choose_font("auto", &[]),
        if cfg!(target_os = "macos") {
            "Menlo"
        } else {
            "monospace"
        }
    );
}
#[test]
fn identical_cells_are_grouped_without_losing_width_or_unicode() {
    let mut terminal = Terminal::new(Size {
        columns: 80,
        lines: 4,
    })
    .unwrap();
    terminal.advance("hello界".as_bytes());
    let runs = line_runs(&terminal, 0, 80, 0, 0xffffff, 0x00ff00, false);
    assert!(runs.len() <= 3, "{} runs for a simple line", runs.len());
    assert_eq!(runs.iter().map(|run| run.columns).sum::<usize>(), 80);
    assert!(runs.iter().any(|run| run.text.contains("hello界")));
    assert!(runs.iter().any(|run| run.style.background == 0x00ff00));
}
#[test]
fn color_changes_split_runs_without_changing_cell_positions() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 2,
    })
    .unwrap();
    terminal.advance(b"one\x1b[31mtwo\x1b[0mthree");
    let runs = line_runs(&terminal, 0, 20, 0, 0xffffff, 0x00ff00, false);
    assert!(
        runs.iter()
            .any(|run| run.text == "two" && run.style.foreground == 0xd7786c)
    );
    assert_eq!(runs.iter().map(|run| run.columns).sum::<usize>(), 20);
}
#[test]
#[ignore = "manual headless renderer microbenchmark"]
fn measure_grouping_for_typical_terminal() {
    let mut terminal = Terminal::new(Size {
        columns: 120,
        lines: 40,
    })
    .unwrap();
    for _ in 0..39 {
        terminal.advance("\x1b[32muser\x1b[0m ~/project ❯ git status\r\n".as_bytes());
    }
    let start = std::time::Instant::now();
    let mut count = 0;
    for _ in 0..100 {
        for row in 0..40 {
            count += std::hint::black_box(line_runs(
                &terminal, row, 120, 0x17191d, 0xe4e3dd, 0xa4c9ab, false,
            ))
            .len();
        }
    }
    eprintln!(
        "100 frames 120x40: {} runs, {:?} (unoptimized build, no GUI)",
        count,
        start.elapsed()
    );
    assert!(count < 100 * 120 * 40);
}
#[test]
fn terminal_palette_changes_affect_rendered_runs() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 2,
    })
    .unwrap();
    terminal.advance(b"\x1b]4;1;rgb:12/34/56\x07\x1b[31mX");
    let runs = line_runs(&terminal, 0, 20, 0, 0xffffff, 0x00ff00, false);
    assert!(
        runs.iter()
            .any(|run| run.text == "X" && run.style.foreground == 0x123456)
    );
}
#[test]
fn ghostty_palette_renders_ansi_and_respects_dynamic_overrides() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 2,
    })
    .unwrap();
    terminal.advance(b"\x1b[31mred\x1b[38;5;12mblue");
    let runs = line_runs(&terminal, 0, 20, 0x282c34, 0xffffff, 0xffffff, true);
    assert!(
        runs.iter()
            .any(|r| r.text == "red" && r.style.foreground == 0xcc6666)
    );
    assert!(
        runs.iter()
            .any(|r| r.text == "blue" && r.style.foreground == 0x7aa6da)
    );
    terminal.advance(b"\x1b]4;1;rgb:12/34/56\x07");
    let runs = line_runs(&terminal, 0, 20, 0x282c34, 0xffffff, 0xffffff, true);
    assert!(
        runs.iter()
            .any(|r| r.text == "red" && r.style.foreground == 0x123456)
    );
    assert_eq!(
        palette_color(Color::Indexed(200), 0, true),
        color(Color::Indexed(200), 0)
    );
}
#[test]
fn theme_follows_system_and_respects_explicit_choice() {
    assert_eq!(
        resolved_theme(Theme::System, gpui::WindowAppearance::Light),
        Theme::Light
    );
    assert_eq!(
        resolved_theme(Theme::System, gpui::WindowAppearance::VibrantDark),
        Theme::Dark
    );
    assert_eq!(
        resolved_theme(Theme::Dark, gpui::WindowAppearance::Light),
        Theme::Dark
    );
    assert_eq!(
        resolved_theme(Theme::Light, gpui::WindowAppearance::Dark),
        Theme::Light
    );
}
#[test]
fn selected_terminal_palettes_follow_the_resolved_mode() {
    let mut prefs = Preferences::default();
    prefs.appearance.dark_palette = "dusk".into();
    prefs.appearance.light_palette = "paper".into();
    assert_eq!(terminal_palette(Theme::Dark, &prefs).background, 0x252321);
    assert_eq!(terminal_palette(Theme::Light, &prefs).background, 0xfaf6ef);
    assert_eq!(terminal_palette(Theme::Dark, &prefs).cursor, 0xa8c6a0);
}
#[test]
fn mokka_is_the_default_global_theme_and_drives_the_chrome() {
    let prefs = Preferences::default();
    let palette = terminal_palette(Theme::Dark, &prefs);
    assert_eq!(palette, DARK_PALETTES[0].palette());
    assert_eq!(DARK_PALETTES[0].id, "mokka");
    let chrome = palette.chrome();
    assert_eq!(chrome.accent, 0xe39b45);
    assert_eq!(chrome.text, palette.foreground);
    assert_ne!(chrome.bar, chrome.bg);
    // Every theme yields a distinct chrome so a theme change repaints the whole window.
    let dusk = DARK_PALETTES
        .iter()
        .find(|p| p.id == "dusk")
        .unwrap()
        .palette()
        .chrome();
    assert_ne!(dusk.bar, chrome.bar);
    assert_eq!(
        terminal_palette(Theme::Light, &prefs),
        LIGHT_PALETTES[0].palette()
    );
    assert_eq!(LIGHT_PALETTES[0].id, "latte");
    assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
    assert_eq!(mix(0x102030, 0x102030, 0.7), 0x102030);
}
fn sample_theme(name: &str, mode: ThemeVariant) -> mokkaterm_config::CustomTheme {
    mokkaterm_config::CustomTheme {
        name: name.into(),
        mode,
        background: "#010203".into(),
        foreground: "#fafbfc".into(),
        cursor: "#ff0000".into(),
        window: "#111111".into(),
        bar: "#222222".into(),
        muted: "#777777".into(),
        selected: "#333333".into(),
        accent: "#00ff00".into(),
        border: "#444444".into(),
    }
}
#[test]
fn custom_themes_override_every_colour_and_appear_in_the_lists() {
    let mut prefs = Preferences::default();
    prefs
        .themes
        .insert("mine".into(), sample_theme("Mine", ThemeVariant::Dark));
    prefs.appearance.dark_palette = "mine".into();
    let palette = terminal_palette(Theme::Dark, &prefs);
    assert_eq!(
        palette.fields(),
        [
            0x010203, 0xfafbfc, 0xff0000, 0x111111, 0x222222, 0x777777, 0x333333, 0x00ff00,
            0x444444
        ]
    );
    assert!(!palette.ghostty);
    let chrome = palette.chrome();
    assert_eq!(
        (chrome.bg, chrome.bar, chrome.accent, chrome.border),
        (0x111111, 0x222222, 0x00ff00, 0x444444)
    );
    let dark = theme_entries(&prefs, ThemeVariant::Dark);
    assert_eq!(dark.len(), DARK_PALETTES.len() + 1);
    assert!(dark.last().is_some_and(|e| e.id == "mine" && !e.builtin));
    assert_eq!(
        theme_entries(&prefs, ThemeVariant::Light).len(),
        LIGHT_PALETTES.len()
    );
    // A missing theme falls back to the first built-in one.
    prefs.themes.clear();
    assert_eq!(
        terminal_palette(Theme::Dark, &prefs),
        DARK_PALETTES[0].palette()
    );
}
#[test]
fn every_dynamic_translation_key_exists() {
    // `t` asserts on a missing key in debug builds.
    for spec in mokkaterm_config::shortcuts::ACTIONS {
        assert!(!t(&format!("action.{}", spec.id)).is_empty());
        assert!(!t(&format!("group.{}", spec.group)).is_empty());
    }
    for (id, _, _) in mokkaterm_config::shortcuts::FIXED {
        assert!(!t(&format!("fixed.{id}")).is_empty());
    }
    for field in THEME_FIELDS {
        assert!(!t(&format!("theme_field.{field}")).is_empty());
        assert!(!t(&format!("theme_field.{field}.help")).is_empty());
    }
    assert_eq!(tr("pane.default_name", &[("number", "2")]), "Pane 2");
}
#[test]
fn hsl_conversion_round_trips_and_handles_extremes() {
    for color in [
        0x000000, 0xffffff, 0xe39b45, 0x1f130d, 0x71d7ce, 0x808080, 0xff0000,
    ] {
        let (h, s, l) = settings::rgb_to_hsl(color);
        let back = settings::hsl_to_rgb(h, s, l);
        for shift in [16, 8, 0] {
            let a = ((color >> shift) & 0xff) as i32;
            let b = ((back >> shift) & 0xff) as i32;
            assert!((a - b).abs() <= 1, "{color:06x} -> {back:06x}");
        }
    }
    assert_eq!(settings::hsl_to_rgb(0., 1., 0.5), 0xff0000);
    assert_eq!(settings::hsl_to_rgb(120., 1., 0.5), 0x00ff00);
    assert_eq!(settings::hsl_to_rgb(240., 1., 0.5), 0x0000ff);
    assert_eq!(settings::hsl_to_rgb(50., 0.4, 0.), 0x000000);
    assert_eq!(settings::hsl_to_rgb(50., 0.4, 1.), 0xffffff);
}
#[test]
fn every_shortcut_action_is_wired_and_defaults_do_not_conflict() {
    use mokkaterm_config::shortcuts::ACTIONS;
    for spec in ACTIONS {
        let action = GlobalShortcut::from_id(spec.id);
        assert!(action.is_some(), "{} is not wired", spec.id);
        assert_eq!(action.map(GlobalShortcut::id), Some(spec.id));
    }
    for mac in [true, false] {
        let bindings = Bindings::for_platform(&Preferences::default(), mac);
        for spec in ACTIONS {
            for chord in spec.defaults(mac) {
                let key = gpui::Keystroke {
                    key: chord.key.clone(),
                    modifiers: gpui::Modifiers {
                        platform: chord.platform,
                        control: chord.control,
                        alt: chord.alt,
                        shift: chord.shift,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                assert_eq!(
                    bindings.lookup(&key),
                    GlobalShortcut::from_id(spec.id),
                    "{} {mac}",
                    spec.id
                );
            }
        }
    }
}
#[test]
fn user_shortcuts_replace_defaults_and_are_captured_from_keystrokes() {
    let mut prefs = Preferences::default();
    prefs
        .shortcuts
        .insert("tab.new".into(), "cmd+shift+n".into());
    let bindings = Bindings::for_platform(&prefs, true);
    let press = |key: &str, platform: bool, shift: bool| gpui::Keystroke {
        key: key.into(),
        modifiers: gpui::Modifiers {
            platform,
            shift,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        bindings.lookup(&press("n", true, true)),
        Some(GlobalShortcut::NewTab)
    );
    // The old default no longer opens a tab.
    assert_eq!(bindings.lookup(&press("t", true, false)), None);
    assert_eq!(bindings.label(GlobalShortcut::NewTab), "⇧ ⌘ N");
    // Shifted symbols match their base key.
    assert_eq!(
        bindings.lookup(&press("}", true, true)),
        Some(GlobalShortcut::NextTab)
    );
    let chord = bindings::chord_from_keystroke(&press("_", true, true)).unwrap();
    assert_eq!(chord.to_config(), "cmd+shift+-");
    assert!(
        bindings::chord_from_keystroke(&press("t", false, false))
            .is_some_and(|c| !c.is_valid_binding())
    );
}
#[test]
fn keyboard_shortcuts_do_not_conflict_with_regular_input() {
    let mut key = gpui::Keystroke {
        key: "t".into(),
        ..Default::default()
    };
    assert_eq!(global_shortcut(&key), None);
    if cfg!(target_os = "macos") {
        key.modifiers.platform = true;
    } else {
        key.modifiers.control = true;
        key.modifiers.shift = true;
    }
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::NewTab));
    key.key = "w".into();
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::CloseTab));
    key.key = ",".into();
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::Settings));
    key.modifiers = Default::default();
    key.modifiers.control = true;
    key.key = "tab".into();
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::NextTab));
    key.modifiers.shift = true;
    assert_eq!(global_shortcut(&key), Some(GlobalShortcut::PreviousTab));
}
