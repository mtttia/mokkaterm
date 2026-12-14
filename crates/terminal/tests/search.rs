use alacritty_terminal::index::{Column, Line, Point};
use mokkaterm_terminal::{MatchKind, Size, Terminal};

fn terminal(lines: usize) -> Terminal {
    Terminal::new(Size { columns: 20, lines }).unwrap()
}

/// `count` numbered lines, each one ending a line of its own.
fn fill(terminal: &mut Terminal, count: usize) {
    for n in 0..count {
        terminal.advance(format!("line {n:03}\r\n").as_bytes());
    }
}

fn at(line: i32, column: usize) -> Point {
    Point::new(Line(line), Column(column))
}

#[test]
fn finds_matches_in_the_scrollback_and_starts_from_the_newest() {
    let mut t = terminal(5);
    fill(&mut t, 40);
    t.set_search("line 0");
    let status = t.search_status().unwrap();
    // line 000 .. line 039 all contain "line 0".
    assert_eq!(status.total, 40);
    assert_eq!(status.current, Some(40));
    assert!(!status.truncated);
}

#[test]
fn smart_case_is_insensitive_until_an_upper_case_letter_is_typed() {
    let mut t = terminal(5);
    t.advance(b"Error error ERROR\r\n");
    t.set_search("error");
    assert_eq!(t.search_status().unwrap().total, 3);
    t.set_search("Error");
    assert_eq!(t.search_status().unwrap().total, 1);
}

#[test]
fn the_query_is_literal_text() {
    let mut t = terminal(5);
    t.advance(b"a.c abc (x) [y] a+b\r\n");
    t.set_search("a.c");
    assert_eq!(t.search_status().unwrap().total, 1);
    t.set_search("(x)");
    assert_eq!(t.search_status().unwrap().total, 1);
    t.set_search("[y]");
    assert_eq!(t.search_status().unwrap().total, 1);
    t.set_search("a+b");
    assert_eq!(t.search_status().unwrap().total, 1);
}

#[test]
fn an_empty_query_or_no_match_ends_up_without_a_current_match() {
    let mut t = terminal(5);
    t.advance(b"hello\r\n");
    t.set_search("");
    assert!(t.search_status().is_none());
    t.set_search("missing");
    let status = t.search_status().unwrap();
    assert_eq!((status.total, status.current), (0, None));
    t.step_search(true);
    assert_eq!(t.search_status().unwrap().current, None);
}

#[test]
fn stepping_wraps_around_in_both_directions() {
    let mut t = terminal(5);
    t.advance(b"x\r\nx\r\nx\r\n");
    t.set_search("x");
    assert_eq!(t.search_status().unwrap().current, Some(3));
    t.step_search(true);
    assert_eq!(t.search_status().unwrap().current, Some(2));
    t.step_search(true);
    t.step_search(true);
    assert_eq!(t.search_status().unwrap().current, Some(3));
    t.step_search(false);
    assert_eq!(t.search_status().unwrap().current, Some(1));
}

#[test]
fn going_to_an_old_match_scrolls_the_history_into_view() {
    let mut t = terminal(5);
    fill(&mut t, 60);
    t.set_search("line 003");
    assert!(t.term().grid().display_offset() > 0);
    let offset = t.term().grid().display_offset() as i32;
    // The match is now on a visible line.
    let found =
        (0..5).any(|row| t.search_match_at(at(row - offset, 0)) == Some(MatchKind::Current));
    assert!(found);
    // A match on screen does not move the view.
    t.scroll_to_bottom();
    t.set_search("line 059");
    assert_eq!(t.term().grid().display_offset(), 0);
}

#[test]
fn highlights_tell_the_current_match_from_the_others() {
    let mut t = terminal(5);
    t.advance(b"ab ab\r\n");
    t.set_search("ab");
    assert_eq!(t.search_match_at(at(0, 3)), Some(MatchKind::Current));
    assert_eq!(t.search_match_at(at(0, 4)), Some(MatchKind::Current));
    assert_eq!(t.search_match_at(at(0, 0)), Some(MatchKind::Other));
    assert_eq!(t.search_match_at(at(0, 2)), None);
    assert_eq!(t.search_match_at(at(1, 0)), None);
}

#[test]
fn a_match_can_continue_over_a_wrapped_line() {
    let mut t = terminal(5);
    // 20 columns: the word crosses the end of the first row.
    t.advance(b"123456789012345678needle\r\n");
    t.set_search("needle");
    let status = t.search_status().unwrap();
    assert_eq!(status.total, 1);
    assert_eq!(t.search_match_at(at(0, 19)), Some(MatchKind::Current));
    assert_eq!(t.search_match_at(at(1, 3)), Some(MatchKind::Current));
}

#[test]
fn refreshing_finds_new_output_and_keeps_the_current_match_in_place() {
    let mut t = terminal(5);
    t.advance(b"foo 1\r\nfoo 2\r\n");
    t.set_search("foo");
    t.step_search(true);
    assert_eq!(t.search_status().unwrap().current, Some(1));
    t.advance(b"foo 3\r\n");
    t.refresh_search();
    let status = t.search_status().unwrap();
    assert_eq!(status.total, 3);
    assert_eq!(status.current, Some(1));
}

#[test]
fn clearing_the_search_removes_the_highlights() {
    let mut t = terminal(5);
    t.advance(b"abc\r\n");
    t.set_search("abc");
    assert!(t.search_match_at(at(0, 0)).is_some());
    t.clear_search();
    assert!(t.search_status().is_none());
    assert!(t.search_match_at(at(0, 0)).is_none());
    assert_eq!(t.search_query(), None);
}

#[test]
fn matches_are_capped() {
    let mut t = terminal(5);
    let line = "a ".repeat(10) + "\r\n";
    for _ in 0..1100 {
        t.advance(line.as_bytes());
    }
    t.set_search("a");
    let status = t.search_status().unwrap();
    assert_eq!(status.total, mokkaterm_terminal::MAX_MATCHES);
    assert!(status.truncated);
}
