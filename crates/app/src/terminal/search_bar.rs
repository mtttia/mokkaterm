//! The search bar of a terminal pane: Cmd-F opens it, typing searches the screen and the
//! scrollback, Enter and Shift-Enter go to the older and the newer match, Escape closes it.

use crate::*;
use std::time::{Duration, Instant};

/// Longest text accepted in the search field, in bytes.
const MAX_QUERY_BYTES: usize = 256;

/// How often the matches are found again while output keeps arriving.
const REFRESH_INTERVAL: Duration = Duration::from_millis(250);

/// Highlight colours of the matches and of the current match.
pub(crate) const MATCH_BACKGROUND: u32 = 0x6b5a24;
pub(crate) const CURRENT_MATCH_BACKGROUND: u32 = 0xe8b339;
pub(crate) const CURRENT_MATCH_FOREGROUND: u32 = 0x1b1b1b;

pub(crate) struct SearchBar {
    pub(crate) text: String,
    refreshed: Instant,
    refresh_pending: bool,
}

impl SearchBar {
    fn new(text: String) -> Self {
        Self {
            text,
            refreshed: Instant::now(),
            refresh_pending: false,
        }
    }
}

impl View {
    /// Show the search bar, starting from the selected text (one line) or the last search.
    pub(crate) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.is_none() {
            let selected = self
                .terminal
                .selected_text()
                .filter(|text| !text.is_empty() && !text.contains('\n'))
                .filter(|text| text.len() <= MAX_QUERY_BYTES);
            let text = selected.unwrap_or_else(|| self.last_search.clone());
            self.search = Some(SearchBar::new(text));
        }
        self.focus.focus(window);
        self.run_search();
        cx.notify();
    }

    pub(crate) fn close_search(&mut self, cx: &mut Context<Self>) {
        if let Some(bar) = self.search.take() {
            self.last_search = bar.text;
        }
        self.terminal.clear_search();
        cx.notify();
    }

    fn run_search(&mut self) {
        if let Some(bar) = &self.search {
            self.terminal.set_search(&bar.text);
        }
    }

    /// Go to the next match towards older (`older`) or newer text.
    pub(crate) fn step_search(&mut self, older: bool, cx: &mut Context<Self>) {
        self.terminal.step_search(older);
        cx.notify();
    }

    /// A key press while the search bar is open. Returns whether it was used.
    pub(crate) fn search_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &event.keystroke;
        let command = if cfg!(target_os = "macos") {
            k.modifiers.platform
        } else {
            k.modifiers.control && k.modifiers.shift
        };
        match k.key.as_str() {
            "escape" => self.close_search(cx),
            "enter" | "f3" => self.step_search(!k.modifiers.shift, cx),
            "g" if command => self.step_search(!k.modifiers.shift, cx),
            "v" if command => {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    let line = text.lines().next().unwrap_or_default().trim_end();
                    if let Some(bar) = &mut self.search
                        && bar.text.len() + line.len() <= MAX_QUERY_BYTES
                    {
                        bar.text.push_str(line);
                    }
                    self.run_search();
                    cx.notify();
                }
            }
            // The selection can still be copied, and the history scrolled, as usual.
            "c" if command => return false,
            "pageup" | "pagedown" if k.modifiers.shift => return false,
            "backspace" if command => {
                if let Some(bar) = &mut self.search {
                    bar.text.clear();
                }
                self.run_search();
                cx.notify();
            }
            _ => {
                let capslock = window.capslock().on;
                let changed = self
                    .search
                    .as_mut()
                    .is_some_and(|bar| type_into(&mut bar.text, event, capslock, MAX_QUERY_BYTES));
                if changed {
                    self.run_search();
                    cx.notify();
                }
            }
        }
        true
    }

    /// New output arrived: find the matches again, at most every [`REFRESH_INTERVAL`].
    pub(crate) fn search_output_changed(&mut self, cx: &mut Context<Self>) {
        let Some(bar) = &mut self.search else {
            return;
        };
        if bar.refresh_pending {
            return;
        }
        let waited = bar.refreshed.elapsed();
        if waited >= REFRESH_INTERVAL {
            bar.refreshed = Instant::now();
            self.terminal.refresh_search();
            return;
        }
        bar.refresh_pending = true;
        let executor = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            executor.timer(REFRESH_INTERVAL - waited).await;
            view.update(cx, |view, cx| {
                if let Some(bar) = &mut view.search {
                    bar.refresh_pending = false;
                    bar.refreshed = Instant::now();
                    view.terminal.refresh_search();
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Find the matches again after a resize, which re-wraps the lines.
    pub(crate) fn search_resized(&mut self) {
        if self.search.is_some() {
            self.terminal.refresh_search();
        }
    }

    /// The bar drawn over the top right corner of the pane.
    pub(crate) fn render_search_bar(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let bar = self.search.as_ref()?;
        let Chrome {
            bar: surface,
            text,
            muted,
            border,
            accent,
            ..
        } = terminal_palette(self.system_theme, &self.preferences).chrome();
        let status = self.terminal.search_status();
        let (count, count_color) = match status {
            _ if bar.text.is_empty() => (String::new(), muted),
            Some(status) if status.total == 0 => (t("search.no_results").to_owned(), 0xd7786c),
            Some(status) => {
                let current = status.current.unwrap_or(0).to_string();
                let total = status.total.to_string();
                let key = if status.truncated {
                    "search.count_more"
                } else {
                    "search.count"
                };
                (tr(key, &[("current", &current), ("total", &total)]), muted)
            }
            None => (String::new(), muted),
        };
        let field = if bar.text.is_empty() {
            div()
                .text_color(rgb(muted))
                .child(t("search.placeholder"))
                .into_any_element()
        } else {
            div().child(bar.text.clone()).into_any_element()
        };
        let button =
            |id: &'static str, label: &'static str, hint: &'static str, older: Option<bool>| {
                div()
                    .id(id)
                    .tooltip(move |window, cx| {
                        gpui_component::tooltip::Tooltip::new(hint).build(window, cx)
                    })
                    .px_1()
                    .cursor_pointer()
                    .text_color(rgb(muted))
                    .hover(move |s| s.text_color(rgb(text)))
                    .child(label)
                    .on_click(cx.listener(move |view, _, _, cx| match older {
                        Some(older) => view.step_search(older, cx),
                        None => view.close_search(cx),
                    }))
            };
        Some(
            div()
                .id("search-bar")
                .absolute()
                .top(px(8.))
                .right(px(16.))
                .flex()
                .items_center()
                .gap_2()
                .px_3()
                .py_1()
                .rounded_md()
                .border_1()
                .border_color(rgb(border))
                .bg(rgb(surface))
                .text_color(rgb(text))
                .text_size(px(13.))
                .shadow_md()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .min_w(px(150.))
                        .max_w(px(280.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .flex()
                        .child(field)
                        .child(div().text_color(rgb(accent)).child("▏")),
                )
                .child(
                    div()
                        .min_w(px(54.))
                        .text_size(px(11.))
                        .text_color(rgb(count_color))
                        .child(count),
                )
                .child(button("search-older", "↑", t("search.older"), Some(true)))
                .child(button("search-newer", "↓", t("search.newer"), Some(false)))
                .child(button("search-close", "×", t("search.close"), None))
                .into_any_element(),
        )
    }
}
