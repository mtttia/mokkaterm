use mokkaterm_terminal::{Size, Terminal};

fn terminal() -> Terminal {
    Terminal::new(Size {
        columns: 10,
        lines: 4,
    })
    .unwrap()
}

/// Every line of the scrollback and the screen, without the trailing blanks.
fn contents(t: &mut Terminal) -> Vec<String> {
    use alacritty_terminal::{
        grid::Dimensions,
        index::{Column, Line},
    };
    let term = t.term();
    let mut lines: Vec<String> = (term.topmost_line().0..=term.bottommost_line().0)
        .map(|line| {
            (0..term.columns())
                .map(|column| term.grid()[Line(line)][Column(column)].c)
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

#[test]
fn clearing_keeps_only_the_line_being_typed_and_drops_the_history() {
    let mut t = terminal();
    for n in 0..20 {
        t.advance(format!("line {n}\r\n").as_bytes());
    }
    t.advance(b"$ ls");
    t.scroll(5);
    assert!(t.clear());
    assert_eq!(contents(&mut t), ["$ ls"]);
    assert_eq!(t.term_display_offset(), 0);
    // Typing goes on where the cursor was.
    t.advance(b" -l");
    assert_eq!(contents(&mut t), ["$ ls -l"]);
}

#[test]
fn clearing_keeps_a_wrapped_line_whole() {
    let mut t = terminal();
    t.advance(b"old\r\n$ echo abcdefghij");
    assert!(t.clear());
    assert_eq!(contents(&mut t), ["$ echo abc", "defghij"]);
}

#[test]
fn clearing_keeps_every_line_of_a_marked_prompt() {
    let mut t = terminal();
    t.advance(b"old\r\nold\r\n\x1b]133;A\x07~/project\r\n> \x1b]133;B\x07git");
    assert!(t.clear());
    assert_eq!(contents(&mut t), ["~/project", "> git"]);
}

#[test]
fn clearing_while_a_command_runs_drops_the_prompt_too() {
    let mut t = terminal();
    t.advance(b"\x1b]133;A\x07$ \x1b]133;B\x07tail\r\n\x1b]133;C\x07one\r\ntwo");
    assert!(t.clear());
    assert_eq!(contents(&mut t), ["two"]);
}

#[test]
fn a_selection_and_a_search_do_not_point_at_cleared_text() {
    let mut t = terminal();
    t.advance(b"needle\r\nneedle\r\n$ ");
    t.set_search("needle");
    t.start_selection(alacritty_terminal::index::Point::new(
        alacritty_terminal::index::Line(0),
        alacritty_terminal::index::Column(0),
    ));
    assert!(t.clear());
    assert!(!t.has_selection());
    assert_eq!(t.search_status().map(|status| status.total), Some(0));
}

#[test]
fn a_full_screen_program_is_left_alone() {
    let mut t = terminal();
    t.advance(b"\x1b[?1049hfull\r\nscreen");
    assert!(!t.clear());
    assert_eq!(contents(&mut t), ["full", "screen"]);
}

#[test]
fn clearing_works_without_a_scrollback() {
    let mut t = Terminal::with_scrollback(
        Size {
            columns: 10,
            lines: 4,
        },
        0,
    )
    .unwrap();
    t.advance(b"a\r\nb\r\nc\r\nd\r\n$ ");
    assert!(t.clear());
    assert_eq!(contents(&mut t), ["$"]);
}
