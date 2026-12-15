use std::time::Duration;

use mokkaterm_terminal::{ShellEvent, Size, Terminal, WorkingDirectory};

fn terminal() -> Terminal {
    Terminal::new(Size {
        columns: 30,
        lines: 6,
    })
    .unwrap()
}

/// One prompt, the command typed after it, and the output it printed, as a shell with
/// OSC 133 integration writes them.
fn command(t: &mut Terminal, text: &str, output: &str, status: i32) {
    t.advance(
        format!("\x1b]133;D;{status}\x07\x1b]133;A\x07$ \x1b]133;B\x07{text}\r\n").as_bytes(),
    );
    t.advance(format!("\x1b]133;C\x07{output}").as_bytes());
}

fn selection(t: &Terminal) -> Option<String> {
    t.selected_text()
}

#[test]
fn reads_the_working_directory_from_osc_7() {
    let mut t = terminal();
    assert_eq!(t.working_directory(), None);
    t.advance(b"\x1b]7;file://my-host/Users/me/My%20Projects/caf%C3%A9\x07");
    assert_eq!(
        t.working_directory(),
        Some(&WorkingDirectory {
            host: "my-host".into(),
            path: "/Users/me/My Projects/café".into()
        })
    );
    // The string terminator works as well, and a new report replaces the old one.
    t.advance(b"\x1b]7;file:///tmp\x1b\\");
    assert_eq!(t.working_directory().unwrap().path, "/tmp");
    assert_eq!(t.working_directory().unwrap().host, "");
}

#[test]
fn malformed_directories_are_ignored() {
    let mut t = terminal();
    t.advance(b"\x1b]7;file:///ok\x07");
    for bad in [
        &b"\x1b]7;http://example.com/x\x07"[..],
        b"\x1b]7;file://host-without-path\x07",
        b"\x1b]7;file:///bad%zz\x07",
        b"\x1b]7;file:///bad%ff\x07",
        b"\x1b]7;file:///nul%00byte\x07",
        b"\x1b]7;\x07",
    ] {
        t.advance(bad);
        assert_eq!(t.working_directory(), None, "{bad:?}");
        t.advance(b"\x1b]7;file:///ok\x07");
    }
}

#[test]
fn a_sequence_split_between_chunks_is_still_read() {
    let mut t = terminal();
    t.advance(b"\x1b]7;file:///usr/");
    assert_eq!(t.working_directory(), None);
    t.advance(b"local\x07");
    assert_eq!(t.working_directory().unwrap().path, "/usr/local");
}

#[test]
fn reports_the_end_of_a_command_with_its_status_and_duration() {
    let mut t = terminal();
    t.advance(b"\x1b]133;A\x07$ \x1b]133;B\x07");
    assert!(t.take_shell_events().is_empty());
    t.advance(b"\x1b]133;C\x07");
    std::thread::sleep(Duration::from_millis(20));
    t.advance(b"\x1b]133;D;2\x07");
    let events = t.take_shell_events();
    let [ShellEvent::CommandFinished { exit, duration }] = events.as_slice() else {
        panic!("{events:?}");
    };
    assert_eq!(*exit, Some(2));
    assert!(duration.unwrap() >= Duration::from_millis(20));
    assert!(t.take_shell_events().is_empty());
}

#[test]
fn a_command_without_a_start_mark_has_no_duration_and_no_status_is_fine() {
    let mut t = terminal();
    t.advance(b"\x1b]133;D\x07");
    assert_eq!(
        t.take_shell_events(),
        vec![ShellEvent::CommandFinished {
            exit: None,
            duration: None
        }]
    );
}

#[test]
fn the_terminal_notices_whether_the_shell_marks_prompts() {
    let mut t = terminal();
    assert!(!t.has_prompt_marks());
    t.advance(b"plain output\r\n");
    assert!(!t.has_prompt_marks());
    t.advance(b"\x1b]133;A\x07");
    assert!(t.has_prompt_marks());
}

#[test]
fn jumping_between_prompts_scrolls_to_their_lines() {
    let mut t = terminal();
    for n in 0..4 {
        command(
            &mut t,
            &format!("cmd{n}"),
            &format!("a\r\nb\r\nc\r\n{n}\r\n"),
            0,
        );
    }
    t.advance(b"\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07");
    assert_eq!(t.term_display_offset(), 0);
    // Back through the prompts, one by one, to the first one, which stays.
    let mut offsets = Vec::new();
    while t.jump_to_prompt(true) {
        offsets.push(t.term_display_offset());
    }
    assert!(offsets.len() >= 3, "{offsets:?}");
    assert!(offsets.windows(2).all(|pair| pair[0] < pair[1]));
    // Forward again, and past the last prompt back to the bottom.
    let mut moves = 0;
    while t.jump_to_prompt(false) {
        moves += 1;
        assert!(moves < 20);
    }
    assert_eq!(t.term_display_offset(), 0);
}

#[test]
fn selects_the_output_of_the_latest_command_that_printed_something() {
    let mut t = terminal();
    command(&mut t, "echo one", "one\r\n", 0);
    command(&mut t, "echo two", "two\r\nlines\r\n", 0);
    // An empty command line has no output: the selection skips it.
    t.advance(b"\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07\r\n");
    t.advance(b"\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07");
    assert!(t.select_last_output());
    assert_eq!(selection(&t).as_deref(), Some("two\nlines"));
}

#[test]
fn selecting_output_works_while_the_command_is_still_running() {
    let mut t = terminal();
    command(&mut t, "tail -f log", "first\r\nsecond\r\n", 0);
    assert!(t.select_last_output());
    assert_eq!(selection(&t).as_deref(), Some("first\nsecond"));
}

#[test]
fn without_marks_or_output_there_is_nothing_to_select_or_jump_to() {
    let mut t = terminal();
    t.advance(b"just text\r\n");
    assert!(!t.select_last_output());
    assert!(!t.jump_to_prompt(true));
    let mut t = terminal();
    t.advance(b"\x1b]133;A\x07$ \x1b]133;B\x07");
    assert!(!t.select_last_output());
}

#[test]
fn prompt_marks_follow_the_text_into_the_scrollback_and_the_prompt_text_stays_plain() {
    let mut t = terminal();
    command(&mut t, "ls", "x\r\n", 0);
    for _ in 0..40 {
        t.advance(b"filler\r\n");
    }
    t.advance(b"\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07");
    // The old prompt is far up in the history, and still found.
    assert!(t.jump_to_prompt(true));
    assert!(t.term_display_offset() > 0);
    // Marks are not links.
    for line in -45..6 {
        let point = alacritty_terminal::index::Point::new(
            alacritty_terminal::index::Line(line),
            alacritty_terminal::index::Column(0),
        );
        assert!(t.link_at(point).is_none());
    }
}

#[test]
fn an_oversized_sequence_does_not_break_the_marks_after_it() {
    let mut t = terminal();
    let mut big = b"\x1b]133;A;".to_vec();
    big.extend(std::iter::repeat_n(b'x', 10_000));
    big.push(7);
    t.advance(&big);
    command(&mut t, "ls", "ok\r\n", 0);
    t.advance(b"\x1b]133;D;0\x07\x1b]133;A\x07$ \x1b]133;B\x07");
    assert!(t.select_last_output());
    assert_eq!(selection(&t).as_deref(), Some("ok"));
}

#[test]
fn programs_can_ask_for_a_notification() {
    let mut t = terminal();
    t.advance(b"\x1b]9;Build finished\x07");
    t.advance(b"\x1b]777;notify;Codex;Task done\x1b\\");
    // The text is the program's: control characters go and the length is bounded.
    t.advance(b"\x1b]9;a\x01b\x07\x1b]777;notify;;only body\x07");
    let long = format!("\x1b]9;{}\x07", "x".repeat(500));
    t.advance(long.as_bytes());
    let events = t.take_shell_events();
    assert_eq!(
        events[..4],
        [
            ShellEvent::Notification {
                title: None,
                body: "Build finished".into()
            },
            ShellEvent::Notification {
                title: Some("Codex".into()),
                body: "Task done".into()
            },
            ShellEvent::Notification {
                title: None,
                body: "ab".into()
            },
            ShellEvent::Notification {
                title: None,
                body: "only body".into()
            },
        ]
    );
    match &events[4] {
        ShellEvent::Notification { body, .. } => assert_eq!(body.chars().count(), 200),
        other => panic!("{other:?}"),
    }
    assert_eq!(events.len(), 5);
}

#[test]
fn sequences_that_are_not_notifications_are_ignored() {
    let mut t = terminal();
    for ignored in [
        &b"\x1b]9;4;1;50\x07"[..], // ConEmu progress
        b"\x1b]9;9;/tmp\x07",      // ConEmu working directory
        b"\x1b]9;\x07",            // nothing to say
        b"\x1b]777;preexec\x07",   // other OSC 777 commands
        b"\x1b]777;notify;;\x07",
    ] {
        t.advance(ignored);
    }
    assert!(t.take_shell_events().is_empty());
}
