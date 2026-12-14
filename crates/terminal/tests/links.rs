use alacritty_terminal::index::{Column, Line, Point};
use mokkaterm_terminal::{Size, Terminal};

fn terminal(columns: usize) -> Terminal {
    Terminal::new(Size { columns, lines: 6 }).unwrap()
}

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

#[test]
fn finds_a_web_address_in_plain_text() {
    let mut t = terminal(60);
    t.advance(b"see https://example.com/a/b?x=1#top for details\r\n");
    let link = t.link_at(at(0, 12)).unwrap();
    assert_eq!(link.uri, "https://example.com/a/b?x=1#top");
    assert_eq!((link.start, link.end), (at(0, 4), at(0, 34)));
    assert!(!link.explicit);
    // Outside the address there is no link.
    assert!(t.link_at(at(0, 1)).is_none());
    assert!(t.link_at(at(0, 38)).is_none());
}

#[test]
fn trailing_punctuation_and_unbalanced_brackets_are_not_part_of_the_address() {
    let mut t = terminal(70);
    t.advance(b"Go to http://example.org/x. Or (https://example.org/y). Done: http://a.io/(b)\r\n");
    assert_eq!(t.link_at(at(0, 10)).unwrap().uri, "http://example.org/x");
    assert_eq!(t.link_at(at(0, 38)).unwrap().uri, "https://example.org/y");
    // A bracket pair that belongs to the address stays.
    assert_eq!(
        t.link_at(at(0, 70 - 6)).map(|l| l.uri),
        Some("http://a.io/(b)".into())
    );
    // The full stop itself is not the link.
    assert!(t.link_at(at(0, 26)).is_none());
}

#[test]
fn recognises_mail_addresses_with_a_scheme() {
    let mut t = terminal(40);
    t.advance(b"write to mailto:me@example.com now\r\n");
    assert_eq!(t.link_at(at(0, 12)).unwrap().uri, "mailto:me@example.com");
}

#[test]
fn an_address_can_continue_over_a_wrapped_line() {
    let mut t = terminal(20);
    t.advance(b"https://example.com/a-long-path/file.html\r\n");
    let first = t.link_at(at(0, 3)).unwrap();
    let second = t.link_at(at(1, 3)).unwrap();
    assert_eq!(first.uri, "https://example.com/a-long-path/file.html");
    assert_eq!(first, second);
    assert_eq!((first.start, first.end.line), (at(0, 0), Line(2)));
}

#[test]
fn explicit_hyperlinks_lead_to_their_target_whatever_the_text() {
    let mut t = terminal(50);
    t.advance(b"go \x1b]8;;https://example.com/real\x1b\\click here\x1b]8;;\x1b\\ now\r\n");
    let link = t.link_at(at(0, 5)).unwrap();
    assert_eq!(link.uri, "https://example.com/real");
    assert!(link.explicit);
    assert_eq!((link.start, link.end), (at(0, 3), at(0, 12)));
    assert!(t.link_at(at(0, 2)).is_none());
    assert!(t.link_at(at(0, 13)).is_none());
}

#[test]
fn neighbouring_hyperlinks_with_different_targets_stay_apart() {
    let mut t = terminal(50);
    t.advance(
        b"\x1b]8;;https://a.example/\x1b\\one\x1b]8;;https://b.example/\x1b\\two\x1b]8;;\x1b\\\r\n",
    );
    assert_eq!(t.link_at(at(0, 1)).unwrap().uri, "https://a.example/");
    let two = t.link_at(at(0, 4)).unwrap();
    assert_eq!(two.uri, "https://b.example/");
    assert_eq!((two.start, two.end), (at(0, 3), at(0, 5)));
}

#[test]
fn an_explicit_link_wins_over_an_address_in_its_text() {
    let mut t = terminal(60);
    t.advance(b"\x1b]8;;https://evil.example/\x1b\\https://good.example/\x1b]8;;\x1b\\\r\n");
    let link = t.link_at(at(0, 5)).unwrap();
    assert_eq!(link.uri, "https://evil.example/");
    assert!(link.explicit);
}

#[test]
fn highlighting_marks_only_the_cells_of_the_range() {
    let mut t = terminal(40);
    t.advance(b"x https://example.com y\r\n");
    let link = t.link_at(at(0, 5)).unwrap();
    t.set_link_highlight(Some((link.start, link.end)));
    assert!(t.is_link_highlighted(at(0, 2)));
    assert!(t.is_link_highlighted(at(0, 20)));
    assert!(!t.is_link_highlighted(at(0, 1)));
    assert!(!t.is_link_highlighted(at(0, 22)));
    t.set_link_highlight(None);
    assert!(!t.is_link_highlighted(at(0, 5)));
}

#[test]
fn points_outside_the_grid_have_no_link() {
    let t = terminal(20);
    assert!(t.link_at(at(0, 50)).is_none());
    assert!(t.link_at(at(99, 0)).is_none());
    assert!(t.link_at(at(-99, 0)).is_none());
}
