//! The command palette on screen: opening it, typing, choosing, and running the choice.
//! What the entries are and how a query ranks them is in `palette/`.

use crate::palette::{self, FLAGS};
use crate::*;

/// Longest query, in bytes.
const MAX_QUERY: usize = 64;
/// How many entries a page key moves by.
const PAGE: usize = 8;
const PALETTE_WIDTH: f32 = 580.;
const ROW_HEIGHT: f32 = 32.;
const LIST_HEIGHT: f32 = ROW_HEIGHT * 10.;

pub(crate) struct CommandPalette {
    entries: Vec<Entry>,
    /// Indices into `entries` of what matches the query, best first.
    shown: Vec<usize>,
    pub(crate) query: String,
    /// Position in `shown`.
    selected: usize,
    scroll: gpui::ScrollHandle,
}

impl CommandPalette {
    fn new(entries: Vec<Entry>) -> Self {
        let shown = palette::filter(&entries, "");
        Self {
            entries,
            shown,
            query: String::new(),
            selected: 0,
            scroll: gpui::ScrollHandle::new(),
        }
    }
    fn refilter(&mut self) {
        self.shown = palette::filter(&self.entries, &self.query);
        self.selected = 0;
        self.scroll.scroll_to_item(0);
    }
    fn step(&mut self, delta: isize) {
        let len = self.shown.len();
        if len == 0 {
            return;
        }
        self.selected = match delta {
            // Arrow keys wrap around; page keys stop at the ends.
            1 => (self.selected + 1) % len,
            -1 => (self.selected + len - 1) % len,
            _ => (self.selected as isize + delta).clamp(0, len as isize - 1) as usize,
        };
        self.scroll.scroll_to_item(self.selected);
    }
    fn chosen(&self) -> Option<&Entry> {
        self.entries.get(*self.shown.get(self.selected)?)
    }
}

impl Root {
    pub(crate) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.paste_dialog.is_some() || self.config_problem.is_some() {
            return;
        }
        self.mode = CommandMode::Normal;
        self.rename_tab = None;
        self.rename_pane = None;
        self.context_menu = None;
        self.palette = Some(CommandPalette::new(palette::entries(
            &self.preferences,
            &self.bindings,
        )));
        // Typing goes to the window, not to the shell behind it.
        self.focus.focus(window);
        cx.notify();
    }

    pub(crate) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.take().is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    /// A key while the palette is open. Always consumed: nothing reaches the shell.
    pub(crate) fn palette_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let modifiers = event.keystroke.modifiers;
        if self.bindings.lookup(&event.keystroke) == Some(GlobalShortcut::CommandPalette) {
            self.close_palette(window, cx);
            return;
        }
        let capslock = window.capslock().on;
        let Some(palette) = &mut self.palette else {
            return;
        };
        match key {
            "escape" => return self.close_palette(window, cx),
            "enter" => return self.run_chosen(window, cx),
            "down" => palette.step(1),
            "up" => palette.step(-1),
            "pagedown" => palette.step(PAGE as isize),
            "pageup" => palette.step(-(PAGE as isize)),
            "n" | "j" if modifiers.control => palette.step(1),
            "p" | "k" if modifiers.control => palette.step(-1),
            _ => {
                if type_into(&mut palette.query, event, capslock, MAX_QUERY) {
                    palette.refilter();
                }
            }
        }
        cx.notify();
    }

    fn run_chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = self
            .palette
            .as_ref()
            .and_then(|palette| palette.chosen())
            .map(|entry| entry.action)
        else {
            return;
        };
        self.palette = None;
        self.focus_active(window, cx);
        self.run_command(action, window, cx);
        cx.notify();
    }

    /// Do what an entry says.
    pub(crate) fn run_command(&mut self, action: Do, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            Do::Shortcut(shortcut) => {
                // The panes are not on screen while the settings are open.
                if !(self.settings && shortcut.is_pane_command()) {
                    self.run_shortcut(shortcut, window, cx);
                }
            }
            Do::Mode(action) => {
                if !self.settings {
                    self.run_mode_action(action, window, cx);
                }
            }
            Do::Flag(index) => {
                if let Some(flag) = FLAGS.get(index) {
                    let on = !(flag.get)(&self.preferences.general);
                    self.set_general(window, cx, |general| (flag.set)(general, on));
                }
            }
            Do::UpdateChecks => {
                let on = !self.preferences.updates.check;
                self.set_update_checks(on, window, cx);
            }
            Do::InstallOnQuit => {
                let on = !self.preferences.updates.install_on_quit;
                self.set_install_on_quit(on, window, cx);
            }
            Do::TabNames(names) => self.set_general(window, cx, |g| g.tab_names = names),
            Do::ThemeMode(theme) => self.set_theme(theme, window, cx),
            Do::Option(option) => self.set_option_as_alt(option, window, cx),
            Do::OpenSettings(page) => {
                if !self.settings {
                    self.toggle_settings(window, cx);
                }
                self.settings_page = page;
                self.ui.capturing = None;
                self.ui.message = None;
                cx.notify();
            }
            Do::Copy | Do::Paste => self.menu_clipboard(action == Do::Paste, cx),
            Do::Quit => {
                if self.request_quit(window, cx) {
                    cx.quit();
                }
            }
        }
    }

    pub(crate) fn palette_view(
        &self,
        palette: &CommandPalette,
        chrome: Chrome,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let Chrome {
            bg,
            bar,
            text,
            muted,
            selected,
            accent,
            border,
        } = chrome;
        let query = palette.query.clone();
        let mut list = div()
            .id("palette-list")
            .flex()
            .flex_col()
            .max_h(px(LIST_HEIGHT))
            .overflow_y_scroll()
            .track_scroll(&palette.scroll)
            .py_1();
        for (position, index) in palette.shown.iter().enumerate() {
            let entry = &palette.entries[*index];
            let current = position == palette.selected;
            let action = entry.action;
            let (state, state_color) = match entry.state {
                State::Switch(true) => (t("palette.on"), accent),
                State::Switch(false) => (t("palette.off"), muted),
                State::Choice(true) => (t("palette.current"), accent),
                State::Choice(false) | State::None => ("", muted),
            };
            list = list.child(
                div()
                    .id(("palette-row", position))
                    .h(px(ROW_HEIGHT))
                    .flex_none()
                    .mx_1()
                    .px_3()
                    .rounded_md()
                    .flex()
                    .items_center()
                    .gap_3()
                    .cursor_pointer()
                    .text_size(px(13.))
                    .text_color(rgb(text))
                    .when(current, |row| row.bg(rgb(selected)))
                    .when(!current, |row| {
                        row.hover(move |s| s.bg(rgb(mix(bar, text, 0.06))))
                    })
                    .child(
                        div()
                            .w(px(76.))
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(rgb(muted))
                            .child(entry.group),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(entry.title.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(rgb(if entry.keys.is_empty() {
                                state_color
                            } else {
                                muted
                            }))
                            .child(if entry.keys.is_empty() {
                                state.to_owned()
                            } else {
                                entry.keys.clone()
                            }),
                    )
                    .on_click(cx.listener(move |root, _, window, cx| {
                        root.palette = None;
                        root.focus_active(window, cx);
                        root.run_command(action, window, cx);
                        cx.notify();
                    })),
            );
        }
        let empty = palette.shown.is_empty();
        div()
            .id("palette-overlay")
            .absolute()
            .inset_0()
            .flex()
            .flex_col()
            .items_center()
            .pt(px(72.))
            .bg(gpui::rgba(0x00000066))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|root, _, window, cx| root.close_palette(window, cx)),
            )
            .child(
                div()
                    .id("palette")
                    .w(px(PALETTE_WIDTH))
                    .max_w(gpui::relative(0.92))
                    .flex()
                    .flex_col()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(border))
                    .bg(rgb(bar))
                    .text_color(rgb(text))
                    .shadow_lg()
                    .overflow_hidden()
                    // Clicks inside must not reach the overlay that closes it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .h(px(46.))
                            .flex_none()
                            .px_4()
                            .flex()
                            .items_center()
                            .border_b_1()
                            .border_color(rgb(border))
                            .text_size(px(15.))
                            .when(query.is_empty(), |row| {
                                row.child(div().w(px(1.5)).h(px(18.)).flex_none().bg(rgb(accent)))
                                    .child(
                                        div()
                                            .ml_1()
                                            .text_color(rgb(muted))
                                            .child(t("palette.placeholder")),
                                    )
                            })
                            .when(!query.is_empty(), |row| {
                                row.child(div().child(query.clone()))
                                    .child(div().w(px(1.5)).h(px(18.)).flex_none().bg(rgb(accent)))
                            }),
                    )
                    .child(if empty {
                        div()
                            .h(px(ROW_HEIGHT * 2.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(13.))
                            .text_color(rgb(muted))
                            .child(tr("palette.empty", &[("query", &query)]))
                            .into_any_element()
                    } else {
                        list.into_any_element()
                    })
                    .child(
                        div()
                            .h(px(28.))
                            .flex_none()
                            .px_4()
                            .flex()
                            .items_center()
                            .border_t_1()
                            .border_color(rgb(border))
                            .bg(rgb(bg))
                            .text_size(px(11.))
                            .text_color(rgb(muted))
                            .child(t("palette.hint")),
                    ),
            )
    }
}
