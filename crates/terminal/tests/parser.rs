use alacritty_terminal::{
    event::Event,
    index::{Column, Line, Point},
    vte::ansi::{Color, NamedColor},
};
use mokkaterm_terminal::{Size, Terminal};

#[test]
fn parses_split_utf8_and_ansi_colours() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    terminal.advance(b"\x1b[31mA\xc3");
    terminal.advance(b"\xa8\x1b[0mB");
    let term = terminal.term();
    let grid = term.grid();
    assert_eq!(grid[Point::new(Line(0), Column(0))].c, 'A');
    assert_eq!(grid[Point::new(Line(0), Column(1))].c, 'è');
    assert_eq!(
        grid[Point::new(Line(0), Column(0))].fg,
        Color::Named(NamedColor::Red)
    );
    assert_eq!(
        grid[Point::new(Line(0), Column(2))].fg,
        Color::Named(NamedColor::Foreground)
    );
}

#[test]
fn returns_cursor_position_response_to_caller() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    let events = terminal.advance(b"abc\x1b[6n");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::PtyWrite(text) if text == "\x1b[1;4R"))
    );
}

#[test]
fn rejects_invalid_dimensions_and_keeps_valid_size() {
    assert!(
        Terminal::new(Size {
            columns: 1,
            lines: 4
        })
        .is_none()
    );
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    assert!(!terminal.resize(Size {
        columns: 20,
        lines: 0
    }));
    assert!(terminal.resize(Size {
        columns: 30,
        lines: 5
    }));
}

#[test]
fn alternate_screen_preserves_primary_screen() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    terminal.advance(b"primary\x1b[?1049h\x1b[Halt");
    assert_eq!(
        terminal.term().grid()[Point::new(Line(0), Column(0))].c,
        'a'
    );
    terminal.advance(b"\x1b[?1049l");
    assert_eq!(
        terminal.term().grid()[Point::new(Line(0), Column(0))].c,
        'p'
    );
}

#[test]
fn osc52_requests_are_disabled_by_default() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    let events = terminal.advance(b"\x1b]52;c;c2VjcmV0\x07\x1b]52;c;?\x07");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::ClipboardStore(..) | Event::ClipboardLoad(..)))
    );
}

#[test]
fn scrollback_is_bounded_and_dimensions_are_validated() {
    use alacritty_terminal::grid::Dimensions;
    let size = Size {
        columns: 10,
        lines: 2,
    };
    assert!(Terminal::with_scrollback(size, 10_001).is_none());
    assert!(
        Terminal::new(Size {
            columns: 401,
            lines: 2
        })
        .is_none()
    );
    let mut terminal = Terminal::with_scrollback(size, 3).unwrap();
    for _ in 0..30 {
        terminal.advance(b"line\r\n");
    }
    assert!(terminal.term().grid().history_size() <= 3);
}

#[test]
fn combining_and_wide_cells_are_preserved() {
    use alacritty_terminal::term::cell::Flags;
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    terminal.advance("e\u{301}界".as_bytes());
    let term = terminal.term();
    let grid = term.grid();
    let first = &grid[Point::new(Line(0), Column(0))];
    assert_eq!(first.c, 'e');
    assert_eq!(first.zerowidth(), Some(&['\u{301}'][..]));
    assert!(
        grid[Point::new(Line(0), Column(1))]
            .flags
            .contains(Flags::WIDE_CHAR)
    );
    assert!(
        grid[Point::new(Line(0), Column(2))]
            .flags
            .contains(Flags::WIDE_CHAR_SPACER)
    );
}

#[test]
fn selection_extracts_screen_text_and_scrolls_history() {
    let mut terminal = Terminal::with_scrollback(
        Size {
            columns: 20,
            lines: 2,
        },
        4,
    )
    .unwrap();
    terminal.advance(b"hello\r\nworld");
    terminal.start_selection(Point::new(Line(0), Column(0)));
    terminal.update_selection(Point::new(Line(0), Column(4)));
    assert_eq!(terminal.selected_text().as_deref(), Some("hello"));
    terminal.advance(b"\r\nthird");
    terminal.scroll(1);
    assert_eq!(terminal.term().grid().display_offset(), 1);
    terminal.scroll_to_bottom();
    assert_eq!(terminal.term().grid().display_offset(), 0);
}

#[test]
fn oversized_osc_is_cancelled_across_chunks_and_parser_recovers() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 3,
    })
    .unwrap();
    terminal.advance(b"\x1b]2;");
    let mut events = Vec::new();
    for _ in 0..12 {
        events.extend(terminal.advance(&[b'a'; 1024]));
    }
    events.extend(terminal.advance(b"\x1b\\ok"));
    assert!(!events.iter().any(|event| matches!(event, Event::Title(_))));
    let term = terminal.term();
    assert_eq!(term.grid()[Point::new(Line(0), Column(0))].c, 'o');
    assert_eq!(term.grid()[Point::new(Line(0), Column(1))].c, 'k');
}

#[test]
fn short_osc_title_is_not_blocked() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 3,
    })
    .unwrap();
    terminal.advance(b"\x1b]2;test");
    let events = terminal.advance(b" title\x07");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Title(s) if s == "test title"))
    );
}

#[test]
fn nested_osc_escape_does_not_bypass_limit() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 3,
    })
    .unwrap();
    terminal.advance(b"\x1b]0;first\x1b]2;");
    let mut events = Vec::new();
    for _ in 0..8 {
        events.extend(terminal.advance(&[b'a'; 1024]));
    }
    events.extend(terminal.advance(b"\x07z"));
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::Title(s) if s.len() > 4096))
    );
    assert_eq!(
        terminal.term().grid()[Point::new(Line(0), Column(0))].c,
        'z'
    );
}

#[test]
fn malformed_input_and_repeated_resize_remain_usable() {
    let mut terminal = Terminal::with_scrollback(
        Size {
            columns: 20,
            lines: 4,
        },
        4,
    )
    .unwrap();
    for i in 0..200 {
        terminal.advance(&[0xff, 0xfe, 0x1b, b'[', b'9', b'9', b'9', b'9', b';', b'm']);
        assert!(terminal.resize(Size {
            columns: 20 + (i % 3),
            lines: 3 + (i % 2)
        }));
    }
    terminal.advance(b"\x1b[0m\x1b[Hok");
    assert_eq!(
        terminal.term().grid()[Point::new(Line(0), Column(0))].c,
        'o'
    );
}

#[test]
fn prompt_color_and_size_queries_are_exposed_to_host() {
    let mut terminal = Terminal::new(Size {
        columns: 80,
        lines: 24,
    })
    .unwrap();
    let events = terminal.advance(b"\x1b]10;?\x07\x1b]11;?\x07\x1b[14t\x1b[18t");
    assert!(events.iter().any(
        |e| matches!(e, Event::ColorRequest(index, _) if *index == NamedColor::Foreground as usize)
    ));
    assert!(events.iter().any(
        |e| matches!(e, Event::ColorRequest(index, _) if *index == NamedColor::Background as usize)
    ));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::TextAreaSizeRequest(_)))
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::PtyWrite(text) if text == "\x1b[8;24;80t"))
    );
}

#[test]
fn selection_extends_across_scrollback_and_can_be_resumed() {
    let mut terminal = Terminal::with_scrollback(
        Size {
            columns: 20,
            lines: 3,
        },
        10,
    )
    .unwrap();
    terminal.advance(b"one\r\ntwo\r\nthree\r\nfour\r\nfive");
    terminal.start_selection(Point::new(Line(1), Column(0)));
    terminal.update_selection(Point::new(Line(1), Column(3)));
    assert_eq!(terminal.selected_text().as_deref(), Some("four"));
    terminal.scroll(2);
    assert_eq!(terminal.term().grid().display_offset(), 2);
    assert!(terminal.has_selection());
    terminal.update_selection(Point::new(Line(-2), Column(0)));
    let selected = terminal.selected_text().unwrap();
    assert!(selected.contains("one"), "{selected:?}");
    assert!(selected.contains("two"), "{selected:?}");
    assert!(selected.contains("three"), "{selected:?}");
    assert!(selected.ends_with('f'), "{selected:?}");
    assert!(!selected.contains("five"), "{selected:?}");
    terminal.advance(b"\x1b[0m");
    terminal.update_selection(Point::new(Line(-1), Column(0)));
    let resumed = terminal.selected_text().unwrap();
    assert!(resumed.starts_with("two"), "{resumed:?}");
    assert!(resumed.ends_with('f'), "{resumed:?}");
}

#[test]
fn bell_is_reported_to_the_caller() {
    let mut terminal = mokkaterm_terminal::Terminal::new(mokkaterm_terminal::Size {
        columns: 80,
        lines: 24,
    })
    .unwrap();
    assert!(
        terminal
            .advance(b"\x07")
            .iter()
            .any(|event| matches!(event, Event::Bell))
    );
}
