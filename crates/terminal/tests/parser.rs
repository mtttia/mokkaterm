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
fn osc52_allows_clipboard_writes_but_never_reads() {
    use alacritty_terminal::term::ClipboardType;
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    // "secret" is written; the query and the selection ("p") clipboard are not honoured.
    let events = terminal.advance(b"\x1b]52;c;c2VjcmV0\x07\x1b]52;c;?\x07\x1b]52;p;b3RoZXI=\x07");
    let stored: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::ClipboardStore(kind, text) => Some((*kind, text.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(stored[0], (ClipboardType::Clipboard, "secret"));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::ClipboardLoad(..)))
    );
}

#[test]
fn large_osc52_copy_is_delivered_across_chunks_but_other_osc_stay_bounded() {
    fn base64(data: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in data.chunks(3) {
            let n = chunk
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    let text = "word ".repeat(10_000);
    let payload = base64(text.as_bytes());
    assert!(payload.len() > 4096);
    let mut sequence = format!("\x1b]52;c;{payload}\x07").into_bytes();
    let mut events = Vec::new();
    while !sequence.is_empty() {
        let rest = sequence.split_off(sequence.len().min(1000));
        events.extend(terminal.advance(&sequence));
        sequence = rest;
    }
    assert!(events.iter().any(|event| matches!(
        event,
        Event::ClipboardStore(_, stored) if *stored == text
    )));
    // Beyond the OSC 52 bound the payload is dropped and the parser recovers.
    terminal.advance(b"\x1b]52;c;");
    for _ in 0..600 {
        terminal.advance(&[b'A'; 1024]);
    }
    terminal.advance(b"\x07ok");
    assert_eq!(
        terminal.term().grid()[Point::new(Line(0), Column(0))].c,
        'o'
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

#[test]
fn double_click_selects_a_word_and_dragging_extends_by_words() {
    use mokkaterm_terminal::SelectionKind;
    let mut terminal = Terminal::new(Size {
        columns: 40,
        lines: 3,
    })
    .unwrap();
    terminal.advance(b"alpha beta/gamma (delta) tail");
    terminal.start_selection_with(Point::new(Line(0), Column(7)), SelectionKind::Word);
    assert_eq!(terminal.selected_text().as_deref(), Some("beta/gamma"));
    // Dragging forward keeps whole words.
    terminal.update_selection(Point::new(Line(0), Column(19)));
    assert_eq!(
        terminal.selected_text().as_deref(),
        Some("beta/gamma (delta")
    );
    // ... and backwards too, the anchor word stays selected.
    terminal.update_selection(Point::new(Line(0), Column(1)));
    assert_eq!(
        terminal.selected_text().as_deref(),
        Some("alpha beta/gamma")
    );
    // A single click afterwards goes back to character selection.
    terminal.start_selection_with(Point::new(Line(0), Column(1)), SelectionKind::Simple);
    terminal.update_selection(Point::new(Line(0), Column(3)));
    assert_eq!(terminal.selected_text().as_deref(), Some("lph"));
}

#[test]
fn triple_click_selects_the_line_without_the_trailing_newline() {
    use mokkaterm_terminal::SelectionKind;
    let mut terminal = Terminal::new(Size {
        columns: 40,
        lines: 4,
    })
    .unwrap();
    terminal.advance(b"first line\r\nsecond line\r\nthird");
    terminal.start_selection_with(Point::new(Line(1), Column(3)), SelectionKind::Line);
    assert_eq!(terminal.selected_text().as_deref(), Some("second line"));
    terminal.update_selection(Point::new(Line(2), Column(1)));
    assert_eq!(
        terminal.selected_text().as_deref(),
        Some("second line\nthird")
    );
    assert_eq!(SelectionKind::from_click_count(1), SelectionKind::Simple);
    assert_eq!(SelectionKind::from_click_count(2), SelectionKind::Word);
    assert_eq!(SelectionKind::from_click_count(3), SelectionKind::Line);
    assert_eq!(SelectionKind::from_click_count(7), SelectionKind::Line);
}

#[test]
fn kitty_keyboard_protocol_is_negotiated() {
    use alacritty_terminal::term::TermMode;
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    // Programs probe with `CSI ? u` and only enable the protocol on a reply.
    let reply = terminal.advance(b"\x1b[?u");
    assert!(
        reply
            .iter()
            .any(|e| matches!(e, Event::PtyWrite(text) if text == "\x1b[?0u")),
        "the terminal answers the kitty keyboard query"
    );
    terminal.advance(b"\x1b[>1u");
    assert!(
        terminal
            .term()
            .mode()
            .contains(TermMode::DISAMBIGUATE_ESC_CODES)
    );
    let reply = terminal.advance(b"\x1b[?u");
    assert!(
        reply
            .iter()
            .any(|e| matches!(e, Event::PtyWrite(text) if text == "\x1b[?1u"))
    );
    terminal.advance(b"\x1b[<u");
    assert!(
        !terminal
            .term()
            .mode()
            .contains(TermMode::DISAMBIGUATE_ESC_CODES)
    );
}

#[test]
fn modify_other_keys_is_tracked_across_chunks() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 4,
    })
    .unwrap();
    assert_eq!(terminal.modify_other_keys(), 0);
    terminal.advance(b"text\x1b[>4;");
    terminal.advance(b"2mmore");
    assert_eq!(terminal.modify_other_keys(), 2);
    terminal.advance(b"\x1b[>4;1m");
    assert_eq!(terminal.modify_other_keys(), 1);
    terminal.advance(b"\x1b[>4m");
    assert_eq!(terminal.modify_other_keys(), 0);
    terminal.advance(b"\x1b[>4;2m");
    terminal.advance(b"\x1bc");
    assert_eq!(terminal.modify_other_keys(), 0, "a full reset clears it");
    // Other `CSI >` sequences leave it alone.
    terminal.advance(b"\x1b[>4;2m\x1b[>1u\x1b[>5;1m");
    assert_eq!(terminal.modify_other_keys(), 2);
}
