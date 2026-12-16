//! Terminal state driven by PTY output. The caller owns PTY I/O.

mod links;
mod search;
mod shell;

pub use links::Link;
pub use search::{MAX_MATCHES, MatchKind, SearchStatus};
pub use shell::{ShellEvent, WorkingDirectory};

use std::{cell::RefCell, rc::Rc};

use alacritty_terminal::{
    event::{Event, EventListener},
    grid::Dimensions,
    index::Line,
    term::{Config, MIN_COLUMNS, MIN_SCREEN_LINES, Osc52, Term, TermMode, cell::Flags},
    vte::ansi::Processor,
};

#[derive(Clone, Copy)]
pub struct Size {
    pub columns: usize,
    pub lines: usize,
}

impl Dimensions for Size {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

#[derive(Clone, Default)]
struct Events(Rc<RefCell<Vec<Event>>>);
impl EventListener for Events {
    fn send_event(&self, event: Event) {
        self.0.borrow_mut().push(event);
    }
}

/// How a selection grows while the pointer moves, as in other terminals:
/// a single click selects characters, a double click whole words and a
/// triple click whole lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectionKind {
    #[default]
    Simple,
    Word,
    Line,
}
impl SelectionKind {
    /// Kind started by the n-th click of a multi-click sequence (1 = single).
    pub fn from_click_count(count: usize) -> Self {
        match count {
            0 | 1 => Self::Simple,
            2 => Self::Word,
            _ => Self::Line,
        }
    }
    fn selection_type(self) -> alacritty_terminal::selection::SelectionType {
        use alacritty_terminal::selection::SelectionType;
        match self {
            Self::Simple => SelectionType::Simple,
            Self::Word => SelectionType::Semantic,
            Self::Line => SelectionType::Lines,
        }
    }
}

/// Parser and grid are kept together on one thread; PTY events are returned to the caller.
pub struct Terminal {
    term: Term<Events>,
    parser: Processor,
    events: Events,
    osc_guard: OscGuard,
    modify_other_keys: ModifyOtherKeys,
    selection_anchor: Option<alacritty_terminal::index::Point>,
    selection_kind: SelectionKind,
    search: Option<search::Search>,
    links: links::Links,
    shell: shell::Shell,
}

impl Terminal {
    pub fn new(size: Size) -> Option<Self> {
        Self::with_scrollback(size, 10_000)
    }

    pub fn with_scrollback(size: Size, scrollback: usize) -> Option<Self> {
        if !valid_size(size) || scrollback > 10_000 {
            return None;
        }
        let events = Events::default();
        Some(Self {
            term: Term::new(
                Config {
                    scrolling_history: scrollback,
                    // Programs may write to the clipboard (Claude Code copies its own
                    // selection this way); reading it back stays disabled.
                    osc52: Osc52::OnlyCopy,
                    // Programs that ask for the kitty keyboard protocol get
                    // distinct sequences for chords such as Shift-Enter.
                    kitty_keyboard: true,
                    ..Config::default()
                },
                &size,
                events.clone(),
            ),
            parser: Processor::new(),
            events,
            osc_guard: OscGuard::default(),
            modify_other_keys: ModifyOtherKeys::default(),
            selection_anchor: None,
            selection_kind: SelectionKind::Simple,
            search: None,
            links: links::Links::default(),
            shell: shell::Shell::default(),
        })
    }

    /// Process one chunk. The caller must handle responses and policy-sensitive events.
    pub fn advance(&mut self, bytes: &[u8]) -> Vec<Event> {
        let anchor_at_start = self.selection_anchor_at_start();
        self.modify_other_keys.scan(bytes);
        for step in self.osc_guard.filter(bytes) {
            match step {
                OscStep::Bytes(bytes) => self.parser.advance(&mut self.term, &bytes),
                OscStep::Reset => self.parser = Processor::new(),
                OscStep::Shell(payload) => self.shell.handle(&mut self.term, &payload),
            }
        }
        self.restore_selection_anchor(anchor_at_start);
        std::mem::take(&mut self.events.0.borrow_mut())
    }

    /// The xterm `modifyOtherKeys` level the program asked for (0, 1 or 2).
    /// `alacritty_terminal` parses the request but does not keep it.
    pub fn modify_other_keys(&self) -> u8 {
        self.modify_other_keys.level
    }

    pub fn resize(&mut self, size: Size) -> bool {
        if !valid_size(size) {
            return false;
        }
        let anchor_at_start = self.selection_anchor_at_start();
        self.term.resize(size);
        self.restore_selection_anchor(anchor_at_start);
        true
    }

    fn selection_anchor_at_start(&self) -> Option<bool> {
        let anchor = self.selection_anchor?;
        let range = self.term.selection.as_ref()?.to_range(&self.term)?;
        Some(anchor == range.start)
    }

    fn restore_selection_anchor(&mut self, anchor_at_start: Option<bool>) {
        let Some(selection) = self.term.selection.as_ref() else {
            self.selection_anchor = None;
            return;
        };
        if let (Some(at_start), Some(range)) = (anchor_at_start, selection.to_range(&self.term)) {
            self.selection_anchor = Some(if at_start { range.start } else { range.end });
        }
    }

    pub fn scroll(&mut self, lines: i32) {
        self.term
            .scroll_display(alacritty_terminal::grid::Scroll::Delta(lines));
    }

    pub fn scroll_to_bottom(&mut self) {
        self.term
            .scroll_display(alacritty_terminal::grid::Scroll::Bottom);
    }

    /// Forget the scrollback and the screen above the line being typed, which moves to the
    /// top. When the shell marks its prompts, the whole prompt stays. A full-screen program
    /// draws its own screen, so there is nothing to clear there. Returns whether it cleared.
    pub fn clear(&mut self) -> bool {
        if self.term.mode().contains(TermMode::ALT_SCREEN) {
            return false;
        }
        let cursor = self.term.grid().cursor.point.line;
        let mut first = cursor;
        if !self.shell.command_running()
            && let Some(prompt) = shell::prompt_blocks(&self.term).last()
            && prompt.first <= cursor
            && cursor <= prompt.last + 1
        {
            first = prompt.first.max(Line(0));
        }
        // Lines that wrap onto the first one kept are part of it.
        let last_column = self.term.last_column();
        while first > Line(0)
            && self.term.grid()[first - 1usize][last_column]
                .flags
                .contains(Flags::WRAPLINE)
        {
            first -= 1;
        }
        self.scroll_to_bottom();
        self.term.selection = None;
        self.selection_anchor = None;
        self.links.set_highlight(None);
        if first > Line(0) {
            let lines = Line(self.term.screen_lines() as i32);
            let grid = self.term.grid_mut();
            grid.scroll_up(&(Line(0)..lines), first.0 as usize);
            grid.cursor.point.line -= first.0 as usize;
        }
        self.term.grid_mut().clear_history();
        self.refresh_search();
        true
    }

    pub fn has_selection(&self) -> bool {
        self.term.selection.is_some()
    }

    pub fn start_selection(&mut self, point: alacritty_terminal::index::Point) {
        self.start_selection_with(point, SelectionKind::Simple);
    }

    /// Start a selection at `point`; later `update_selection` calls extend it
    /// by characters, words or lines according to `kind`.
    pub fn start_selection_with(
        &mut self,
        point: alacritty_terminal::index::Point,
        kind: SelectionKind,
    ) {
        use alacritty_terminal::{index::Side, selection::Selection};
        self.selection_anchor = Some(point);
        self.selection_kind = kind;
        self.term.selection = Some(Selection::new(kind.selection_type(), point, Side::Left));
    }

    pub fn update_selection(&mut self, point: alacritty_terminal::index::Point) {
        use alacritty_terminal::{index::Side, selection::Selection};
        let anchor = self.selection_anchor.or_else(|| {
            self.term
                .selection
                .as_ref()
                .and_then(|selection| selection.to_range(&self.term))
                .map(|range| range.start)
        });
        if let Some(anchor) = anchor {
            self.selection_anchor = Some(anchor);
            let (anchor_side, end_side) = if point < anchor {
                (Side::Right, Side::Left)
            } else {
                (Side::Left, Side::Right)
            };
            let mut selection =
                Selection::new(self.selection_kind.selection_type(), anchor, anchor_side);
            selection.update(point, end_side);
            self.term.selection = Some(selection);
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let mut text = self.term.selection_to_string()?;
        // A line selection ends with a newline; copying it must not run a pasted command.
        if self.selection_kind == SelectionKind::Line && text.ends_with('\n') {
            text.pop();
        }
        Some(text)
    }

    /// Search `query` in the screen and the scrollback and go to the match nearest to the
    /// bottom of the screen. An empty query ends the search. The text is matched literally,
    /// ignoring case unless it has an upper-case letter.
    pub fn set_search(&mut self, query: &str) {
        self.search = search::Search::new(query);
        if let Some(search) = &mut self.search {
            search.refresh(&self.term);
            search.select_initial(&self.term);
            self.reveal_current_match();
        }
    }

    /// The text being searched for, if a search is on.
    pub fn search_query(&self) -> Option<&str> {
        self.search.as_ref().map(search::Search::query)
    }

    /// Find the matches again after the output or the size changed. The view does not move.
    pub fn refresh_search(&mut self) {
        if let Some(search) = &mut self.search {
            search.refresh(&self.term);
        }
    }

    /// Go to the next match towards older (`older`) or newer text, wrapping around.
    pub fn step_search(&mut self, older: bool) {
        if let Some(search) = &mut self.search {
            search.step(older);
            self.reveal_current_match();
        }
    }

    pub fn clear_search(&mut self) {
        self.search = None;
    }

    pub fn search_status(&self) -> Option<SearchStatus> {
        self.search.as_ref().map(search::Search::status)
    }

    /// How the cell at `point` is part of a match, for highlighting.
    pub fn search_match_at(&self, point: alacritty_terminal::index::Point) -> Option<MatchKind> {
        self.search.as_ref()?.kind_at(point)
    }

    /// The link shown at `point`: one a program set (OSC 8) or a web address in the text.
    pub fn link_at(&self, point: alacritty_terminal::index::Point) -> Option<Link> {
        self.links.link_at(&self.term, point)
    }

    /// Mark the cells of a link, which are then drawn underlined; `None` clears it.
    pub fn set_link_highlight(
        &mut self,
        range: Option<(
            alacritty_terminal::index::Point,
            alacritty_terminal::index::Point,
        )>,
    ) {
        self.links.set_highlight(range);
    }

    pub fn is_link_highlighted(&self, point: alacritty_terminal::index::Point) -> bool {
        self.links.is_highlighted(point)
    }

    /// How far the view is scrolled back into the history, in lines.
    pub fn term_display_offset(&self) -> usize {
        self.term.grid().display_offset()
    }

    /// The working directory the shell reported with OSC 7, if it did.
    pub fn working_directory(&self) -> Option<&WorkingDirectory> {
        self.shell.directory()
    }

    /// What happened in the shell since the last call (OSC 133).
    pub fn take_shell_events(&mut self) -> Vec<ShellEvent> {
        self.shell.take_events()
    }

    /// The shell marks its prompts (OSC 133), so the prompt commands can work.
    pub fn has_prompt_marks(&self) -> bool {
        self.shell.has_marks()
    }

    /// Scroll to the previous or the next prompt. Returns whether the view moved.
    pub fn jump_to_prompt(&mut self, previous: bool) -> bool {
        shell::jump_to_prompt(&mut self.term, previous)
    }

    /// Select the output of the latest command that printed something, and scroll to its
    /// start. Returns whether there was one.
    pub fn select_last_output(&mut self) -> bool {
        let Some((start, end)) = shell::last_output(&self.term, self.shell.command_running())
        else {
            return false;
        };
        shell::scroll_line_to_top(&mut self.term, start.line);
        self.start_selection_with(start, SelectionKind::Simple);
        self.update_selection(end);
        true
    }

    fn reveal_current_match(&mut self) {
        if let Some(found) = self
            .search
            .as_ref()
            .and_then(|s| s.current_match())
            .cloned()
        {
            search::reveal(&mut self.term, &found);
        }
    }

    pub fn term(&self) -> &Term<impl EventListener + Clone> {
        &self.term
    }
}

fn valid_size(size: Size) -> bool {
    (MIN_COLUMNS..=400).contains(&size.columns) && (MIN_SCREEN_LINES..=200).contains(&size.lines)
}

/// Bound OSC sequences before feeding vte's std-backed, unbounded OSC buffer.
/// Oversized OSC payloads reset the parser and are discarded through their terminator.
/// Follows `CSI > 4 ; n m` (set `modifyOtherKeys`), `CSI > 4 m` (reset) and
/// `ESC c` (full reset) across chunk boundaries.
#[derive(Default)]
struct ModifyOtherKeys {
    level: u8,
    /// Bytes of `ESC [ > 4` matched so far, then 4 while reading `; n`.
    matched: u8,
    value: Option<u32>,
}
impl ModifyOtherKeys {
    fn scan(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.matched = match (self.matched, byte) {
                (_, 0x1b) => 1,
                (1, b'c') => {
                    self.level = 0;
                    0
                }
                (1, b'[') => 2,
                (2, b'>') => 3,
                (3, b'4') => {
                    self.value = None;
                    4
                }
                (4, b';') => 5,
                (5, b'0'..=b'9') => {
                    let digit = u32::from(byte - b'0');
                    self.value = Some(
                        self.value
                            .unwrap_or(0)
                            .saturating_mul(10)
                            .saturating_add(digit),
                    );
                    5
                }
                (4 | 5, b'm') => {
                    self.level = self.value.unwrap_or(0).min(2) as u8;
                    0
                }
                _ => 0,
            };
        }
    }
}

const MAX_OSC_BYTES: usize = 4096;
/// Clipboard writes (`OSC 52;c;<base64>`) carry whole selections, so they get a larger bound.
const MAX_OSC52_BYTES: usize = 512 * 1024;
#[derive(Default)]
struct OscGuard {
    state: OscState,
    /// The text of the OSC sequence being read.
    payload: Vec<u8>,
}

enum OscStep {
    Bytes(Vec<u8>),
    Reset,
    /// A complete OSC sequence the shell integration reads (7 or 133), after the bytes
    /// that led up to it, so the cursor is where the shell was when it sent it.
    Shell(Vec<u8>),
}
#[derive(Default)]
enum OscState {
    #[default]
    Normal,
    Escape,
    Osc {
        length: usize,
        escaped: bool,
        /// First bytes of the payload, to recognise `52;`.
        head: [u8; 3],
        limit: usize,
    },
    Discard {
        escaped: bool,
    },
}
impl OscState {
    fn osc() -> Self {
        Self::Osc {
            length: 0,
            escaped: false,
            head: [0; 3],
            limit: MAX_OSC_BYTES,
        }
    }
}
impl OscGuard {
    fn start_osc(&mut self) -> OscState {
        self.payload.clear();
        OscState::osc()
    }

    fn filter(&mut self, input: &[u8]) -> Vec<OscStep> {
        let mut output = Vec::with_capacity(input.len());
        let mut steps = Vec::new();
        for &byte in input {
            self.state = match self.state {
                OscState::Normal => {
                    output.push(byte);
                    if byte == 0x1b {
                        OscState::Escape
                    } else {
                        OscState::Normal
                    }
                }
                OscState::Escape => {
                    output.push(byte);
                    match byte {
                        b']' => self.start_osc(),
                        0x1b => OscState::Escape,
                        _ => OscState::Normal,
                    }
                }
                OscState::Osc {
                    length,
                    escaped,
                    head,
                    limit,
                } => {
                    if byte == 0x18 || byte == 0x1a || byte == 0x07 || (escaped && byte == b'\\') {
                        output.push(byte);
                        // CAN and SUB cancel the sequence; the others end it.
                        if byte != 0x18 && byte != 0x1a {
                            let mut payload = std::mem::take(&mut self.payload);
                            if byte == b'\\' {
                                payload.pop();
                            }
                            if shell::is_shell_payload(&payload) {
                                steps.push(OscStep::Bytes(std::mem::take(&mut output)));
                                steps.push(OscStep::Shell(payload));
                            }
                        }
                        OscState::Normal
                    } else if escaped {
                        output.push(byte);
                        match byte {
                            b']' => self.start_osc(),
                            0x1b => OscState::Escape,
                            _ => OscState::Normal,
                        }
                    } else if length >= limit {
                        if !output.is_empty() {
                            steps.push(OscStep::Bytes(std::mem::take(&mut output)));
                        }
                        steps.push(OscStep::Reset);
                        OscState::Discard {
                            escaped: byte == 0x1b,
                        }
                    } else {
                        output.push(byte);
                        if length < MAX_OSC_BYTES {
                            self.payload.push(byte);
                        }
                        let mut head = head;
                        if length < head.len() {
                            head[length] = byte;
                        }
                        let limit = if length + 1 == head.len() && head == *b"52;" {
                            MAX_OSC52_BYTES
                        } else {
                            limit
                        };
                        OscState::Osc {
                            length: length + 1,
                            escaped: byte == 0x1b,
                            head,
                            limit,
                        }
                    }
                }
                OscState::Discard { escaped } => {
                    if byte == 0x07 || byte == 0x18 || byte == 0x1a || (escaped && byte == b'\\') {
                        OscState::Normal
                    } else {
                        OscState::Discard {
                            escaped: byte == 0x1b,
                        }
                    }
                }
            };
        }
        if !output.is_empty() {
            steps.push(OscStep::Bytes(output));
        }
        steps
    }
}
