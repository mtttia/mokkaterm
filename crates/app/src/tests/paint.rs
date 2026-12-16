use super::*;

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
fn search_matches_are_highlighted_and_the_current_one_stands_out() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 3,
    })
    .unwrap();
    terminal.advance(b"ab cd ab");
    terminal.set_search("ab");
    let backgrounds: Vec<(String, u32, bool)> =
        line_runs(&terminal, 0, 20, 0, 0xffffff, 0x00ff00, false)
            .into_iter()
            .map(|run| (run.text, run.style.background, run.style.default_background))
            .collect();
    // The newest match is the current one; the older one is a plain match.
    assert_eq!(backgrounds[0], ("ab".to_owned(), MATCH_BACKGROUND, false));
    assert_eq!(backgrounds[2].0, "ab");
    assert_eq!(backgrounds[2].1, CURRENT_MATCH_BACKGROUND);
    // Without a search nothing is highlighted.
    terminal.clear_search();
    let runs = line_runs(&terminal, 0, 20, 0, 0xffffff, 0x00ff00, false);
    assert!(
        runs.iter()
            .all(|run| run.style.background != MATCH_BACKGROUND)
    );
}

#[test]
fn a_program_can_ask_for_a_bar_or_an_underline_cursor() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 3,
    })
    .unwrap();
    terminal.advance(b"ab\r\ncd");
    // The block is drawn by recolouring its cell, not on top of it.
    assert_eq!(cursor_mark(&terminal, 3, 10., 20.), None);
    let inverted = |terminal: &Terminal| {
        line_runs(terminal, 1, 20, 0, 0xffffff, 0x00ff00, false)
            .iter()
            .any(|run| run.style.background == 0x00ff00)
    };
    assert!(inverted(&terminal));

    terminal.advance(b"\x1b[6 q");
    let bar = cursor_mark(&terminal, 3, 10., 20.).unwrap();
    assert_eq!((bar.x, bar.y, bar.width, bar.height), (20., 20., 2., 20.));
    assert!(!inverted(&terminal));

    terminal.advance(b"\x1b[4 q");
    let line = cursor_mark(&terminal, 3, 10., 20.).unwrap();
    assert_eq!(
        (line.x, line.y, line.width, line.height),
        (20., 38., 10., 2.)
    );

    // Hidden by the program: no cursor at all. Then back to the default block.
    terminal.advance(b"\x1b[?25l");
    assert_eq!(cursor_mark(&terminal, 3, 10., 20.), None);
    terminal.advance(b"\x1b[?25h\x1b[0 q");
    assert_eq!(cursor_mark(&terminal, 3, 10., 20.), None);
    assert!(inverted(&terminal));
}

#[test]
fn a_bar_cursor_scrolled_out_of_the_view_is_not_drawn() {
    let mut terminal = Terminal::new(Size {
        columns: 20,
        lines: 3,
    })
    .unwrap();
    terminal.advance(b"\x1b[6 q1\r\n2\r\n3\r\n4\r\n5");
    assert!(cursor_mark(&terminal, 3, 10., 20.).is_some());
    terminal.scroll(2);
    assert_eq!(cursor_mark(&terminal, 3, 10., 20.), None);
}
