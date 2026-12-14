//! Links in the output: explicit ones set by programs (OSC 8) and web addresses found in
//! the text.

use std::cell::RefCell;

use alacritty_terminal::{
    event::EventListener,
    grid::Dimensions,
    index::{Boundary, Column, Direction, Point},
    term::{
        Term,
        cell::Flags,
        search::{RegexIter, RegexSearch},
    },
};

/// A link on screen: where it is shown and where it leads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub uri: String,
    /// First and last cell of the text of the link (it may continue over wrapped lines).
    pub start: Point,
    pub end: Point,
    /// The program set the link (OSC 8), so the text shown may differ from `uri`;
    /// otherwise the address was found in the text itself.
    pub explicit: bool,
}

/// Web and mail addresses that are recognised in plain text.
const ADDRESS_PATTERN: &str =
    r#"(https?://|mailto:)[^\u{0000}-\u{001f}\u{007f}-\u{009f}<>"\s{-}\^⟨⟩`\\]+"#;

#[derive(Default)]
pub(crate) struct Links {
    regex: RefCell<Option<RegexSearch>>,
    highlight: Option<(Point, Point)>,
}

impl Links {
    pub(crate) fn set_highlight(&mut self, range: Option<(Point, Point)>) {
        self.highlight = range;
    }

    pub(crate) fn is_highlighted(&self, point: Point) -> bool {
        self.highlight
            .is_some_and(|(start, end)| start <= point && point <= end)
    }

    pub(crate) fn link_at<T: EventListener>(&self, term: &Term<T>, point: Point) -> Option<Link> {
        if point.line < term.topmost_line()
            || point.line > term.bottommost_line()
            || point.column > term.last_column()
        {
            return None;
        }
        if let Some(link) = explicit_link(term, point) {
            return Some(link);
        }
        let mut regex = self.regex.borrow_mut();
        if regex.is_none() {
            *regex = RegexSearch::new(ADDRESS_PATTERN).ok();
        }
        detected_link(term, regex.as_mut()?, point)
    }
}

/// The cell after `point` in the text, following a line that wraps onto the next.
fn next_cell<T>(term: &Term<T>, point: Point) -> Option<Point> {
    if point.column < term.last_column() {
        Some(Point::new(point.line, point.column + 1))
    } else if point.line < term.bottommost_line()
        && term.grid()[point].flags.contains(Flags::WRAPLINE)
    {
        Some(Point::new(point.line + 1, Column(0)))
    } else {
        None
    }
}

/// The cell before `point` in the text, following a line that wraps onto this one.
fn previous_cell<T>(term: &Term<T>, point: Point) -> Option<Point> {
    if point.column > Column(0) {
        Some(Point::new(point.line, point.column - 1))
    } else if point.line > term.topmost_line() {
        let above = Point::new(point.line - 1, term.last_column());
        term.grid()[above]
            .flags
            .contains(Flags::WRAPLINE)
            .then_some(above)
    } else {
        None
    }
}

fn explicit_link<T>(term: &Term<T>, point: Point) -> Option<Link> {
    let hyperlink = term.grid()[point].hyperlink()?;
    // The marker of a prompt (see `shell`) is not a link.
    if hyperlink.uri() == crate::shell::PROMPT_URI {
        return None;
    }
    let same = |p: Point| term.grid()[p].hyperlink().as_ref() == Some(&hyperlink);
    let mut start = point;
    while let Some(before) = previous_cell(term, start).filter(|p| same(*p)) {
        start = before;
    }
    let mut end = point;
    while let Some(after) = next_cell(term, end).filter(|p| same(*p)) {
        end = after;
    }
    Some(Link {
        uri: hyperlink.uri().to_owned(),
        start,
        end,
        explicit: true,
    })
}

fn detected_link<T: EventListener>(
    term: &Term<T>,
    regex: &mut RegexSearch,
    point: Point,
) -> Option<Link> {
    let line_start = term.line_search_left(point);
    let line_end = term.line_search_right(point);
    let found = RegexIter::new(line_start, line_end, Direction::Right, term, regex)
        .take_while(|m| *m.start() <= point)
        .find(|m| *m.end() >= point)?;
    let (start, mut end) = (*found.start(), *found.end());
    let mut text = term.bounds_to_string(start, end);
    let trimmed = trim_address(&mut text);
    if trimmed > 0 {
        end = end.sub(term, Boundary::None, trimmed);
    }
    if text.is_empty() || point > end {
        return None;
    }
    Some(Link {
        uri: text,
        start,
        end,
        explicit: false,
    })
}

/// Cut the punctuation that ends a sentence, or the bracket that closes one opened outside
/// the address, off the end of `text`. Returns how many characters were removed.
fn trim_address(text: &mut String) -> usize {
    let mut removed = 0;
    while let Some(last) = text.chars().last() {
        let count = |c: char| text.chars().filter(|x| *x == c).count();
        let trim = match last {
            '.' | ',' | ':' | ';' | '!' | '?' | '\'' | '"' => true,
            ')' => count(')') > count('('),
            ']' => count(']') > count('['),
            _ => false,
        };
        if !trim {
            break;
        }
        text.pop();
        removed += 1;
    }
    removed
}
