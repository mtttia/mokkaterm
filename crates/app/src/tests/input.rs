use super::*;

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

fn key_event(key: &str, key_char: Option<&str>, modifiers: gpui::Modifiers) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: gpui::Keystroke {
            key: key.into(),
            key_char: key_char.map(str::to_owned),
            modifiers,
        },
        is_held: false,
    }
}

#[test]
fn typing_into_a_field_appends_deletes_and_respects_the_limit() {
    let none = gpui::Modifiers::default();
    let mut text = String::new();
    assert!(type_into(
        &mut text,
        &key_event("a", Some("a"), none),
        false,
        4
    ));
    assert!(type_into(
        &mut text,
        &key_event("b", Some("b"), none),
        true,
        4
    ));
    assert_eq!(text, "aB");
    assert!(type_into(
        &mut text,
        &key_event("backspace", None, none),
        false,
        4
    ));
    assert_eq!(text, "a");
    assert!(!type_into(
        &mut String::new(),
        &key_event("backspace", None, none),
        false,
        4
    ));
    // The limit counts bytes and a refused key leaves the text alone.
    let mut full = "abcd".to_owned();
    assert!(!type_into(
        &mut full,
        &key_event("e", Some("e"), none),
        false,
        4
    ));
    assert_eq!(full, "abcd");
    // Shortcuts and control characters are not text.
    let command = gpui::Modifiers {
        platform: true,
        ..none
    };
    assert!(!type_into(
        &mut text,
        &key_event("g", Some("g"), command),
        false,
        4
    ));
    assert!(!type_into(
        &mut text,
        &key_event("enter", Some("\n"), none),
        false,
        4
    ));
    assert_eq!(text, "a");
}

#[test]
fn dropped_files_are_typed_as_escaped_paths() {
    let paths = |list: &[&str]| {
        list.iter()
            .map(std::path::PathBuf::from)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        dropped_paths_text(&paths(&["/tmp/a.txt"])).as_deref(),
        Some("/tmp/a.txt ")
    );
    assert_eq!(
        dropped_paths_text(&paths(&["/My Files/it's (1).png", "/tmp/$HOME;rm"])).as_deref(),
        Some(r"/My\ Files/it\'s\ \(1\).png /tmp/\$HOME\;rm ")
    );
    assert_eq!(
        dropped_paths_text(&paths(&["/tmp/caffè\\crema"])).as_deref(),
        Some("/tmp/caffè\\\\crema ")
    );
    // A newline in a name would run what follows it.
    assert_eq!(dropped_paths_text(&paths(&["/tmp/ok", "/tmp/a\nrm"])), None);
}
