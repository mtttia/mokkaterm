//! Search in the visible screen and the scrollback.
//!
//! The query is a literal text, matched case-insensitively unless it contains an
//! upper-case letter ("smart case"). Matches may continue over a wrapped line.

use alacritty_terminal::{
    event::EventListener,
    grid::{Dimensions, Scroll},
    index::{Column, Point},
    term::{
        Term,
        search::{Match, RegexIter, RegexSearch},
    },
};

/// More matches than this are not tracked: they could no longer be told apart on screen,
/// and the cost of keeping them up to date with the output would grow without bound.
pub const MAX_MATCHES: usize = 10_000;

/// How a cell relates to the search, for highlighting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchKind {
    /// Part of a match.
    Other,
    /// Part of the match the search is on.
    Current,
}

/// Where the search stands, for the search bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SearchStatus {
    /// Number of matches found (at most [`MAX_MATCHES`]).
    pub total: usize,
    /// Position of the current match, counted from 1 from the oldest line.
    pub current: Option<usize>,
    /// More matches exist than [`MAX_MATCHES`].
    pub truncated: bool,
}

pub(crate) struct Search {
    query: String,
    regex: RegexSearch,
    matches: Vec<Match>,
    current: Option<usize>,
    truncated: bool,
}

/// `text` as a regular expression that matches exactly that text.
fn escape_literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if "\\.+*?()|[]{}^$#&-~".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

impl Search {
    /// `None` for an empty query or one the regex engine cannot build.
    pub(crate) fn new(query: &str) -> Option<Self> {
        if query.is_empty() {
            return None;
        }
        let regex = RegexSearch::new(&escape_literal(query)).ok()?;
        Some(Self {
            query: query.to_owned(),
            regex,
            matches: Vec::new(),
            current: None,
            truncated: false,
        })
    }

    pub(crate) fn query(&self) -> &str {
        &self.query
    }

    /// Find every match again, e.g. after output. The current match stays where it was,
    /// by position in the text; when it is gone the nearest one after it takes over.
    pub(crate) fn refresh<T: EventListener>(&mut self, term: &Term<T>) {
        let previous = self.current.and_then(|i| self.matches.get(i)).cloned();
        self.matches.clear();
        let start = Point::new(term.topmost_line(), Column(0));
        let end = Point::new(term.bottommost_line(), term.last_column());
        self.truncated = false;
        for found in RegexIter::new(
            start,
            end,
            alacritty_terminal::index::Direction::Right,
            term,
            &mut self.regex,
        ) {
            if self.matches.len() == MAX_MATCHES {
                self.truncated = true;
                break;
            }
            self.matches.push(found);
        }
        self.current = match previous {
            _ if self.matches.is_empty() => None,
            Some(old) => Some(
                self.matches
                    .partition_point(|m| m.start() < old.start())
                    .min(self.matches.len() - 1),
            ),
            None => None,
        };
    }

    /// Select the match nearest to the bottom of the screen that is not below it, so that a
    /// new search starts from the most recent output; with none there, the first below.
    pub(crate) fn select_initial<T: EventListener>(&mut self, term: &Term<T>) {
        if self.matches.is_empty() {
            self.current = None;
            return;
        }
        let bottom = term.screen_lines() as i32 - 1 - term.grid().display_offset() as i32;
        let after = self.matches.partition_point(|m| m.start().line.0 <= bottom);
        self.current = Some(after.saturating_sub(1));
    }

    /// Move to the next match towards older (`older`) or newer text, wrapping around.
    pub(crate) fn step(&mut self, older: bool) {
        let total = self.matches.len();
        if total == 0 {
            return;
        }
        self.current = Some(match (self.current, older) {
            (None, true) => total - 1,
            (None, false) => 0,
            (Some(0), true) => total - 1,
            (Some(i), true) => i - 1,
            (Some(i), false) => (i + 1) % total,
        });
    }

    pub(crate) fn current_match(&self) -> Option<&Match> {
        self.current.and_then(|i| self.matches.get(i))
    }

    pub(crate) fn status(&self) -> SearchStatus {
        SearchStatus {
            total: self.matches.len(),
            current: self.current.map(|i| i + 1),
            truncated: self.truncated,
        }
    }

    pub(crate) fn kind_at(&self, point: Point) -> Option<MatchKind> {
        let index = self.matches.partition_point(|m| *m.end() < point);
        let found = self.matches.get(index)?;
        if *found.start() > point {
            return None;
        }
        Some(if self.current == Some(index) {
            MatchKind::Current
        } else {
            MatchKind::Other
        })
    }
}

/// Scroll so that `target` is on screen, centred when it was not.
pub(crate) fn reveal<T: EventListener>(term: &mut Term<T>, target: &Match) {
    let line = target.start().line.0;
    let screen = term.screen_lines() as i32;
    let offset = term.grid().display_offset() as i32;
    if (-offset..screen - offset).contains(&line) {
        return;
    }
    let history = term.history_size() as i32;
    let wanted = (screen / 2 - line).clamp(0, history);
    term.scroll_display(Scroll::Delta(wanted - offset));
}
