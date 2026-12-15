//! Shell integration: what the shell reports about itself with OSC 7 (the working
//! directory) and OSC 133 (where prompts, commands and their output are).
//!
//! The grid has no room for per-line marks, so the cells of every prompt carry a marker
//! that scrolls, reflows and is dropped with the text: an internal hyperlink with an id
//! of its own for each prompt. The cursor is given the marker from `OSC 133;A` (prompt
//! start) until `OSC 133;C` (command started) so that the prompt and the command typed
//! after it, which may span several lines, are marked as the shell draws them.

use std::time::{Duration, Instant};

use alacritty_terminal::{
    event::EventListener,
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point},
    term::{Term, cell::Hyperlink},
};

pub(crate) const PROMPT_URI: &str = "mokkaterm:prompt";

/// What the shell said about its working directory (OSC 7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkingDirectory {
    /// The host the path is on; empty when the shell left it out.
    pub host: String,
    pub path: String,
}

/// Things that happened in the shell that the window may want to react to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShellEvent {
    /// A command finished (OSC 133;D).
    CommandFinished {
        /// Its exit status, when the shell said it.
        exit: Option<i32>,
        /// How long it ran, when the start (OSC 133;C) was seen too.
        duration: Option<Duration>,
    },
    /// The program asked for a desktop notification (OSC 9 as iTerm2 and WezTerm read it,
    /// or OSC 777 `notify`). The text is the program's own and untrusted: control
    /// characters are dropped and it is cut to a short length.
    Notification { title: Option<String>, body: String },
}

/// Longest title or body kept of a notification, in characters.
const MAX_NOTIFICATION_CHARS: usize = 200;

fn notification_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_NOTIFICATION_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// `9;message` is a notification; `9;4;…` (progress), `9;9;…` (directory) and the other
/// numbered sub-commands of ConEmu are not.
fn is_osc9_notification(payload: &[u8]) -> bool {
    let Some(rest) = payload.strip_prefix(b"9;") else {
        return false;
    };
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    !(digits > 0 && (digits == rest.len() || rest[digits] == b';'))
}

#[derive(Default)]
pub(crate) struct Shell {
    directory: Option<WorkingDirectory>,
    prompts: u64,
    started: Option<Instant>,
    /// The cursor carries the prompt marker, or none: the shell has not said anything yet.
    seen: bool,
    events: Vec<ShellEvent>,
}

/// Whether `payload` (the text of an OSC sequence) is one the shell integration reads.
pub(crate) fn is_shell_payload(payload: &[u8]) -> bool {
    payload.starts_with(b"7;")
        || payload.starts_with(b"133;")
        || is_osc9_notification(payload)
        || payload.starts_with(b"777;notify;")
}

impl Shell {
    pub(crate) fn directory(&self) -> Option<&WorkingDirectory> {
        self.directory.as_ref()
    }

    pub(crate) fn take_events(&mut self) -> Vec<ShellEvent> {
        std::mem::take(&mut self.events)
    }

    pub(crate) fn has_marks(&self) -> bool {
        self.seen
    }

    pub(crate) fn command_running(&self) -> bool {
        self.started.is_some()
    }

    pub(crate) fn handle<T: EventListener>(&mut self, term: &mut Term<T>, payload: &[u8]) {
        if let Some(uri) = payload.strip_prefix(b"7;") {
            self.directory = parse_directory(uri);
        } else if is_osc9_notification(payload) {
            let body = notification_text(&payload[2..]);
            if !body.is_empty() {
                self.events
                    .push(ShellEvent::Notification { title: None, body });
            }
        } else if let Some(text) = payload.strip_prefix(b"777;notify;") {
            let mut fields = text.splitn(2, |b| *b == b';');
            let title = fields.next().map(notification_text).unwrap_or_default();
            let body = fields.next().map(notification_text).unwrap_or_default();
            let (title, body) = if body.is_empty() {
                (None, title)
            } else {
                (Some(title).filter(|t| !t.is_empty()), body)
            };
            if !body.is_empty() {
                self.events.push(ShellEvent::Notification { title, body });
            }
        } else if let Some(mark) = payload.strip_prefix(b"133;") {
            let mut fields = mark.split(|b| *b == b';');
            match fields.next() {
                Some(b"A") => {
                    self.seen = true;
                    self.prompts += 1;
                    let id = format!("mokkaterm-prompt-{}", self.prompts);
                    set_marker(term, Some(Hyperlink::new(Some(id), PROMPT_URI.to_owned())));
                }
                Some(b"B") => {}
                Some(b"C") => {
                    set_marker(term, None);
                    self.started = Some(Instant::now());
                }
                Some(b"D") => {
                    set_marker(term, None);
                    let exit = fields
                        .next()
                        .and_then(|code| std::str::from_utf8(code).ok())
                        .and_then(|code| code.parse().ok());
                    let duration = self.started.take().map(|started| started.elapsed());
                    self.events
                        .push(ShellEvent::CommandFinished { exit, duration });
                }
                _ => {}
            }
        }
    }
}

fn set_marker<T: EventListener>(term: &mut Term<T>, marker: Option<Hyperlink>) {
    term.grid_mut().cursor.template.set_hyperlink(marker);
}

fn parse_directory(uri: &[u8]) -> Option<WorkingDirectory> {
    let rest = uri.strip_prefix(b"file://")?;
    let slash = rest.iter().position(|b| *b == b'/')?;
    let host = std::str::from_utf8(&rest[..slash]).ok()?.to_owned();
    let path = percent_decode(&rest[slash..])?;
    (!path.contains('\0')).then_some(WorkingDirectory { host, path })
}

fn percent_decode(text: &[u8]) -> Option<String> {
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.iter();
    while let Some(&byte) = bytes.next() {
        if byte == b'%' {
            let high = hex_value(*bytes.next()?)?;
            let low = hex_value(*bytes.next()?)?;
            out.push(high * 16 + low);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

fn hex_value(digit: u8) -> Option<u8> {
    (digit as char).to_digit(16).map(|value| value as u8)
}

/// Id of the prompt a cell belongs to, if it does.
fn prompt_of<T>(term: &Term<T>, line: Line, column: Column) -> Option<String> {
    let hyperlink = term.grid()[line][column].hyperlink()?;
    (hyperlink.uri() == PROMPT_URI).then(|| hyperlink.id().to_owned())
}

/// The lines of one prompt and the command typed after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PromptBlock {
    pub(crate) first: Line,
    pub(crate) last: Line,
}

/// Every prompt in the scrollback and on screen, oldest first.
pub(crate) fn prompt_blocks<T>(term: &Term<T>) -> Vec<PromptBlock> {
    let mut blocks: Vec<(String, PromptBlock)> = Vec::new();
    let columns = term.columns();
    for index in term.topmost_line().0..=term.bottommost_line().0 {
        let line = Line(index);
        let Some(id) = (0..columns).find_map(|column| prompt_of(term, line, Column(column))) else {
            continue;
        };
        match blocks.last_mut() {
            Some((last_id, block)) if *last_id == id => block.last = line,
            _ => blocks.push((
                id,
                PromptBlock {
                    first: line,
                    last: line,
                },
            )),
        }
    }
    blocks.into_iter().map(|(_, block)| block).collect()
}

/// Scroll so that `line` is the first one on screen, as far as the scrollback allows.
pub(crate) fn scroll_line_to_top<T: EventListener>(term: &mut Term<T>, line: Line) {
    let history = term.history_size() as i32;
    let wanted = (-line.0).clamp(0, history);
    let offset = term.grid().display_offset() as i32;
    term.scroll_display(Scroll::Delta(wanted - offset));
}

/// Scroll to the prompt before (`previous`) or after the first line on screen. After the
/// last prompt the view goes back to the bottom. Returns whether the view moved.
pub(crate) fn jump_to_prompt<T: EventListener>(term: &mut Term<T>, previous: bool) -> bool {
    let blocks = prompt_blocks(term);
    let top = Line(-(term.grid().display_offset() as i32));
    let target = if previous {
        blocks.iter().rev().find(|b| b.first < top).map(|b| b.first)
    } else {
        blocks.iter().find(|b| b.first > top).map(|b| b.first)
    };
    let before = term.grid().display_offset();
    match target {
        Some(line) => scroll_line_to_top(term, line),
        None if !previous => term.scroll_display(Scroll::Bottom),
        None => {}
    }
    term.grid().display_offset() != before
}

fn line_is_blank<T>(term: &Term<T>, line: Line) -> bool {
    (0..term.columns()).all(|column| {
        let cell = &term.grid()[line][Column(column)];
        cell.c == ' ' || cell.c == '\0'
    })
}

/// The lines of the output of the latest command that printed something: from the line
/// after its prompt to the line before the next one (or the cursor, while it runs).
pub(crate) fn last_output<T>(term: &Term<T>, running: bool) -> Option<(Point, Point)> {
    let blocks = prompt_blocks(term);
    let cursor = term.grid().cursor.point;
    let mut spans: Vec<(Line, Line)> = Vec::new();
    for pair in blocks.windows(2) {
        spans.push((pair[0].last + 1, pair[1].first - 1));
    }
    if running && let Some(last) = blocks.last() {
        let end = if cursor.column == Column(0) {
            cursor.line - 1
        } else {
            cursor.line
        };
        spans.push((last.last + 1, end));
    }
    for (start, mut end) in spans.into_iter().rev() {
        while end >= start && line_is_blank(term, end) {
            end -= 1;
        }
        if end >= start {
            return Some((
                Point::new(start, Column(0)),
                Point::new(end, term.last_column()),
            ));
        }
    }
    None
}
