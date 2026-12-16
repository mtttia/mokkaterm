use crate::*;

/// Largest clipboard write accepted from a program through OSC 52.
pub(crate) const MAX_CLIPBOARD_BYTES: usize = 1 << 20;

pub(crate) struct View {
    pub(crate) terminal: Terminal,
    pub(crate) session: Session,
    pub(crate) focus: FocusHandle,
    pub(crate) status: Option<String>,
    pub(crate) cols: usize,
    pub(crate) rows: usize,
    pub(crate) preferences: Preferences,
    pub(crate) font: gpui::Font,
    pub(crate) cell_w: f32,
    pub(crate) cell_h: f32,
    pub(crate) selecting: bool,
    pub(crate) selection_position: Option<gpui::Point<gpui::Pixels>>,
    pub(crate) auto_scroll: i32,
    pub(crate) auto_scroll_running: bool,
    pub(crate) wheel: WheelAccumulator,
    pub(crate) system_theme: Theme,
    pub(crate) bindings: std::rc::Rc<Bindings>,
    pub(crate) view_active: bool,
    pub(crate) pane_bounds: PaneBounds,
    /// The search bar, while it is open.
    pub(crate) search: Option<SearchBar>,
    /// What was searched for last, to start the next search from.
    pub(crate) last_search: String,
    /// The link under the pointer while the link modifier is held.
    pub(crate) hover_link: Option<mokkaterm_terminal::Link>,
    pub(crate) link_modifier_held: bool,
    pub(crate) last_mouse: Option<gpui::Point<gpui::Pixels>>,
    /// A short message shown in the corner of the pane for a few seconds.
    pub(crate) notice: Option<String>,
    /// The title the program set for the session (OSC 0 / 2).
    pub(crate) title: Option<String>,
    /// Whether a coding agent runs here and has finished a task.
    pub(crate) tracker: AgentTracker,
}
pub(crate) struct PasteRequested(pub(crate) String);
impl gpui::EventEmitter<PasteRequested> for View {}

/// A coding agent that was working in the pane finished a task.
pub(crate) struct AgentFinished(pub(crate) mokkaterm_pty::activity::Agent);
impl gpui::EventEmitter<AgentFinished> for View {}

/// A program in the pane asked for a desktop notification (OSC 9 / OSC 777).
pub(crate) struct ProgramNotification {
    pub(crate) title: Option<String>,
    pub(crate) body: String,
}
impl gpui::EventEmitter<ProgramNotification> for View {}

pub(crate) struct SessionTerminated;
impl gpui::EventEmitter<SessionTerminated> for View {}
impl View {
    /// The keyboard encoding the program in this pane asked for.
    pub(crate) fn key_modes(&self) -> keyboard::KeyModes {
        let mode = *self.terminal.term().mode();
        let kitty = [
            (TermMode::DISAMBIGUATE_ESC_CODES, 1),
            (TermMode::REPORT_EVENT_TYPES, 2),
            (TermMode::REPORT_ALTERNATE_KEYS, 4),
            (TermMode::REPORT_ALL_KEYS_AS_ESC, 8),
            (TermMode::REPORT_ASSOCIATED_TEXT, 16),
        ]
        .into_iter()
        .filter(|(flag, _)| mode.contains(*flag))
        .fold(0, |bits, (_, bit)| bits | bit);
        keyboard::KeyModes {
            application_cursor: mode.contains(TermMode::APP_CURSOR),
            kitty,
            modify_other_keys: self.terminal.modify_other_keys(),
            option: self.preferences.terminal.option_as_alt,
        }
    }
    /// Send what the user typed or pasted, as opposed to the terminal's own replies.
    pub(crate) fn write_input(&mut self, b: Vec<u8>) {
        self.tracker.input(std::time::Instant::now());
        self.write(b);
    }
    /// The process poll saw `agent` (or none) in this pane.
    pub(crate) fn agent_seen(
        &mut self,
        agent: Option<mokkaterm_pty::activity::Agent>,
        cx: &mut Context<Self>,
    ) {
        if let Some(done) = self.tracker.poll(std::time::Instant::now(), agent) {
            cx.emit(AgentFinished(done));
        }
    }
    pub(crate) fn write(&mut self, b: Vec<u8>) {
        if let Err(e) = self.session.write(b) {
            self.status = Some(format!("Input error: {e}"));
        }
    }
    pub(crate) fn on_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let k = &ev.keystroke;
        if self.bindings.lookup(k).is_some() {
            return;
        }
        if self.search.is_some() && self.search_key(ev, window, cx) {
            cx.stop_propagation();
            return;
        }
        if k.modifiers.shift && !k.modifiers.control && !k.modifiers.platform {
            let pages = match k.key.as_str() {
                "pageup" => 1,
                "pagedown" => -1,
                _ => 0,
            };
            if pages != 0 {
                self.terminal.scroll(pages * self.rows as i32);
                cx.notify();
                return;
            }
        }
        let copy = (cfg!(target_os = "macos") && k.modifiers.platform && k.key == "c")
            || (cfg!(target_os = "linux")
                && k.modifiers.control
                && k.modifiers.shift
                && k.key == "c");
        // Stopping here keeps the menu bar, which shows the same keys, from doing it again.
        if copy {
            self.copy_selection(cx);
            cx.stop_propagation();
            return;
        }
        let paste = (cfg!(target_os = "macos") && k.modifiers.platform && k.key == "v")
            || (cfg!(target_os = "linux")
                && k.modifiers.control
                && k.modifiers.shift
                && k.key == "v");
        if paste {
            self.paste_clipboard(cx);
            cx.stop_propagation();
            return;
        }
        if let Some(bytes) = keyboard::encode(
            &with_capslock(&ev.keystroke, window.capslock().on),
            ev.is_held,
            self.key_modes(),
        ) {
            if self.preferences.general.scroll_on_input {
                self.terminal.scroll_to_bottom();
            }
            self.write_input(bytes);
            cx.notify();
        }
    }

    pub(crate) fn copy_selection(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = self.terminal.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    pub(crate) fn paste_clipboard(&mut self, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            cx.emit(PasteRequested(text));
        }
    }

    /// Type the paths of files dropped on the pane. A drop is deliberate and the text holds
    /// no newline, so it is not reviewed like a paste.
    pub(crate) fn drop_paths(&mut self, paths: &[std::path::PathBuf], cx: &mut Context<Self>) {
        let bracketed = self
            .terminal
            .term()
            .mode()
            .contains(TermMode::BRACKETED_PASTE);
        let Some(bytes) = dropped_paths_text(paths).and_then(|text| paste_bytes(&text, bracketed))
        else {
            self.show_notice(t("drop.rejected"), cx);
            return;
        };
        if self.preferences.general.scroll_on_input {
            self.terminal.scroll_to_bottom();
        }
        self.write_input(bytes);
        cx.notify();
    }

    /// Forget the screen above the line being typed and the scrollback.
    pub(crate) fn clear(&mut self, cx: &mut Context<Self>) {
        if self.terminal.clear() {
            self.hover_link = None;
            cx.notify();
        }
    }

    /// The directory of this pane's shell: what it reported, or else what the system says
    /// about its process.
    pub(crate) fn working_directory(&self) -> Option<std::path::PathBuf> {
        self.current_directory()
            .or_else(|| mokkaterm_pty::activity::process_directory(self.session.process_id()?))
    }

    pub(crate) fn point_for_mouse(&self, point: gpui::Point<gpui::Pixels>) -> Point {
        let col = ((f32::from(point.x) - self.pane_bounds.x - PADDING) / self.cell_w)
            .floor()
            .max(0.0) as usize;
        let row = ((f32::from(point.y) - self.pane_bounds.y - PADDING) / self.cell_h)
            .floor()
            .max(0.0) as usize;
        Point::new(
            Line(
                row.min(self.rows - 1) as i32 - self.terminal.term().grid().display_offset() as i32,
            ),
            Column(col.min(self.cols - 1)),
        )
    }
    pub(crate) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus.focus(window);
        if link_modifier(event.modifiers) && self.open_link_at(event.position, cx) {
            return;
        }
        let point = self.point_for_mouse(event.position);
        let mode = *self.terminal.term().mode();
        if mode.intersects(TermMode::MOUSE_MODE) && !event.modifiers.shift {
            if let Some(bytes) =
                mouse_bytes(point, mode.contains(TermMode::SGR_MOUSE), false, false)
            {
                self.write(bytes);
            }
            return;
        }
        self.selecting = true;
        self.selection_position = Some(event.position);
        // Single click: characters; double: words; triple: lines. Dragging keeps the unit.
        let kind = SelectionKind::from_click_count(event.click_count);
        if event.modifiers.shift && kind == SelectionKind::Simple && self.terminal.has_selection() {
            self.terminal.update_selection(point);
        } else {
            self.terminal.start_selection_with(point, kind);
        }
        cx.notify();
    }
    pub(crate) fn mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A divider, a tab or files being dragged across is not meant for the program.
        if cx.has_active_drag() {
            return;
        }
        self.last_mouse = Some(event.position);
        self.link_modifier_held = link_modifier(event.modifiers);
        self.update_hover_link(cx);
        let mode = *self.terminal.term().mode();
        if self.selecting {
            self.selection_position = Some(event.position);
            let y = f32::from(event.position.y);
            let bottom = self.pane_bounds.y + self.pane_bounds.height - PADDING;
            self.auto_scroll = if y < self.pane_bounds.y + PADDING {
                1
            } else if y > bottom {
                -1
            } else {
                0
            };
            self.terminal
                .update_selection(self.point_for_mouse(event.position));
            if self.auto_scroll != 0 && !self.auto_scroll_running {
                self.auto_scroll_running = true;
                let executor = cx.background_executor().clone();
                cx.spawn(async move |view, cx| {
                    loop {
                        executor.timer(std::time::Duration::from_millis(50)).await;
                        let keep = view
                            .update(cx, |view, cx| {
                                if !view.selecting || view.auto_scroll == 0 {
                                    view.auto_scroll_running = false;
                                    return false;
                                }
                                view.terminal.scroll(view.auto_scroll);
                                if let Some(point) = view.selection_position {
                                    view.terminal.update_selection(view.point_for_mouse(point));
                                }
                                cx.notify();
                                true
                            })
                            .unwrap_or(false);
                        if !keep {
                            break;
                        }
                    }
                })
                .detach();
            }
            cx.notify();
        } else if event.dragging()
            && mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)
            && let Some(bytes) = mouse_bytes(
                self.point_for_mouse(event.position),
                mode.contains(TermMode::SGR_MOUSE),
                false,
                true,
            )
        {
            self.write(bytes);
        }
    }
    pub(crate) fn mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cx.has_active_drag() {
            return;
        }
        let mode = *self.terminal.term().mode();
        if !self.selecting
            && mode.intersects(TermMode::MOUSE_MODE)
            && let Some(bytes) = mouse_bytes(
                self.point_for_mouse(event.position),
                mode.contains(TermMode::SGR_MOUSE),
                true,
                false,
            )
        {
            self.write(bytes);
        }
        if self.selecting
            && self.preferences.general.copy_on_select
            && let Some(text) = self.terminal.selected_text()
            && !text.is_empty()
        {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        self.selecting = false;
        self.auto_scroll = 0;
        self.selection_position = None;
    }
    pub(crate) fn scroll(
        &mut self,
        event: &ScrollWheelEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mode = *self.terminal.term().mode();
        let route = wheel_route(mode, event.modifiers.shift || self.selecting);
        let delta = match event.delta {
            ScrollDelta::Lines(point) => point.y,
            ScrollDelta::Pixels(point) => f32::from(point.y) / self.cell_h,
        };
        let steps = self.wheel.consume(route, delta);
        if steps == 0 {
            return;
        }
        match route {
            WheelRoute::History => {
                self.terminal.scroll(steps);
                self.refresh_hover_link(cx);
                if self.selecting {
                    let position = self.selection_position.unwrap_or(event.position);
                    self.terminal
                        .update_selection(self.point_for_mouse(position));
                }
                cx.notify();
            }
            WheelRoute::Mouse => {
                let mut point = self.point_for_mouse(event.position);
                point.line.0 += self.terminal.term().grid().display_offset() as i32;
                if let Some(report) = wheel_mouse_bytes(point, mode, steps > 0, event.modifiers) {
                    self.write(report.repeat(steps.unsigned_abs() as usize));
                }
            }
            WheelRoute::Alternate => {
                self.write(
                    alternate_scroll_bytes(steps > 0, mode.contains(TermMode::APP_CURSOR))
                        .repeat(steps.unsigned_abs() as usize),
                );
            }
        }
    }
    pub(crate) fn set_active(&mut self, active: bool, window: &Window) {
        if self.view_active != active
            && window.is_window_active()
            && self.terminal.term().mode().contains(TermMode::FOCUS_IN_OUT)
        {
            self.write(if active {
                b"\x1b[I".to_vec()
            } else {
                b"\x1b[O".to_vec()
            });
        }
        self.view_active = active;
    }
    pub(crate) fn focus_changed(&mut self, window: &mut Window, _: &mut Context<Self>) {
        if self.view_active && self.terminal.term().mode().contains(TermMode::FOCUS_IN_OUT) {
            self.write(if window.is_window_active() {
                b"\x1b[I".to_vec()
            } else {
                b"\x1b[O".to_vec()
            });
        }
    }
    pub(crate) fn output(&mut self, event: Output, cx: &mut Context<Self>) {
        match event {
            Output::Bytes(data) => {
                if let Some(done) = self.tracker.output(std::time::Instant::now()) {
                    cx.emit(AgentFinished(done));
                }
                let events = self.terminal.advance(&data);
                self.search_output_changed(cx);
                self.refresh_hover_link(cx);
                self.emit_shell_events(cx);
                for e in events {
                    match e {
                        Event::Bell if self.preferences.general.bell_attention => {
                            request_bell_attention()
                        }
                        Event::Title(title) => self.title = clean_title(&title),
                        Event::ResetTitle => self.title = None,
                        Event::PtyWrite(s) => self.write(s.into_bytes()),
                        Event::ClipboardStore(kind, text) => self.store_clipboard(kind, text, cx),
                        Event::ColorRequest(index, format) => {
                            if let Some(rgb) = self.query_color(index) {
                                self.write(format(rgb).into_bytes());
                            }
                        }
                        Event::TextAreaSizeRequest(format) => {
                            self.write(
                                format(alacritty_terminal::event::WindowSize {
                                    num_lines: self.rows as u16,
                                    num_cols: self.cols as u16,
                                    cell_width: self.cell_w.round().clamp(1.0, 255.0) as u16,
                                    cell_height: self.cell_h.round().clamp(1.0, 255.0) as u16,
                                })
                                .into_bytes(),
                            );
                        }
                        _ => {}
                    }
                }
            }
            Output::Error(e) => self.status = Some(format!("PTY error: {e}")),
            Output::Exited(status) => {
                self.status = Some(tr("session.ended", &[("status", &status.to_string())]))
            }
            Output::Closed => {
                if self.status.is_none() {
                    self.status = Some(t("session.stream_closed").into());
                }
            }
            Output::Terminated => cx.emit(SessionTerminated),
        };
        cx.notify();
    }
    /// OSC 52 write request (e.g. Claude Code copying its selection). Only the
    /// system clipboard is written, only for the pane in use, and the text is
    /// bounded; pasting it still goes through the paste confirmation.
    pub(crate) fn store_clipboard(
        &mut self,
        kind: alacritty_terminal::term::ClipboardType,
        text: String,
        cx: &mut Context<Self>,
    ) {
        if kind == alacritty_terminal::term::ClipboardType::Clipboard
            && self.preferences.general.allow_clipboard_write
            && self.view_active
            && !text.is_empty()
            && text.len() <= MAX_CLIPBOARD_BYTES
        {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }
    pub(crate) fn query_color(&self, index: usize) -> Option<alacritty_terminal::vte::ansi::Rgb> {
        use alacritty_terminal::vte::ansi::Rgb;
        let colors = self.terminal.term();
        if index > NamedColor::DimForeground as usize {
            return None;
        }
        if let Some(rgb) = colors.colors()[index] {
            return Some(rgb);
        }
        let palette = terminal_palette(self.system_theme, &self.preferences);
        let (foreground, background) = (palette.foreground, palette.background);
        let value = match index {
            0..=255 => palette_color(Color::Indexed(index as u8), foreground, palette.ghostty),
            i if i == NamedColor::Foreground as usize => foreground,
            i if i == NamedColor::Background as usize => background,
            i if i == NamedColor::Cursor as usize => palette.cursor,
            _ => foreground,
        };
        Some(Rgb {
            r: (value >> 16) as u8,
            g: (value >> 8) as u8,
            b: value as u8,
        })
    }
    pub(crate) fn set_font_family(&mut self, family: &str, cx: &mut Context<Self>) {
        self.preferences.appearance.font_family = family.to_owned();
        self.font = terminal_font(cx, family);
        (self.cell_w, self.cell_h) =
            cell_metrics(cx, &self.font, self.preferences.appearance.font_size);
        self.resize(self.pane_bounds, cx);
        cx.notify();
    }
    pub(crate) fn set_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        self.preferences.appearance.font_size = size;
        (self.cell_w, self.cell_h) = cell_metrics(cx, &self.font, size);
        // More or fewer cells now fit in the pane: update the PTY and the grid.
        self.resize(self.pane_bounds, cx);
        cx.notify();
    }
    pub(crate) fn resize(&mut self, bounds: PaneBounds, cx: &mut Context<Self>) {
        self.pane_bounds = bounds;
        let cols = (((bounds.width - PADDING * 2.) / self.cell_w).floor() as usize).clamp(2, 400);
        let rows = (((bounds.height - PADDING * 2.) / self.cell_h).floor() as usize).clamp(1, 200);
        if (cols, rows) != (self.cols, self.rows) {
            if let Err(e) = self.session.resize(PtySize {
                cols: cols as u16,
                rows: rows as u16,
                pixel_width: 0,
                pixel_height: 0,
            }) {
                self.status = Some(e.into());
            } else {
                self.terminal.resize(Size {
                    columns: cols,
                    lines: rows,
                });
                self.cols = cols;
                self.rows = rows;
                self.search_resized();
            }
            cx.notify();
        }
    }
}
