//! Terminal state driven by PTY output. The caller owns PTY I/O.

use std::{cell::RefCell, rc::Rc};

use alacritty_terminal::{
    event::{Event, EventListener},
    grid::Dimensions,
    term::{Config, MIN_COLUMNS, MIN_SCREEN_LINES, Osc52, Term},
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

/// Parser and grid are kept together on one thread; PTY events are returned to the caller.
pub struct Terminal {
    term: Term<Events>,
    parser: Processor,
    events: Events,
    osc_guard: OscGuard,
    selection_anchor: Option<alacritty_terminal::index::Point>,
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
                    osc52: Osc52::Disabled,
                    ..Config::default()
                },
                &size,
                events.clone(),
            ),
            parser: Processor::new(),
            events,
            osc_guard: OscGuard::default(),
            selection_anchor: None,
        })
    }

    /// Process one chunk. The caller must handle responses and policy-sensitive events.
    pub fn advance(&mut self, bytes: &[u8]) -> Vec<Event> {
        let anchor_at_start = self.selection_anchor_at_start();
        for step in self.osc_guard.filter(bytes) {
            match step {
                OscStep::Bytes(bytes) => self.parser.advance(&mut self.term, &bytes),
                OscStep::Reset => self.parser = Processor::new(),
            }
        }
        self.restore_selection_anchor(anchor_at_start);
        std::mem::take(&mut self.events.0.borrow_mut())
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

    pub fn has_selection(&self) -> bool {
        self.term.selection.is_some()
    }

    pub fn start_selection(&mut self, point: alacritty_terminal::index::Point) {
        use alacritty_terminal::{
            index::Side,
            selection::{Selection, SelectionType},
        };
        self.selection_anchor = Some(point);
        self.term.selection = Some(Selection::new(SelectionType::Simple, point, Side::Left));
    }

    pub fn update_selection(&mut self, point: alacritty_terminal::index::Point) {
        use alacritty_terminal::{
            index::Side,
            selection::{Selection, SelectionType},
        };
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
            let mut selection = Selection::new(SelectionType::Simple, anchor, anchor_side);
            selection.update(point, end_side);
            self.term.selection = Some(selection);
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        self.term.selection_to_string()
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
const MAX_OSC_BYTES: usize = 4096;
#[derive(Default)]
struct OscGuard {
    state: OscState,
}

enum OscStep {
    Bytes(Vec<u8>),
    Reset,
}
#[derive(Default)]
enum OscState {
    #[default]
    Normal,
    Escape,
    Osc {
        length: usize,
        escaped: bool,
    },
    Discard {
        escaped: bool,
    },
}
impl OscGuard {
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
                        b']' => OscState::Osc {
                            length: 0,
                            escaped: false,
                        },
                        0x1b => OscState::Escape,
                        _ => OscState::Normal,
                    }
                }
                OscState::Osc { length, escaped } => {
                    if byte == 0x18 || byte == 0x1a || byte == 0x07 || (escaped && byte == b'\\') {
                        output.push(byte);
                        OscState::Normal
                    } else if escaped {
                        output.push(byte);
                        match byte {
                            b']' => OscState::Osc {
                                length: 0,
                                escaped: false,
                            },
                            0x1b => OscState::Escape,
                            _ => OscState::Normal,
                        }
                    } else if length >= MAX_OSC_BYTES {
                        if !output.is_empty() {
                            steps.push(OscStep::Bytes(std::mem::take(&mut output)));
                        }
                        steps.push(OscStep::Reset);
                        OscState::Discard {
                            escaped: byte == 0x1b,
                        }
                    } else {
                        output.push(byte);
                        OscState::Osc {
                            length: length + 1,
                            escaped: byte == 0x1b,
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
