use alacritty_terminal::{
    event::Event,
    index::{Column, Line, Point},
    term::{TermMode, cell::Flags},
    vte::ansi::{Color, NamedColor},
};
use gpui::{
    App, AppContext, Application, Bounds, ClipboardItem, Context, Entity, FocusHandle, Focusable,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollDelta,
    ScrollWheelEvent, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use mokkaterm_config::{Preferences, Theme, ThemeVariant};
use mokkaterm_pty::threaded::{Output, Session};
use mokkaterm_terminal::{SelectionKind, Size, Terminal};
use mokkaterm_workspace::{Axis, Direction, Layout, PaneId, SessionDescriptor, SessionId};
use portable_pty::{CommandBuilder, PtySize};

mod bindings;
mod settings;
mod updates;

use bindings::{Bindings, GlobalShortcut};
use mokkaterm_i18n::{t, tr};
use settings::{SettingsPage, SettingsState};

gpui::actions!(paste_dialog, [Confirm]);
gpui::actions!(mokkaterm, [Quit]);

const PADDING: f32 = 18.;
const TAB_BAR_HEIGHT: f32 = 32.;

fn tab_bar_visible(tab_count: usize, macos: bool, fullscreen: bool) -> bool {
    tab_count > 1 || (macos && !fullscreen)
}

fn tab_bar_height(tab_count: usize, fullscreen: bool) -> f32 {
    if tab_bar_visible(tab_count, cfg!(target_os = "macos"), fullscreen) {
        TAB_BAR_HEIGHT
    } else {
        0.
    }
}
const STATUS_BAR_HEIGHT: f32 = 30.;
const MIN_FONT_SIZE: f32 = 8.;
const MAX_FONT_SIZE: f32 = 36.;
const FONT_STEP: f32 = 1.;

/// Next font size after a zoom step, kept inside the range accepted by the configuration.
fn stepped_font_size(current: f32, delta: f32) -> f32 {
    (current + delta).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
}

/// Terminal cell size in pixels for a font and size.
fn cell_metrics(cx: &App, font: &gpui::Font, size: f32) -> (f32, f32) {
    let font_id = cx.text_system().resolve_font(font);
    let cell_w = cx
        .text_system()
        .advance(font_id, px(size), 'M')
        .map(|advance| f32::from(advance.width))
        .unwrap_or(size * 0.6)
        .max(1.0);
    (cell_w, (size * 1.36).ceil())
}
const PANE_TITLE_HEIGHT: f32 = 24.;

fn resolved_theme(theme: Theme, appearance: gpui::WindowAppearance) -> Theme {
    match theme {
        Theme::System => match appearance {
            gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight => Theme::Light,
            gpui::WindowAppearance::Dark | gpui::WindowAppearance::VibrantDark => Theme::Dark,
        },
        explicit => explicit,
    }
}

/// Every colour of a theme: terminal (`background`, `foreground`, `cursor`) and
/// application chrome (the rest).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Palette {
    background: u32,
    foreground: u32,
    cursor: u32,
    window: u32,
    bar: u32,
    muted: u32,
    selected: u32,
    accent: u32,
    border: u32,
    /// Uses Ghostty's ANSI colours.
    ghostty: bool,
}
/// A built-in theme: three base colours, the chrome is derived from them.
#[derive(Clone, Copy)]
struct BuiltinTheme {
    id: &'static str,
    name: &'static str,
    background: u32,
    foreground: u32,
    cursor: u32,
}
impl BuiltinTheme {
    fn palette(&self) -> Palette {
        Palette {
            background: self.background,
            foreground: self.foreground,
            cursor: self.cursor,
            window: mix(self.background, self.foreground, 0.03),
            bar: mix(self.background, self.foreground, 0.08),
            muted: mix(self.foreground, self.background, 0.42),
            selected: mix(self.background, self.cursor, 0.24),
            accent: self.cursor,
            border: mix(self.background, self.foreground, 0.16),
            ghostty: self.id == "ghostty",
        }
    }
}
/// The colours of a theme in editing order; labels are the catalog keys
/// `theme_field.<id>` and `theme_field.<id>.help`.
const THEME_FIELDS: [&str; 9] = [
    "background",
    "foreground",
    "cursor",
    "window",
    "bar",
    "muted",
    "selected",
    "accent",
    "border",
];
impl Palette {
    fn fields(&self) -> [u32; 9] {
        [
            self.background,
            self.foreground,
            self.cursor,
            self.window,
            self.bar,
            self.muted,
            self.selected,
            self.accent,
            self.border,
        ]
    }
    fn from_fields(f: [u32; 9]) -> Self {
        Self {
            background: f[0],
            foreground: f[1],
            cursor: f[2],
            window: f[3],
            bar: f[4],
            muted: f[5],
            selected: f[6],
            accent: f[7],
            border: f[8],
            ghostty: false,
        }
    }
    fn custom(theme: &mokkaterm_config::CustomTheme) -> Self {
        let mut fields = [0u32; 9];
        for (slot, text) in fields.iter_mut().zip(theme.colors()) {
            *slot = mokkaterm_config::parse_hex_color(text).unwrap_or(0);
        }
        Self::from_fields(fields)
    }
}
/// Colours of the application chrome (tab bar, status bar, settings, dialogs),
/// derived from the selected theme so the whole window follows it.
#[derive(Clone, Copy)]
struct Chrome {
    bg: u32,
    bar: u32,
    text: u32,
    muted: u32,
    selected: u32,
    accent: u32,
    border: u32,
}
fn mix(from: u32, to: u32, amount: f32) -> u32 {
    let channel = |shift: u32| {
        let a = ((from >> shift) & 0xff) as f32;
        let b = ((to >> shift) & 0xff) as f32;
        (a + (b - a) * amount).round().clamp(0., 255.) as u32
    };
    channel(16) << 16 | channel(8) << 8 | channel(0)
}
impl Palette {
    fn chrome(&self) -> Chrome {
        Chrome {
            bg: self.window,
            bar: self.bar,
            text: self.foreground,
            muted: self.muted,
            selected: self.selected,
            accent: self.accent,
            border: self.border,
        }
    }
}
const DARK_PALETTES: [BuiltinTheme; 7] = [
    BuiltinTheme {
        id: "mokka",
        name: "Mokka",
        background: 0x1f130d,
        foreground: 0xf0e2cf,
        cursor: 0xe39b45,
    },
    BuiltinTheme {
        id: "midnight",
        name: "Midnight",
        background: 0x111722,
        foreground: 0xd6e1ee,
        cursor: 0x71d7ce,
    },
    BuiltinTheme {
        id: "graphite",
        name: "Graphite",
        background: 0x24262c,
        foreground: 0xe8e8e8,
        cursor: 0x7fc4bb,
    },
    BuiltinTheme {
        id: "deep-sea",
        name: "Deep sea",
        background: 0x12252c,
        foreground: 0xcce9e8,
        cursor: 0x78d4d0,
    },
    BuiltinTheme {
        id: "aubergine",
        name: "Aubergine",
        background: 0x241c2a,
        foreground: 0xeadff0,
        cursor: 0xd4a6df,
    },
    BuiltinTheme {
        id: "dusk",
        name: "Dusk",
        background: 0x252321,
        foreground: 0xece4d7,
        cursor: 0xa8c6a0,
    },
    BuiltinTheme {
        id: "ghostty",
        name: "Ghostty",
        background: 0x282c34,
        foreground: 0xffffff,
        cursor: 0xffffff,
    },
];
const LIGHT_PALETTES: [BuiltinTheme; 6] = [
    BuiltinTheme {
        id: "latte",
        name: "Latte",
        background: 0xf6ede1,
        foreground: 0x2b1a12,
        cursor: 0xb8691d,
    },
    BuiltinTheme {
        id: "cloud",
        name: "Cloud",
        background: 0xf3f7f7,
        foreground: 0x26383e,
        cursor: 0x368e84,
    },
    BuiltinTheme {
        id: "paper",
        name: "Paper",
        background: 0xfaf6ef,
        foreground: 0x3e3936,
        cursor: 0x518780,
    },
    BuiltinTheme {
        id: "mist",
        name: "Mist",
        background: 0xedf3f8,
        foreground: 0x2c3c4b,
        cursor: 0x458c92,
    },
    BuiltinTheme {
        id: "sand",
        name: "Sand",
        background: 0xf5f0e5,
        foreground: 0x433d35,
        cursor: 0x728e6e,
    },
    BuiltinTheme {
        id: "frost",
        name: "Frost",
        background: 0xf7f8fa,
        foreground: 0x353c4a,
        cursor: 0x51999c,
    },
];
fn variant_of(theme: Theme) -> ThemeVariant {
    if theme == Theme::Light {
        ThemeVariant::Light
    } else {
        ThemeVariant::Dark
    }
}
fn selected_theme_id(prefs: &Preferences, variant: ThemeVariant) -> &str {
    match variant {
        ThemeVariant::Light => &prefs.appearance.light_palette,
        ThemeVariant::Dark => &prefs.appearance.dark_palette,
    }
}
/// A theme available for selection: built-in or defined by the user.
struct ThemeEntry {
    id: String,
    name: String,
    palette: Palette,
    builtin: bool,
}
fn theme_entries(prefs: &Preferences, variant: ThemeVariant) -> Vec<ThemeEntry> {
    let builtins = match variant {
        ThemeVariant::Light => &LIGHT_PALETTES[..],
        ThemeVariant::Dark => &DARK_PALETTES[..],
    };
    let mut entries: Vec<ThemeEntry> = builtins
        .iter()
        .map(|b| ThemeEntry {
            id: b.id.into(),
            name: b.name.into(),
            palette: b.palette(),
            builtin: true,
        })
        .collect();
    entries.extend(
        prefs
            .themes
            .iter()
            .filter(|(_, t)| t.mode == variant)
            .map(|(id, t)| ThemeEntry {
                id: id.clone(),
                name: t.name.clone(),
                palette: Palette::custom(t),
                builtin: false,
            }),
    );
    entries
}
fn terminal_palette(theme: Theme, prefs: &Preferences) -> Palette {
    let variant = variant_of(theme);
    let id = selected_theme_id(prefs, variant);
    theme_entries(prefs, variant)
        .into_iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.palette)
        .unwrap_or_else(|| {
            let fallback = match variant {
                ThemeVariant::Light => &LIGHT_PALETTES[0],
                ThemeVariant::Dark => &DARK_PALETTES[0],
            };
            fallback.palette()
        })
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct PaneBounds {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

/// Largest clipboard write accepted from a program through OSC 52.
const MAX_CLIPBOARD_BYTES: usize = 1 << 20;

struct View {
    terminal: Terminal,
    session: Session,
    focus: FocusHandle,
    status: Option<String>,
    cols: usize,
    rows: usize,
    preferences: Preferences,
    font: gpui::Font,
    cell_w: f32,
    cell_h: f32,
    selecting: bool,
    selection_position: Option<gpui::Point<gpui::Pixels>>,
    auto_scroll: i32,
    auto_scroll_running: bool,
    wheel: WheelAccumulator,
    system_theme: Theme,
    bindings: std::rc::Rc<Bindings>,
    view_active: bool,
    pane_bounds: PaneBounds,
}
#[cfg(target_os = "macos")]
fn request_bell_attention() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSRequestUserAttentionType};
    if let Some(main_thread) = MainThreadMarker::new() {
        NSApplication::sharedApplication(main_thread)
            .requestUserAttention(NSRequestUserAttentionType::InformationalRequest);
    }
}

#[cfg(not(target_os = "macos"))]
fn request_bell_attention() {}

#[cfg(target_os = "macos")]
fn drag_native_window() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    if let Some(main_thread) = MainThreadMarker::new() {
        let app = NSApplication::sharedApplication(main_thread);
        if let (Some(window), Some(event)) = (app.keyWindow(), app.currentEvent()) {
            window.performWindowDragWithEvent(&event);
        }
    }
}
#[cfg(not(target_os = "macos"))]
fn drag_native_window() {}

/// The system "Reduce motion" accessibility setting.
#[cfg(target_os = "macos")]
fn reduce_motion() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}
#[cfg(not(target_os = "macos"))]
fn reduce_motion() -> bool {
    false
}

/// How often the tab bar re-checks which tabs have a running process.
const ACTIVITY_INTERVAL: std::time::Duration = std::time::Duration::from_millis(1500);

/// Mark shown next to the name of a tab whose shell is running a process.
/// It appears once with a short arrival (the dot grows and a ring spreads and
/// fades) and then stays still: a perpetual loop would repaint the window at
/// frame rate for as long as a server or build keeps running.
fn busy_mark(tab: u64, started: u64, accent: u32, reduce_motion: bool) -> gpui::AnyElement {
    use gpui::{Animation, AnimationExt, ease_out_quint};
    const BOX: f32 = 12.;
    const DOT: f32 = 6.;
    let duration = std::time::Duration::from_millis(if reduce_motion { 160 } else { 620 });
    let dot = div()
        .absolute()
        .rounded_full()
        .bg(rgb(accent))
        .with_animation(
            ("busy-dot", tab * 1_000_000 + started % 1_000_000),
            Animation::new(duration).with_easing(ease_out_quint()),
            move |dot, delta| {
                // The dot settles in the first part of the arrival.
                let grow = if reduce_motion {
                    1.
                } else {
                    (delta * 2.2).min(1.)
                };
                let size = DOT * (0.3 + 0.7 * grow);
                let offset = (BOX - size) / 2.;
                dot.size(px(size))
                    .left(px(offset))
                    .top(px(offset))
                    .opacity(if reduce_motion { delta } else { 1. })
            },
        );
    let mut mark = div().relative().flex_none().size(px(BOX)).child(dot);
    if !reduce_motion {
        mark = mark.child(
            div()
                .absolute()
                .rounded_full()
                .border_1()
                .border_color(rgb(accent))
                .with_animation(
                    ("busy-ring", tab * 1_000_000 + started % 1_000_000),
                    Animation::new(duration).with_easing(ease_out_quint()),
                    move |ring, delta| {
                        let size = DOT + (BOX + 4. - DOT) * delta;
                        let offset = (BOX - size) / 2.;
                        ring.size(px(size))
                            .left(px(offset))
                            .top(px(offset))
                            .opacity((1. - delta) * 0.8)
                    },
                ),
        );
    }
    mark.into_any_element()
}

struct PasteRequested(String);
impl gpui::EventEmitter<PasteRequested> for View {}

struct SessionTerminated;
impl gpui::EventEmitter<SessionTerminated> for View {}
impl View {
    fn write(&mut self, b: Vec<u8>) {
        if let Err(e) = self.session.write(b) {
            self.status = Some(format!("Input error: {e}"));
        }
    }
    fn on_key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &ev.keystroke;
        if self.bindings.lookup(k).is_some() {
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
        if copy {
            if let Some(text) = self.terminal.selected_text() {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            return;
        }
        let paste = (cfg!(target_os = "macos") && k.modifiers.platform && k.key == "v")
            || (cfg!(target_os = "linux")
                && k.modifiers.control
                && k.modifiers.shift
                && k.key == "v");
        if paste {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                cx.emit(PasteRequested(text));
            }
            return;
        }
        if let Some(bytes) = key_bytes(
            &with_capslock(&ev.keystroke, window.capslock().on),
            self.terminal.term().mode().contains(TermMode::APP_CURSOR),
        ) {
            if self.preferences.general.scroll_on_input {
                self.terminal.scroll_to_bottom();
            }
            self.write(bytes);
            cx.notify();
        }
    }

    fn point_for_mouse(&self, point: gpui::Point<gpui::Pixels>) -> Point {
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
    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window);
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
    fn mouse_move(&mut self, event: &MouseMoveEvent, _window: &mut Window, cx: &mut Context<Self>) {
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
    fn mouse_up(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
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
    fn scroll(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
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
    fn set_active(&mut self, active: bool, window: &Window) {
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
    fn focus_changed(&mut self, window: &mut Window, _: &mut Context<Self>) {
        if self.view_active && self.terminal.term().mode().contains(TermMode::FOCUS_IN_OUT) {
            self.write(if window.is_window_active() {
                b"\x1b[I".to_vec()
            } else {
                b"\x1b[O".to_vec()
            });
        }
    }
    fn output(&mut self, event: Output, cx: &mut Context<Self>) {
        match event {
            Output::Bytes(data) => {
                for e in self.terminal.advance(&data) {
                    match e {
                        Event::Bell if self.preferences.general.bell_attention => {
                            request_bell_attention()
                        }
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
    fn store_clipboard(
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
    fn query_color(&self, index: usize) -> Option<alacritty_terminal::vte::ansi::Rgb> {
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
    fn set_font_family(&mut self, family: &str, cx: &mut Context<Self>) {
        self.preferences.appearance.font_family = family.to_owned();
        self.font = terminal_font(cx, family);
        (self.cell_w, self.cell_h) =
            cell_metrics(cx, &self.font, self.preferences.appearance.font_size);
        self.resize(self.pane_bounds, cx);
        cx.notify();
    }
    fn set_font_size(&mut self, size: f32, cx: &mut Context<Self>) {
        self.preferences.appearance.font_size = size;
        (self.cell_w, self.cell_h) = cell_metrics(cx, &self.font, size);
        // More or fewer cells now fit in the pane: update the PTY and the grid.
        self.resize(self.pane_bounds, cx);
        cx.notify();
    }
    fn resize(&mut self, bounds: PaneBounds, cx: &mut Context<Self>) {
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
            }
            cx.notify();
        }
    }
}
/// The keystroke as typed with Caps Lock taken into account. GPUI builds
/// `key_char` from Shift and Option only, so with Caps Lock on letters would
/// still arrive in lower case. As on macOS, Caps Lock upper-cases letters
/// (with or without Shift) and leaves digits and symbols alone.
fn with_capslock(k: &gpui::Keystroke, capslock: bool) -> gpui::Keystroke {
    let mut k = k.clone();
    if capslock && !k.modifiers.control && !k.modifiers.platform {
        k.key_char = k
            .key_char
            .map(|text| text.chars().flat_map(char::to_uppercase).collect());
    }
    k
}
fn key_bytes(k: &gpui::Keystroke, application_cursor: bool) -> Option<Vec<u8>> {
    if k.modifiers.platform {
        return None;
    }
    // Zsh's ZLE and readline use Meta-b/Meta-f for backward/forward-word.
    // Do not prepend Escape to a complete cursor-key escape sequence.
    if k.modifiers.alt && !k.modifiers.control && !k.modifiers.shift {
        match k.key.as_str() {
            "left" => return Some(b"\x1bb".to_vec()),
            "right" => return Some(b"\x1bf".to_vec()),
            _ => {}
        }
    }
    let text = match k.key.as_str() {
        "enter" => Some("\r".into()),
        "backspace" => Some("\x7f".into()),
        "tab" => Some("\t".into()),
        "escape" => Some("\x1b".into()),
        "delete" => Some("\x1b[3~".into()),
        "home" => Some(
            if application_cursor {
                "\x1bOH"
            } else {
                "\x1b[H"
            }
            .into(),
        ),
        "end" => Some(
            if application_cursor {
                "\x1bOF"
            } else {
                "\x1b[F"
            }
            .into(),
        ),
        "pageup" => Some("\x1b[5~".into()),
        "pagedown" => Some("\x1b[6~".into()),
        "up" => Some(
            if application_cursor {
                "\x1bOA"
            } else {
                "\x1b[A"
            }
            .into(),
        ),
        "down" => Some(
            if application_cursor {
                "\x1bOB"
            } else {
                "\x1b[B"
            }
            .into(),
        ),
        "right" => Some(
            if application_cursor {
                "\x1bOC"
            } else {
                "\x1b[C"
            }
            .into(),
        ),
        "left" => Some(
            if application_cursor {
                "\x1bOD"
            } else {
                "\x1b[D"
            }
            .into(),
        ),
        _ if k.modifiers.control && k.key.len() == 1 => k.key.as_bytes().first().and_then(|b| {
            b.is_ascii_alphabetic()
                .then(|| String::from(char::from(b.to_ascii_lowercase() - b'a' + 1)))
        }),
        _ => k
            .key_char
            .clone()
            .or_else(|| (k.key.len() == 1).then(|| k.key.clone())),
    }?;
    let mut bytes = text.into_bytes();
    if k.modifiers.alt {
        bytes.insert(0, 27);
    }
    Some(bytes)
}

/// The PTY is untrusted; clipboard input is explicit and control escapes are removed.
fn paste_bytes(text: &str, bracketed: bool) -> Option<Vec<u8>> {
    if text.len() > 65_536 || (!bracketed && text.contains(['\n', '\r'])) {
        return None;
    }
    let clean: String = text
        .chars()
        .filter(|c| !c.is_control() || matches!(*c, '\t' | '\r' | '\n'))
        .collect();
    if bracketed {
        Some(
            format!(
                "\x1b[200~{}\x1b[201~",
                clean.replace("\r\n", "\n").replace('\n', "\r")
            )
            .into_bytes(),
        )
    } else {
        Some(clean.into_bytes())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WheelRoute {
    History,
    Mouse,
    Alternate,
}

fn wheel_route(mode: TermMode, bypass_mouse: bool) -> WheelRoute {
    if bypass_mouse {
        WheelRoute::History
    } else if mode.intersects(TermMode::MOUSE_MODE) {
        WheelRoute::Mouse
    } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
        WheelRoute::Alternate
    } else {
        WheelRoute::History
    }
}

#[derive(Default)]
struct WheelAccumulator {
    remainder: f32,
    route: Option<WheelRoute>,
}
impl WheelAccumulator {
    fn consume(&mut self, route: WheelRoute, delta: f32) -> i32 {
        if self.route != Some(route) {
            self.remainder = 0.;
            self.route = Some(route);
        }
        if !delta.is_finite() || delta == 0. {
            return 0;
        }
        if self.remainder.signum() != delta.signum() {
            self.remainder = 0.;
        }
        self.remainder += delta.clamp(-100., 100.);
        let steps = self.remainder.trunc() as i32;
        self.remainder -= steps as f32;
        steps
    }
}

fn alternate_scroll_bytes(up: bool, application_cursor: bool) -> &'static [u8] {
    match (up, application_cursor) {
        (true, false) => b"\x1b[A",
        (false, false) => b"\x1b[B",
        (true, true) => b"\x1bOA",
        (false, true) => b"\x1bOB",
    }
}

/// Encode a wheel press in the active xterm mouse protocol.
fn wheel_mouse_bytes(
    point: Point,
    mode: TermMode,
    up: bool,
    modifiers: gpui::Modifiers,
) -> Option<Vec<u8>> {
    let col = point.column.0.checked_add(1)?;
    let row = usize::try_from(point.line.0).ok()?.checked_add(1)?;
    let code = if up { 64_u8 } else { 65_u8 }
        + if modifiers.alt { 8 } else { 0 }
        + if modifiers.control { 16 } else { 0 };
    if mode.contains(TermMode::SGR_MOUSE) {
        return Some(format!("\x1b[<{code};{col};{row}M").into_bytes());
    }
    if mode.contains(TermMode::UTF8_MOUSE) {
        if col > 2015 || row > 2015 {
            return None;
        }
        let mut report = String::from("\x1b[M");
        report.push(char::from(code + 32));
        report.push(char::from_u32((col + 32) as u32)?);
        report.push(char::from_u32((row + 32) as u32)?);
        return Some(report.into_bytes());
    }
    if col <= 223 && row <= 223 {
        Some(vec![
            27,
            b'[',
            b'M',
            code + 32,
            (col + 32) as u8,
            (row + 32) as u8,
        ])
    } else {
        None
    }
}

fn mouse_bytes(point: Point, sgr: bool, released: bool, motion: bool) -> Option<Vec<u8>> {
    let col = point.column.0 + 1;
    let row = usize::try_from(point.line.0).ok()? + 1;
    if sgr {
        let code = if motion { 32 } else { 0 };
        Some(
            format!(
                "\x1b[<{code};{col};{row}{}",
                if released { 'm' } else { 'M' }
            )
            .into_bytes(),
        )
    } else if col <= 223 && row <= 223 {
        let code = if released {
            3
        } else if motion {
            32
        } else {
            0
        };
        Some(vec![
            27,
            b'[',
            b'M',
            32 + code,
            (32 + col) as u8,
            (32 + row) as u8,
        ])
    } else {
        None
    }
}

/// Shells emit glyphs rather than font names. Prefer an installed monospace Nerd Font
/// for automatic selection; never replace an explicit user preference.
fn choose_font(requested: &str, available: &[String]) -> String {
    if !requested.eq_ignore_ascii_case("auto") {
        return requested.to_owned();
    }
    const PREFERRED: &[&str] = &[
        "MesloLGS Nerd Font Mono",
        "MesloLGS Nerd Font",
        "JetBrainsMono Nerd Font Mono",
        "Hack Nerd Font Mono",
        "FiraCode Nerd Font Mono",
        "CaskaydiaCove Nerd Font Mono",
    ];
    for preferred in PREFERRED {
        if let Some(found) = available
            .iter()
            .find(|name| name.eq_ignore_ascii_case(preferred))
        {
            return found.clone();
        }
    }
    if let Some(found) = available.iter().find(|name| {
        let name = name.to_ascii_lowercase();
        name.contains("nerd font") && name.contains("mono") && !name.contains("propo")
    }) {
        return found.clone();
    }
    if cfg!(target_os = "macos") {
        "Menlo".into()
    } else {
        "monospace".into()
    }
}

fn color(c: Color, fallback: u32) -> u32 {
    match c {
        Color::Spec(c) => (u32::from(c.r) << 16) | (u32::from(c.g) << 8) | u32::from(c.b),
        Color::Named(n) => match n {
            NamedColor::Black => 0x24282a,
            NamedColor::Red => 0xd7786c,
            NamedColor::Green => 0xa4c9ab,
            NamedColor::Yellow => 0xd0ae79,
            NamedColor::Blue => 0x92b8d2,
            NamedColor::Magenta => 0xc49fc4,
            NamedColor::Cyan => 0x8cc5c5,
            NamedColor::White => 0xd8ddd8,
            NamedColor::BrightBlack => 0x7c8380,
            NamedColor::BrightRed => 0xf28f80,
            NamedColor::BrightGreen => 0xc1e6c9,
            NamedColor::BrightYellow => 0xf0cb91,
            NamedColor::BrightBlue => 0xb3d9f1,
            NamedColor::BrightMagenta => 0xe3bce3,
            NamedColor::BrightCyan => 0xa8e1df,
            NamedColor::BrightWhite => 0xffffff,
            _ => fallback,
        },
        Color::Indexed(i) => {
            if i < 16 {
                return [
                    0x24282a, 0xd7786c, 0xa4c9ab, 0xd0ae79, 0x92b8d2, 0xc49fc4, 0x8cc5c5, 0xd8ddd8,
                    0x7c8380, 0xf28f80, 0xc1e6c9, 0xf0cb91, 0xb3d9f1, 0xe3bce3, 0xa8e1df, 0xffffff,
                ][usize::from(i)];
            }
            if i >= 232 {
                let v = 8 + 10 * (i as u32 - 232);
                return v << 16 | v << 8 | v;
            }
            let i = (i - 16) as u32;
            let cv = |n: u32| if n == 0 { 0 } else { 55 + 40 * n };
            cv(i / 36) << 16 | cv(i / 6 % 6) << 8 | cv(i % 6)
        }
    }
}
// Ghostty's built-in ANSI palette, used only by the Ghostty preset.
const GHOSTTY_ANSI: [u32; 16] = [
    0x1d1f21, 0xcc6666, 0xb5bd68, 0xf0c674, 0x81a2be, 0xb294bb, 0x8abeb7, 0xc5c8c6, 0x666666,
    0xd54e53, 0xb9ca4a, 0xe7c547, 0x7aa6da, 0xc397d8, 0x70c0b1, 0xeaeaea,
];

fn palette_color(c: Color, fallback: u32, ghostty: bool) -> u32 {
    if ghostty {
        let index = match c {
            Color::Indexed(index) if index < 16 => Some(index as usize),
            Color::Named(name) if (name as usize) < 16 => Some(name as usize),
            _ => None,
        };
        if let Some(index) = index {
            return GHOSTTY_ANSI[index];
        }
    }
    color(c, fallback)
}

fn rgb_to_u32(rgb: alacritty_terminal::vte::ansi::Rgb) -> u32 {
    (u32::from(rgb.r) << 16) | (u32::from(rgb.g) << 8) | u32::from(rgb.b)
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct RunStyle {
    foreground: u32,
    background: u32,
    bold: bool,
    italic: bool,
    underline: bool,
    default_background: bool,
}
struct CellRun {
    text: String,
    columns: usize,
    style: RunStyle,
}

fn line_runs(
    terminal: &Terminal,
    row: usize,
    columns: usize,
    background: u32,
    foreground: u32,
    cursor_color: u32,
    ghostty: bool,
) -> Vec<CellRun> {
    let term = terminal.term();
    let grid = term.grid();
    let renderable = term.renderable_content();
    let mut runs: Vec<CellRun> = Vec::new();
    let mut column = 0;
    while column < columns {
        let point = Point::new(
            Line(row as i32 - renderable.display_offset as i32),
            Column(column),
        );
        let cell = &grid[point];
        let cursor = renderable.cursor.point == point
            && !matches!(
                renderable.cursor.shape,
                alacritty_terminal::vte::ansi::CursorShape::Hidden
            );
        let override_color = |c: Color, default| match c {
            Color::Named(n) => {
                term.colors()[n].map_or_else(|| palette_color(c, default, ghostty), rgb_to_u32)
            }
            Color::Indexed(i) => term.colors()[usize::from(i)]
                .map_or_else(|| palette_color(c, default, ghostty), rgb_to_u32),
            Color::Spec(_) => color(c, default),
        };
        let mut fg = override_color(cell.fg, foreground);
        let mut bg = override_color(cell.bg, background);
        if cell.flags.contains(Flags::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        if renderable
            .selection
            .is_some_and(|range| range.contains(point))
        {
            bg = 0x526c60;
        }
        if cursor {
            fg = background;
            bg = cursor_color;
        }
        let style = RunStyle {
            foreground: fg,
            background: bg,
            bold: cell.flags.contains(Flags::BOLD),
            italic: cell.flags.contains(Flags::ITALIC),
            underline: cell.flags.intersects(Flags::ALL_UNDERLINES),
            default_background: cell.bg == Color::Named(NamedColor::Background)
                && !cell.flags.contains(Flags::INVERSE)
                && !cursor
                && !renderable
                    .selection
                    .is_some_and(|range| range.contains(point)),
        };
        let wide = cell.flags.contains(Flags::WIDE_CHAR) && column + 1 < columns;
        let width = if wide { 2 } else { 1 };
        if runs.last().is_none_or(|run| run.style != style) {
            runs.push(CellRun {
                text: String::new(),
                columns: 0,
                style,
            });
        }
        if let Some(run) = runs.last_mut() {
            if cell.flags.intersects(
                Flags::WIDE_CHAR_SPACER | Flags::HIDDEN | Flags::LEADING_WIDE_CHAR_SPACER,
            ) {
                run.text.push(' ');
            } else {
                run.text.push(cell.c);
                if let Some(chars) = cell.zerowidth() {
                    run.text.extend(chars);
                }
            }
            run.columns += width;
        }
        column += width;
    }
    runs
}

impl Render for View {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = terminal_palette(self.system_theme, &self.preferences);
        let (background, foreground, cursor_color) =
            (palette.background, palette.foreground, palette.cursor);
        let mut body = div()
            .flex()
            .flex_col()
            .font(self.font.clone())
            .text_size(px(self.preferences.appearance.font_size))
            .line_height(px(self.cell_h));
        for row_index in 0..self.rows {
            let mut row = div().flex().h(px(self.cell_h));
            for run in line_runs(
                &self.terminal,
                row_index,
                self.cols,
                background,
                foreground,
                cursor_color,
                palette.ghostty,
            ) {
                row = row.child(
                    div()
                        .w(px(self.cell_w * run.columns as f32))
                        .h(px(self.cell_h))
                        .flex_none()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .when(!run.style.default_background, |d| {
                            d.bg(rgb(run.style.background))
                        })
                        .text_color(rgb(run.style.foreground))
                        .when(run.style.bold, |d| d.font_weight(gpui::FontWeight::BOLD))
                        .when(run.style.italic, |d| d.italic())
                        .when(run.style.underline, |d| d.underline())
                        .child(run.text),
                );
            }
            body = body.child(row);
        }
        div()
            .key_context("MokkaTerminal")
            .w_full()
            .flex_1()
            .overflow_hidden()
            .bg(gpui::Rgba {
                a: self.preferences.appearance.background_opacity,
                ..rgb(background)
            })
            .p(px(PADDING))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::mouse_up))
            .on_scroll_wheel(cx.listener(Self::scroll))
            .child(body)
            .when_some(self.status.clone(), |d, s| {
                d.child(div().text_color(rgb(0xd7786c)).child(s))
            })
    }
}
type Completions = std::sync::Arc<std::sync::Mutex<Vec<std::sync::mpsc::Receiver<()>>>>;
struct PreparedSession {
    session: Session,
    output: std::sync::mpsc::Receiver<Output>,
    completion: std::sync::mpsc::Receiver<()>,
}
fn prepare_session(preferences: &Preferences) -> anyhow::Result<PreparedSession> {
    let shell = preferences.selected_shell();
    let mut command = match &shell.program {
        Some(program) => CommandBuilder::new(program),
        None => CommandBuilder::new_default_prog(),
    };
    if shell.program.is_some() {
        command.args(&shell.args);
    }
    for (key, value) in &shell.env {
        command.env(key, value);
    }
    if let Some(directory) = &shell.directory {
        anyhow::ensure!(
            directory.is_dir(),
            "shell directory is not a directory: {}",
            directory.display()
        );
        command.cwd(directory);
    }
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    command.env("TERM_PROGRAM", "MokkaTerm");
    let mut session = Session::spawn(command, PtySize::default())?;
    let output = session
        .take_output()
        .ok_or_else(|| anyhow::anyhow!("output unavailable"))?;
    let completion = session
        .take_completion()
        .ok_or_else(|| anyhow::anyhow!("completion unavailable"))?;
    Ok(PreparedSession {
        session,
        output,
        completion,
    })
}

/// The terminal font for a configured family, with Nerd Font fallbacks and
/// ligatures off so every cell keeps its width.
fn terminal_font(cx: &App, family: &str) -> gpui::Font {
    let available = cx.text_system().all_font_names();
    let chosen = choose_font(family, &available);
    let mut font = gpui::font(chosen.clone());
    font.features = gpui::FontFeatures(std::sync::Arc::new(vec![
        ("calt".into(), 0),
        ("liga".into(), 0),
        ("clig".into(), 0),
    ]));
    let auto_nerd = choose_font("auto", &available);
    let mut fallback = Vec::new();
    if let Some(symbols) = available
        .iter()
        .find(|name| name.eq_ignore_ascii_case("Symbols Nerd Font Mono"))
        && !symbols.eq_ignore_ascii_case(&chosen)
    {
        fallback.push(symbols.clone());
    }
    if auto_nerd.to_ascii_lowercase().contains("nerd font")
        && !auto_nerd.eq_ignore_ascii_case(&chosen)
        && !fallback
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&auto_nerd))
    {
        fallback.push(auto_nerd);
    }
    if !fallback.is_empty() {
        font.fallbacks = Some(gpui::FontFallbacks::from_fonts(fallback));
    }
    font
}

fn create_view(
    prepared: PreparedSession,
    preferences: Preferences,
    completions: &Completions,
    window: &mut Window,
    cx: &mut App,
) -> anyhow::Result<Entity<View>> {
    let terminal = Terminal::with_scrollback(
        Size {
            columns: 80,
            lines: 24,
        },
        preferences.terminal.scrollback,
    )
    .ok_or_else(|| anyhow::anyhow!("invalid initial terminal size"))?;
    completions
        .lock()
        .map_err(|_| anyhow::anyhow!("completion lock poisoned"))?
        .push(prepared.completion);
    let (tx, rx) = async_channel::bounded(8);
    std::thread::Builder::new()
        .name("pty-ui-bridge".into())
        .spawn(move || {
            while let Ok(event) = prepared.output.recv() {
                if tx.send_blocking(event).is_err() {
                    break;
                }
            }
        })?;
    Ok(cx.new(|cx| {
        let focus = cx.focus_handle();
        let font = terminal_font(cx, &preferences.appearance.font_family);
        let (cell_w, cell_h) = cell_metrics(cx, &font, preferences.appearance.font_size);
        let mut v = View {
            terminal,
            session: prepared.session,
            focus,
            status: None,
            cols: 80,
            rows: 24,
            system_theme: resolved_theme(preferences.appearance.theme, window.appearance()),
            bindings: std::rc::Rc::new(Bindings::new(&preferences)),
            preferences,
            font,
            cell_w,
            cell_h,
            selecting: false,
            selection_position: None,
            auto_scroll: 0,
            auto_scroll_running: false,
            wheel: WheelAccumulator::default(),
            view_active: false,
            pane_bounds: PaneBounds {
                x: 0.,
                y: 0.,
                width: f32::from(window.viewport_size().width),
                height: f32::from(window.viewport_size().height) - STATUS_BAR_HEIGHT,
            },
        };
        v.resize(v.pane_bounds, cx);
        cx.observe_window_activation(window, |v, w, cx| v.focus_changed(w, cx))
            .detach();
        cx.observe_window_appearance(window, |v, w, cx| {
            v.system_theme = resolved_theme(v.preferences.appearance.theme, w.appearance());
            cx.notify();
        })
        .detach();
        cx.spawn(async move |view, cx| {
            while let Ok(event) = rx.recv().await {
                let mut batch = Vec::with_capacity(16);
                batch.push(event);
                while batch.len() < 16 {
                    match rx.try_recv() {
                        Ok(event) => batch.push(event),
                        Err(_) => break,
                    }
                }
                if view
                    .update(cx, |v, cx| {
                        for event in batch {
                            v.output(event, cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        v
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommandMode {
    Normal,
    Tab,
    Pane,
    Resize,
}

/// Which neighbour a tab command acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}
/// Index of the tab next to `index` on `side`, if there is one (no wrapping).
fn neighbor_tab(index: usize, len: usize, side: Side) -> Option<usize> {
    match side {
        Side::Left => index.checked_sub(1),
        Side::Right => Some(index + 1).filter(|next| *next < len),
    }
    .filter(|_| index < len)
}
/// Index of the merged tab once the tab at `source` was merged into `target`
/// and removed from the bar.
fn active_index_after_merging_tab(source: usize, target: usize) -> usize {
    if target < source { target } else { source }
}
/// Root split ratio giving every pane of a merged tab the same share of space.
fn merge_ratio(first_panes: usize, second_panes: usize) -> f32 {
    (first_panes as f32 / (first_panes + second_panes).max(1) as f32).clamp(0.2, 0.8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ModeAction {
    Exit,
    NewTab,
    PreviousTab,
    NextTab,
    MoveTab(Side),
    TabToPane(Side),
    CloseTab,
    RenameTab,
    NewPane,
    Focus(Direction),
    Move(Direction),
    ClosePane,
    RenamePane,
    PaneToTab,
    Resize(Direction, bool),
    FontIncrease,
    FontDecrease,
}
fn mode_action(mode: CommandMode, key: &gpui::Keystroke) -> Option<ModeAction> {
    if key.modifiers.control || key.modifiers.alt || key.modifiers.platform {
        return None;
    }
    if matches!(key.key.as_str(), "escape" | "enter") {
        return Some(ModeAction::Exit);
    }
    match (mode, key.key.to_ascii_lowercase().as_str()) {
        (CommandMode::Tab, "n") => Some(ModeAction::NewTab),
        (CommandMode::Tab, "left") => Some(ModeAction::PreviousTab),
        (CommandMode::Tab, "right") => Some(ModeAction::NextTab),
        (CommandMode::Tab, "h") => Some(ModeAction::MoveTab(Side::Left)),
        (CommandMode::Tab, "l") => Some(ModeAction::MoveTab(Side::Right)),
        (CommandMode::Tab, "j") => Some(ModeAction::TabToPane(Side::Left)),
        (CommandMode::Tab, "k") => Some(ModeAction::TabToPane(Side::Right)),
        (CommandMode::Tab, "x") => Some(ModeAction::CloseTab),
        (CommandMode::Tab, "r") => Some(ModeAction::RenameTab),
        (CommandMode::Pane, "n") => Some(ModeAction::NewPane),
        (CommandMode::Pane, "x") => Some(ModeAction::ClosePane),
        (CommandMode::Pane, "c") => Some(ModeAction::RenamePane),
        (CommandMode::Pane, "t") => Some(ModeAction::PaneToTab),
        (CommandMode::Pane, "left") => Some(ModeAction::Move(Direction::Left)),
        (CommandMode::Pane, "right") => Some(ModeAction::Move(Direction::Right)),
        (CommandMode::Pane, "up") => Some(ModeAction::Move(Direction::Up)),
        (CommandMode::Pane, "down") => Some(ModeAction::Move(Direction::Down)),
        (CommandMode::Pane, "h") => Some(ModeAction::Focus(Direction::Left)),
        (CommandMode::Pane, "l") => Some(ModeAction::Focus(Direction::Right)),
        (CommandMode::Pane, "k") => Some(ModeAction::Focus(Direction::Up)),
        (CommandMode::Pane, "j") => Some(ModeAction::Focus(Direction::Down)),
        (CommandMode::Resize, "left") => Some(ModeAction::Resize(Direction::Left, true)),
        (CommandMode::Resize, "right") => Some(ModeAction::Resize(Direction::Right, true)),
        (CommandMode::Resize, "up") => Some(ModeAction::Resize(Direction::Up, true)),
        (CommandMode::Resize, "down") => Some(ModeAction::Resize(Direction::Down, true)),
        (CommandMode::Resize, "h") => Some(ModeAction::Resize(Direction::Left, false)),
        (CommandMode::Resize, "l") => Some(ModeAction::Resize(Direction::Right, false)),
        (CommandMode::Resize, "k") => Some(ModeAction::Resize(Direction::Up, false)),
        (CommandMode::Resize, "j") => Some(ModeAction::Resize(Direction::Down, false)),
        (CommandMode::Resize, "+" | "=" | "plus") => Some(ModeAction::FontIncrease),
        (CommandMode::Resize, "-" | "_" | "minus") => Some(ModeAction::FontDecrease),
        _ => None,
    }
}

fn take_mode_action(mode: &mut CommandMode, key: &gpui::Keystroke) -> Option<ModeAction> {
    let action = mode_action(*mode, key)?;
    // Tab navigation and directional pane/resize operations can be repeated until Escape.
    if !matches!(
        action,
        ModeAction::PreviousTab
            | ModeAction::NextTab
            | ModeAction::MoveTab(_)
            | ModeAction::Move(_)
            | ModeAction::Focus(_)
            | ModeAction::Resize(_, _)
            | ModeAction::FontIncrease
            | ModeAction::FontDecrease
    ) {
        *mode = CommandMode::Normal;
    }
    Some(action)
}

#[derive(Clone, Copy)]
enum StatusAction {
    Mode(CommandMode),
    Key(&'static str),
}

struct Tab {
    id: u64,
    name: String,
    layout: Layout,
    focused: PaneId,
    maximized: bool,
    panes: std::collections::HashMap<PaneId, Entity<View>>,
    pane_names: std::collections::HashMap<PaneId, String>,
    /// Per-tab pane counter: the number given to the next pane created in this tab.
    next_pane_number: u32,
    pane_numbers: std::collections::HashMap<PaneId, u32>,
}
impl Tab {
    fn assign_pane_number(&mut self, pane: PaneId) {
        self.pane_numbers.insert(pane, self.next_pane_number);
        self.next_pane_number += 1;
    }
    fn pane_label(&self, pane: PaneId) -> String {
        self.pane_names.get(&pane).cloned().unwrap_or_else(|| {
            tr(
                "pane.default_name",
                &[(
                    "number",
                    &self
                        .pane_numbers
                        .get(&pane)
                        .copied()
                        .unwrap_or(1)
                        .to_string(),
                )],
            )
        })
    }
    /// Take over every pane of `other`, whose layout was already joined into
    /// `layout`. The pane that was focused in `other` stays focused.
    fn absorb(&mut self, other: Tab, layout: Layout) {
        for pane in other.pane_order() {
            self.assign_pane_number(pane);
        }
        self.layout = layout;
        self.focused = other.focused;
        self.maximized = false;
        self.panes.extend(other.panes);
        self.pane_names.extend(other.pane_names);
    }
    fn pane_order(&self) -> Vec<PaneId> {
        fn visit(layout: &Layout, out: &mut Vec<PaneId>) {
            match layout {
                Layout::Pane { pane_id, .. } => out.push(*pane_id),
                Layout::Split { first, second, .. } => {
                    visit(first, out);
                    visit(second, out);
                }
            }
        }
        let mut panes = Vec::new();
        visit(&self.layout, &mut panes);
        panes
    }
    /// `id` is the unique internal id, `number` the user-visible tab counter.
    fn new(id: u64, number: u64, view: Entity<View>) -> Self {
        let pane = PaneId(id);
        Self {
            id,
            name: tr("tab.default_name", &[("number", &number.to_string())]),
            layout: Layout::Pane {
                pane_id: pane,
                session_id: SessionId(id),
                session: SessionDescriptor::default(),
            },
            focused: pane,
            maximized: false,
            panes: [(pane, view)].into(),
            pane_names: Default::default(),
            next_pane_number: 2,
            pane_numbers: [(pane, 1)].into(),
        }
    }
    fn placements(&self, window: &Window, header_height: f32) -> Vec<(PaneId, PaneBounds)> {
        let size = window.viewport_size();
        if self.maximized {
            return vec![(
                self.focused,
                PaneBounds {
                    x: 0.,
                    y: header_height,
                    width: f32::from(size.width).max(1.),
                    height: (f32::from(size.height) - header_height - STATUS_BAR_HEIGHT).max(1.),
                },
            )];
        }
        self.tiled_placements(window, header_height)
    }
    fn tiled_placements(&self, window: &Window, header_height: f32) -> Vec<(PaneId, PaneBounds)> {
        let size = window.viewport_size();
        let width = f32::from(size.width).clamp(1., u16::MAX as f32) as u16;
        let height = (f32::from(size.height) - header_height - STATUS_BAR_HEIGHT)
            .clamp(1., u16::MAX as f32) as u16;
        self.layout
            .placements(width, height, 1, 1)
            .unwrap_or_default()
            .into_iter()
            .map(|p| {
                let gap = if self.panes.len() > 1 { 2. } else { 0. };
                (
                    p.pane,
                    PaneBounds {
                        x: p.rect.x as f32 + gap,
                        y: header_height + p.rect.y as f32 + gap,
                        width: (p.rect.columns as f32 - gap * 2.).max(1.),
                        height: (p.rect.lines as f32 - gap * 2.).max(1.),
                    },
                )
            })
            .collect()
    }
}

fn pane_in_direction(
    placements: &[(PaneId, PaneBounds)],
    focused: PaneId,
    direction: Direction,
) -> Option<PaneId> {
    let current = placements.iter().find(|(id, _)| *id == focused)?.1;
    let center_x = current.x + current.width / 2.;
    let center_y = current.y + current.height / 2.;
    placements
        .iter()
        .filter(|(id, _)| *id != focused)
        .filter_map(|(id, candidate)| {
            let x = candidate.x + candidate.width / 2.;
            let y = candidate.y + candidate.height / 2.;
            let overlap_y = candidate.y < current.y + current.height
                && candidate.y + candidate.height > current.y;
            let overlap_x = candidate.x < current.x + current.width
                && candidate.x + candidate.width > current.x;
            let (distance, alignment) = match direction {
                Direction::Left if overlap_y && candidate.x + candidate.width <= current.x => (
                    current.x - candidate.x - candidate.width,
                    (center_y - y).abs(),
                ),
                Direction::Right if overlap_y && candidate.x >= current.x + current.width => (
                    candidate.x - current.x - current.width,
                    (center_y - y).abs(),
                ),
                Direction::Up if overlap_x && candidate.y + candidate.height <= current.y => (
                    current.y - candidate.y - candidate.height,
                    (center_x - x).abs(),
                ),
                Direction::Down if overlap_x && candidate.y >= current.y + current.height => (
                    candidate.y - current.y - current.height,
                    (center_x - x).abs(),
                ),
                _ => return None,
            };
            Some((*id, distance, alignment))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)))
        .map(|(id, _, _)| id)
}

fn move_pane_in_direction(
    layout: &mut Layout,
    placements: &[(PaneId, PaneBounds)],
    pane: PaneId,
    direction: Direction,
) -> anyhow::Result<bool> {
    if let Some(target) = pane_in_direction(placements, pane, direction) {
        layout.swap_panes(pane, target)?;
        return Ok(true);
    }
    let Some(current) = placements
        .iter()
        .find(|(id, _)| *id == pane)
        .map(|(_, b)| *b)
    else {
        return Ok(false);
    };
    let nearest = placements
        .iter()
        .filter(|(id, _)| *id != pane)
        .min_by(|(_, a), (_, b)| {
            let distance = |candidate: &PaneBounds| {
                let dx = (current.x - (candidate.x + candidate.width))
                    .max(candidate.x - (current.x + current.width))
                    .max(0.);
                let dy = (current.y - (candidate.y + candidate.height))
                    .max(candidate.y - (current.y + current.height))
                    .max(0.);
                let cx = current.x + current.width / 2. - candidate.x - candidate.width / 2.;
                let cy = current.y + current.height / 2. - candidate.y - candidate.height / 2.;
                (dx * dx + dy * dy, cx * cx + cy * cy)
            };
            let a = distance(a);
            let b = distance(b);
            a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1))
        });
    if let Some((target, _)) = nearest {
        layout.place_pane_next_to(pane, *target, direction)?;
        return Ok(true);
    }
    Ok(false)
}

/// `Some(true)` when something runs, `Some(false)` when the shells are idle,
/// `None` when it could not be told.
fn running_state(activity: mokkaterm_pty::activity::Activity) -> Option<bool> {
    match activity {
        mokkaterm_pty::activity::Activity::Busy => Some(true),
        mokkaterm_pty::activity::Activity::Idle => Some(false),
        mokkaterm_pty::activity::Activity::Unknown => None,
    }
}

struct PasteDialog {
    source: Entity<View>,
    editor: Entity<gpui_component::input::InputState>,
    error: Option<String>,
}

struct Root {
    tabs: Vec<Tab>,
    active: usize,
    next_id: u64,
    /// Global tab counter used for default tab names.
    next_tab_number: u64,
    settings: bool,
    settings_page: SettingsPage,
    ui: SettingsState,
    bindings: std::rc::Rc<Bindings>,
    paste_dialog: Option<PasteDialog>,
    opacity_drag: Option<gpui::Bounds<gpui::Pixels>>,
    opacity_focused: bool,
    rename_tab: Option<String>,
    rename_pane: Option<(PaneId, String)>,
    tab_scroll: gpui::ScrollHandle,
    closing_tabs: std::collections::HashSet<u64>,
    closing_panes: std::collections::HashSet<PaneId>,
    /// A quit confirmation is being worked out or shown.
    quitting: bool,
    mode: CommandMode,
    starting: bool,
    preferences: Preferences,
    path: std::path::PathBuf,
    completions: Completions,
    focus: FocusHandle,
    error: Option<String>,
    save_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    save_lock: std::sync::Arc<std::sync::Mutex<()>>,
    updates: updates::UpdateState,
    /// Tabs with a running process, mapped to the check that first saw it,
    /// so the arrival of the mark replays each time a process starts.
    busy_tabs: std::collections::HashMap<u64, u64>,
    activity_checks: u64,
}
fn active_index_after_removing_tab(
    active: usize,
    removed: usize,
    remaining: usize,
) -> Option<usize> {
    if remaining == 0 {
        None
    } else if removed < active {
        Some(active - 1)
    } else {
        Some(active.min(remaining - 1))
    }
}
impl Root {
    /// Poll, off the UI thread, which tabs have a process running in any pane.
    fn start_activity_watch(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |root, cx| {
            loop {
                cx.background_executor().timer(ACTIVITY_INTERVAL).await;
                let Ok(tabs) = root.update(cx, |root, cx| {
                    root.tabs
                        .iter()
                        .map(|tab| {
                            let shells: Vec<_> = tab
                                .panes
                                .values()
                                .map(|view| view.read(cx).session.process_id())
                                .collect();
                            (tab.id, shells)
                        })
                        .collect::<Vec<_>>()
                }) else {
                    return;
                };
                let (ids, shells): (Vec<u64>, Vec<_>) = tabs.into_iter().unzip();
                let activity = cx
                    .background_executor()
                    .spawn(async move { mokkaterm_pty::activity::tabs_activity(&shells) })
                    .await;
                if root
                    .update(cx, |root, cx| root.apply_activity(&ids, &activity, cx))
                    .is_err()
                {
                    return;
                }
            }
        })
        .detach();
    }
    fn apply_activity(
        &mut self,
        ids: &[u64],
        activity: &[mokkaterm_pty::activity::Activity],
        cx: &mut Context<Self>,
    ) {
        self.activity_checks += 1;
        let check = self.activity_checks;
        let busy: std::collections::HashMap<u64, u64> = ids
            .iter()
            .zip(activity)
            .filter(|(_, activity)| **activity == mokkaterm_pty::activity::Activity::Busy)
            .map(|(id, _)| (*id, self.busy_tabs.get(id).copied().unwrap_or(check)))
            .collect();
        if busy != self.busy_tabs {
            self.busy_tabs = busy;
            cx.notify();
        }
    }
    fn observe_pane(view: &Entity<View>, pane: PaneId, window: &Window, cx: &mut Context<Self>) {
        cx.subscribe_in(
            view,
            window,
            |root, source, event: &PasteRequested, window, cx| {
                if root.paste_dialog.is_none() {
                    let text: String = event
                        .0
                        .replace("\r\n", "\n")
                        .replace('\r', "\n")
                        .chars()
                        .filter(|c| !c.is_control() || matches!(*c, '\t' | '\n'))
                        .collect();
                    if !root.preferences.general.reviews_paste(&text) {
                        let bracketed = source
                            .read(cx)
                            .terminal
                            .term()
                            .mode()
                            .contains(TermMode::BRACKETED_PASTE);
                        // Text that cannot be sent as typed is still reviewed.
                        if let Some(bytes) = paste_bytes(&text, bracketed) {
                            source.update(cx, |view, cx| {
                                if view.preferences.general.scroll_on_input {
                                    view.terminal.scroll_to_bottom();
                                }
                                view.write(bytes);
                                cx.notify();
                            });
                            return;
                        }
                    }
                    root.sync_component_theme(window, cx);
                    let editor = cx.new(|cx| {
                        gpui_component::input::InputState::new(window, cx)
                            .multi_line(true)
                            .rows(10)
                            .default_value(text)
                    });
                    let focus = editor.read(cx).focus_handle(cx);
                    root.paste_dialog = Some(PasteDialog {
                        source: source.clone(),
                        editor,
                        error: None,
                    });
                    focus.focus(window);
                    cx.notify();
                }
            },
        )
        .detach();
        cx.subscribe_in(
            view,
            window,
            move |root, _, _: &SessionTerminated, window, cx| {
                root.session_terminated(pane, window, cx);
            },
        )
        .detach();
    }

    fn session_terminated(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.panes.contains_key(&pane))
        else {
            return;
        };
        if self
            .paste_dialog
            .as_ref()
            .is_some_and(|dialog| self.tabs[index].panes.get(&pane) == Some(&dialog.source))
        {
            self.paste_dialog = None;
        }
        let was_active = index == self.active;
        if self.tabs[index].panes.len() == 1 {
            self.tabs.remove(index);
            let Some(active) = active_index_after_removing_tab(self.active, index, self.tabs.len())
            else {
                window.remove_window();
                return;
            };
            self.active = active;
            if was_active {
                self.rename_tab = None;
                self.rename_pane = None;
            }
        } else {
            let tab = &mut self.tabs[index];
            if let Err(error) = tab.layout.remove(pane) {
                self.error = Some(tr(
                    "error.remove_session",
                    &[("error", &format!("{error:#}"))],
                ));
                cx.notify();
                return;
            }
            tab.panes.remove(&pane);
            tab.pane_names.remove(&pane);
            tab.pane_numbers.remove(&pane);
            if self.rename_pane.as_ref().is_some_and(|(id, _)| *id == pane) {
                self.rename_pane = None;
            }
            if tab.focused == pane {
                tab.focused = tab.layout.first_pane();
                tab.maximized = false;
            }
        }
        self.resize_panes(window, cx);
        if was_active {
            self.focus_active(window, cx);
            if self.rename_tab.is_some() {
                self.focus.focus(window);
            }
        }
        cx.notify();
    }
    fn resize_panes(&mut self, window: &Window, cx: &mut Context<Self>) {
        let header_height = tab_bar_height(self.tabs.len(), window.is_fullscreen());
        for tab in &self.tabs {
            for (id, bounds) in tab.placements(window, header_height) {
                if let Some(view) = tab.panes.get(&id) {
                    // The wrapper's one-pixel border is outside the terminal content.
                    let title = if tab.panes.len() > 1 {
                        PANE_TITLE_HEIGHT
                    } else {
                        0.
                    };
                    let content = PaneBounds {
                        x: bounds.x + 1.,
                        y: bounds.y + 1. + title,
                        width: (bounds.width - 2.).max(1.),
                        height: (bounds.height - 2. - title).max(1.),
                    };
                    view.update(cx, |view, cx| view.resize(content, cx));
                }
            }
        }
    }
    fn focus_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.resize_panes(window, cx);
        for (index, tab) in self.tabs.iter().enumerate() {
            for (id, pane) in &tab.panes {
                let active = !self.settings && index == self.active && *id == tab.focused;
                pane.update(cx, |view, _| view.set_active(active, window));
            }
        }
        if !self.settings
            && self.mode == CommandMode::Normal
            && self.rename_tab.is_none()
            && self.rename_pane.is_none()
        {
            if let Some(tab) = self.tabs.get(self.active)
                && let Some(view) = tab.panes.get(&tab.focused)
            {
                view.read(cx).focus.focus(window);
            }
        } else {
            self.focus.focus(window);
        }
    }
    fn focus_pane(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.panes.contains_key(&pane)
        {
            tab.focused = pane;
            self.focus_active(window, cx);
            cx.notify();
        }
    }
    fn enter_mode(&mut self, mode: CommandMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.settings {
            return;
        }
        self.mode = mode;
        self.focus_active(window, cx);
        cx.notify();
    }
    fn run_mode_action(&mut self, action: ModeAction, window: &mut Window, cx: &mut Context<Self>) {
        let header_height = tab_bar_height(self.tabs.len(), window.is_fullscreen());
        match action {
            ModeAction::Exit => self.enter_mode(CommandMode::Normal, window, cx),
            ModeAction::NewTab => self.new_tab(window, cx),
            ModeAction::PreviousTab if !self.tabs.is_empty() => self.select_tab(
                (self.active + self.tabs.len() - 1) % self.tabs.len(),
                window,
                cx,
            ),
            ModeAction::NextTab if !self.tabs.is_empty() => {
                self.select_tab((self.active + 1) % self.tabs.len(), window, cx)
            }
            ModeAction::PreviousTab | ModeAction::NextTab => {}
            ModeAction::MoveTab(side) => self.move_tab(side, window, cx),
            ModeAction::TabToPane(side) => self.tab_into_neighbor(side, window, cx),
            ModeAction::CloseTab => self.close_tab(self.active, window, cx),
            ModeAction::RenameTab => {
                if let Some(tab) = self.tabs.get(self.active) {
                    self.rename_tab = Some(tab.name.clone());
                    self.focus.focus(window);
                    cx.notify();
                }
            }
            ModeAction::NewPane => {
                self.split_pane(Axis::Vertical, window, cx);
            }
            ModeAction::Focus(direction) => {
                if let Some(tab) = self.tabs.get(self.active)
                    && let Some(pane) = pane_in_direction(
                        &tab.tiled_placements(window, header_height),
                        tab.focused,
                        direction,
                    )
                {
                    self.focus_pane(pane, window, cx);
                }
            }
            ModeAction::Move(direction) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    let placements = tab.tiled_placements(window, header_height);
                    match move_pane_in_direction(
                        &mut tab.layout,
                        &placements,
                        tab.focused,
                        direction,
                    ) {
                        Ok(true) => {
                            self.focus_active(window, cx);
                            cx.notify();
                        }
                        Ok(false) => {}
                        Err(error) => {
                            self.error =
                                Some(tr("error.move_pane", &[("error", &format!("{error:#}"))]));
                            cx.notify();
                        }
                    }
                }
            }
            ModeAction::ClosePane => self.close_pane(window, cx),
            ModeAction::PaneToTab => self.pane_to_new_tab(window, cx),
            ModeAction::RenamePane => {
                if let Some(tab) = self.tabs.get(self.active) {
                    let pane = tab.focused;
                    self.rename_pane = Some((pane, tab.pane_label(pane)));
                    self.focus_active(window, cx);
                    cx.notify();
                }
            }
            ModeAction::FontIncrease => self.change_font_size(FONT_STEP, window, cx),
            ModeAction::FontDecrease => self.change_font_size(-FONT_STEP, window, cx),
            ModeAction::Resize(direction, grow) => {
                if let Some(tab) = self.tabs.get_mut(self.active)
                    && !tab.maximized
                    && tab
                        .layout
                        .resize_edge(tab.focused, direction, grow, 0.05)
                        .unwrap_or(false)
                {
                    self.resize_panes(window, cx);
                    cx.notify();
                }
            }
        }
    }
    fn split_pane(&mut self, axis: Axis, window: &mut Window, cx: &mut Context<Self>) {
        if self.starting || self.settings {
            return;
        }
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        let (tab_id, target) = (tab.id, tab.focused);
        self.starting = true;
        self.error = None;
        cx.notify();
        let prefs = self.preferences.clone();
        let task = cx.background_spawn(async move { prepare_session(&prefs) });
        cx.spawn_in(window, async move |root, cx| {
            let prepared = task.await;
            let _ = root.update_in(cx, |root, window, cx| {
                root.starting = false;
                if let Some(index) = root
                    .tabs
                    .iter()
                    .position(|t| t.id == tab_id && t.panes.contains_key(&target))
                {
                    let id = PaneId(root.next_id);
                    let mut layout = root.tabs[index].layout.clone();
                    let result = layout
                        .split(
                            target,
                            axis,
                            0.5,
                            id,
                            SessionId(id.0),
                            SessionDescriptor::default(),
                        )
                        .and_then(|()| {
                            create_view(
                                prepared?,
                                root.preferences.clone(),
                                &root.completions,
                                window,
                                cx,
                            )
                        });
                    match result {
                        Ok(view) => {
                            Self::observe_pane(&view, id, window, cx);
                            root.next_id += 1;
                            let tab = &mut root.tabs[index];
                            tab.layout = layout;
                            tab.panes.insert(id, view);
                            tab.assign_pane_number(id);
                            tab.focused = id;
                            tab.maximized = false;
                            root.focus_active(window, cx);
                        }
                        Err(error) => {
                            root.error =
                                Some(tr("error.create_pane", &[("error", &format!("{error:#}"))]))
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn close_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(self.active) else {
            return;
        };
        if tab.panes.len() == 1 {
            self.close_tab(self.active, window, cx);
            return;
        }
        let (tab_id, pane) = (tab.id, tab.focused);
        let Some(view) = tab.panes.get(&pane) else {
            return;
        };
        if !self.closing_panes.insert(pane) {
            return;
        }
        let process = view.read(cx).session.process_id();
        let check =
            cx.background_spawn(async move { mokkaterm_pty::activity::tab_activity(&[process]) });
        cx.spawn_in(window, async move |root, cx| {
            let activity = check.await;
            let _ = root.update_in(cx, |root, window, cx| {
                if !root
                    .tabs
                    .iter()
                    .any(|t| t.id == tab_id && t.panes.contains_key(&pane))
                {
                    root.closing_panes.remove(&pane);
                    return;
                }
                if !root
                    .preferences
                    .general
                    .confirms_close(running_state(activity))
                {
                    root.finish_close_pane(tab_id, pane, window, cx);
                    return;
                }
                let detail = match activity {
                    mokkaterm_pty::activity::Activity::Busy => t("dialog.close_pane.busy"),
                    mokkaterm_pty::activity::Activity::Idle => t("dialog.close_pane.idle"),
                    mokkaterm_pty::activity::Activity::Unknown => t("dialog.close_pane.unknown"),
                };
                let answer = window.prompt(
                    gpui::PromptLevel::Warning,
                    t("dialog.close_pane.title"),
                    Some(detail),
                    &[t("dialog.close"), t("dialog.cancel")],
                    cx,
                );
                cx.spawn_in(window, async move |root, cx| {
                    let confirmed = matches!(answer.await, Ok(0));
                    let _ = root.update_in(cx, |root, window, cx| {
                        if confirmed {
                            root.finish_close_pane(tab_id, pane, window, cx);
                        } else {
                            root.closing_panes.remove(&pane);
                        }
                    });
                })
                .detach();
            });
        })
        .detach();
    }
    fn finish_close_pane(
        &mut self,
        tab_id: u64,
        pane: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.closing_panes.remove(&pane);
        let Some(index) = self.tabs.iter().position(|t| t.id == tab_id) else {
            return;
        };
        let tab = &mut self.tabs[index];
        if !tab.panes.contains_key(&pane) {
            return;
        }
        if tab.panes.len() == 1 {
            self.close_tab(index, window, cx);
            return;
        }
        if tab.layout.remove(pane).is_ok() {
            tab.panes.remove(&pane);
            tab.pane_names.remove(&pane);
            tab.pane_numbers.remove(&pane);
            tab.maximized = false;
            if tab.focused == pane {
                tab.focused = tab.layout.first_pane();
            }
            if self.rename_pane.as_ref().is_some_and(|(id, _)| *id == pane) {
                self.rename_pane = None;
            }
            self.resize_panes(window, cx);
            self.focus_active(window, cx);
            cx.notify();
        }
    }
    fn cycle_pane(
        &mut self,
        backwards: bool,
        swap: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        let panes = tab.pane_order();
        if panes.len() < 2 {
            return;
        }
        let Some(index) = panes.iter().position(|id| *id == tab.focused) else {
            return;
        };
        let next = if backwards {
            (index + panes.len() - 1) % panes.len()
        } else {
            (index + 1) % panes.len()
        };
        let target = panes[next];
        if swap {
            let _ = tab.layout.swap_panes(tab.focused, target);
        } else {
            tab.focused = target;
        }
        self.focus_active(window, cx);
        cx.notify();
    }
    fn resize_pane(&mut self, amount: f32, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.get_mut(self.active)
            && tab.layout.resize_pane(tab.focused, amount).is_ok()
        {
            self.resize_panes(window, cx);
            cx.notify();
        }
    }
    fn pane_to_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if tab.panes.len() < 2 || !tab.panes.contains_key(&tab.focused) {
            return;
        }
        let pane = tab.focused;
        if tab.layout.remove(pane).is_err() {
            return;
        }
        let Some(view) = tab.panes.remove(&pane) else {
            return;
        };
        let pane_name = tab.pane_names.remove(&pane);
        tab.pane_numbers.remove(&pane);
        tab.focused = tab.layout.first_pane();
        tab.maximized = false;
        let id = self.next_id;
        self.next_id += 1;
        let number = self.next_tab_number;
        self.next_tab_number += 1;
        self.tabs.push(Tab {
            id,
            name: tr("tab.default_name", &[("number", &number.to_string())]),
            layout: Layout::Pane {
                pane_id: pane,
                session_id: SessionId(pane.0),
                session: SessionDescriptor::default(),
            },
            focused: pane,
            maximized: false,
            panes: [(pane, view)].into(),
            pane_names: pane_name.map(|name| (pane, name)).into_iter().collect(),
            next_pane_number: 2,
            pane_numbers: [(pane, 1)].into(),
        });
        self.active = self.tabs.len() - 1;
        self.focus_active(window, cx);
        cx.notify();
    }
    /// Swap the active tab with its neighbour; the tab stays active.
    fn move_tab(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = neighbor_tab(self.active, self.tabs.len(), side) else {
            return;
        };
        self.tabs.swap(self.active, target);
        self.active = target;
        self.tab_scroll.scroll_to_item(target);
        self.focus_active(window, cx);
        cx.notify();
    }
    /// Turn the active tab into panes of the neighbouring tab: its whole
    /// layout is placed beside the neighbour's, on the side it came from, and
    /// the sessions keep running.
    fn tab_into_neighbor(&mut self, side: Side, window: &mut Window, cx: &mut Context<Self>) {
        let source = self.active;
        let Some(target) = neighbor_tab(source, self.tabs.len(), side) else {
            return;
        };
        if self.settings
            || self.closing_tabs.contains(&self.tabs[source].id)
            || self.closing_tabs.contains(&self.tabs[target].id)
        {
            return;
        }
        // The merged tab comes after the left neighbour and before the right one.
        let moved_first = side == Side::Right;
        let moved = &self.tabs[source];
        let host = &self.tabs[target];
        let (moved_panes, host_panes) = (moved.layout.pane_count(), host.layout.pane_count());
        let mut layout = host.layout.clone();
        let ratio = if moved_first {
            merge_ratio(moved_panes, host_panes)
        } else {
            merge_ratio(host_panes, moved_panes)
        };
        if let Err(error) = layout.join(moved.layout.clone(), Axis::Horizontal, ratio, moved_first)
        {
            self.error = Some(tr("error.move_pane", &[("error", &format!("{error:#}"))]));
            cx.notify();
            return;
        }
        let moved = self.tabs.remove(source);
        self.tabs[if target > source { target - 1 } else { target }].absorb(moved, layout);
        self.active = active_index_after_merging_tab(source, target);
        self.rename_tab = None;
        self.rename_pane = None;
        self.mode = CommandMode::Normal;
        self.tab_scroll.scroll_to_item(self.active);
        self.focus_active(window, cx);
        cx.notify();
    }
    fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index < self.tabs.len() {
            self.active = index;
            self.tab_scroll.scroll_to_item(index);
            self.settings = false;
            self.focus_active(window, cx);
            cx.notify();
        }
    }
    fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.starting {
            return;
        }
        self.starting = true;
        self.error = None;
        cx.notify();
        let prefs = self.preferences.clone();
        let task = cx.background_spawn(async move { prepare_session(&prefs) });
        cx.spawn_in(window, async move |root, cx| {
            let prepared = task.await;
            let _ = root.update_in(cx, |root, window, cx| {
                root.starting = false;
                match prepared.and_then(|p| {
                    create_view(p, root.preferences.clone(), &root.completions, window, cx)
                }) {
                    Ok(view) => {
                        let id = root.next_id;
                        root.next_id += 1;
                        Self::observe_pane(&view, PaneId(id), window, cx);
                        let number = root.next_tab_number;
                        root.next_tab_number += 1;
                        let at = if root.preferences.general.new_tab_after_current {
                            (root.active + 1).min(root.tabs.len())
                        } else {
                            root.tabs.len()
                        };
                        root.tabs.insert(at, Tab::new(id, number, view));
                        root.select_tab(at, window, cx);
                    }
                    Err(e) => {
                        root.error = Some(tr("error.open_tab", &[("error", &format!("{e:#}"))]))
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn finish_close_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.closing_tabs.remove(&id);
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        if index == self.active {
            self.rename_tab = None;
            self.rename_pane = None;
        }
        self.tabs.remove(index);
        let Some(active) = active_index_after_removing_tab(self.active, index, self.tabs.len())
        else {
            window.remove_window();
            return;
        };
        self.active = active;
        self.tab_scroll.scroll_to_item(active);
        self.settings = false;
        self.focus_active(window, cx);
        cx.notify();
    }
    fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let id = tab.id;
        if !self.closing_tabs.insert(id) {
            return;
        }
        let pane_ids: std::collections::HashSet<_> = tab.panes.keys().copied().collect();
        let processes: Vec<_> = tab
            .panes
            .values()
            .map(|view| view.read(cx).session.process_id())
            .collect();
        let check =
            cx.background_spawn(async move { mokkaterm_pty::activity::tab_activity(&processes) });
        cx.spawn_in(window, async move |root, cx| {
            let activity = check.await;
            let _ = root.update_in(cx, |root, window, cx| {
                let Some(index) = root.tabs.iter().position(|tab| tab.id == id) else {
                    root.closing_tabs.remove(&id);
                    return;
                };
                if root.tabs[index]
                    .panes
                    .keys()
                    .copied()
                    .collect::<std::collections::HashSet<_>>()
                    != pane_ids
                {
                    root.closing_tabs.remove(&id);
                    root.close_tab(index, window, cx);
                    return;
                }
                if !root
                    .preferences
                    .general
                    .confirms_close(running_state(activity))
                {
                    root.finish_close_tab(id, window, cx);
                    return;
                }
                let detail = match activity {
                    mokkaterm_pty::activity::Activity::Busy => t("dialog.close_tab.busy"),
                    mokkaterm_pty::activity::Activity::Idle => t("dialog.close_tab.idle"),
                    mokkaterm_pty::activity::Activity::Unknown => t("dialog.close_tab.unknown"),
                };
                let answer = window.prompt(
                    gpui::PromptLevel::Warning,
                    t("dialog.close_tab.title"),
                    Some(detail),
                    &[t("dialog.close"), t("dialog.cancel")],
                    cx,
                );
                cx.spawn_in(window, async move |root, cx| {
                    let confirmed = matches!(answer.await, Ok(0));
                    let _ = root.update_in(cx, |root, window, cx| {
                        if confirmed {
                            root.finish_close_tab(id, window, cx);
                        } else {
                            root.closing_tabs.remove(&id);
                        }
                    });
                })
                .detach();
            });
        })
        .detach();
    }
    /// Quit the application, asking first when a terminal is running something.
    /// Returns `true` when nothing needs to be asked and the caller may go on.
    fn request_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.preferences.general.confirm_quit_running || self.tabs.is_empty() {
            return true;
        }
        if self.quitting {
            return false;
        }
        self.quitting = true;
        let processes: Vec<_> = self
            .tabs
            .iter()
            .flat_map(|tab| tab.panes.values())
            .map(|view| view.read(cx).session.process_id())
            .collect();
        let check =
            cx.background_spawn(async move { mokkaterm_pty::activity::tab_activity(&processes) });
        cx.spawn_in(window, async move |root, cx| {
            let activity = check.await;
            let _ = root.update_in(cx, |root, window, cx| {
                if !root
                    .preferences
                    .general
                    .confirms_quit(running_state(activity))
                {
                    cx.quit();
                    return;
                }
                let detail = if activity == mokkaterm_pty::activity::Activity::Busy {
                    t("dialog.quit.busy")
                } else {
                    t("dialog.quit.unknown")
                };
                let answer = window.prompt(
                    gpui::PromptLevel::Warning,
                    t("dialog.quit.title"),
                    Some(detail),
                    &[t("dialog.quit"), t("dialog.cancel")],
                    cx,
                );
                cx.spawn_in(window, async move |root, cx| {
                    let confirmed = matches!(answer.await, Ok(0));
                    let _ = root.update_in(cx, |root, _, cx| {
                        if confirmed {
                            cx.quit();
                        } else {
                            root.quitting = false;
                        }
                    });
                })
                .detach();
            });
        })
        .detach();
        false
    }
    fn toggle_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings = !self.settings;
        self.opacity_drag = None;
        self.opacity_focused = false;
        self.reset_settings_ui();
        if self.settings {
            self.sync_component_theme(window, cx);
        }
        self.mode = CommandMode::Normal;
        self.focus_active(window, cx);
        cx.notify();
    }
    fn change_font_size(&mut self, delta: f32, window: &mut Window, cx: &mut Context<Self>) {
        let size = stepped_font_size(self.preferences.appearance.font_size, delta);
        if (size - self.preferences.appearance.font_size).abs() < f32::EPSILON {
            return;
        }
        self.preferences.appearance.font_size = size;
        for tab in &self.tabs {
            for view in tab.panes.values() {
                view.update(cx, |view, cx| view.set_font_size(size, cx));
            }
        }
        self.save_preferences(window, cx);
    }
    fn set_opacity(&mut self, opacity: f32, window: &mut Window, cx: &mut Context<Self>) {
        let opacity = (opacity.clamp(0.5, 1.0) * 100.).round() / 100.;
        if (self.preferences.appearance.background_opacity - opacity).abs() < 0.0001 {
            return;
        }
        self.preferences.appearance.background_opacity = opacity;
        for tab in &self.tabs {
            for view in tab.panes.values() {
                view.update(cx, |view, cx| {
                    view.preferences.appearance.background_opacity = opacity;
                    cx.notify();
                });
            }
        }
        self.save_preferences(window, cx);
    }
    fn opacity_from_pointer(
        &mut self,
        x: gpui::Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(bounds) = self.opacity_drag {
            let width = f32::from(bounds.size.width);
            if width > 0. {
                let fraction = (f32::from(x - bounds.origin.x) / width).clamp(0., 1.);
                self.set_opacity(0.5 + fraction * 0.5, window, cx);
            }
        }
    }
    fn save_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.error = None;
        let generation = self
            .save_generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        let latest = self.save_generation.clone();
        let lock = self.save_lock.clone();
        let prefs = self.preferences.clone();
        let path = self.path.clone();
        let save = cx.background_spawn(async move {
            let _guard = lock
                .lock()
                .map_err(|_| anyhow::anyhow!("settings lock poisoned"))?;
            if latest.load(std::sync::atomic::Ordering::SeqCst) == generation {
                prefs.save(&path)?;
            }
            Ok::<(), anyhow::Error>(())
        });
        cx.spawn_in(window, async move |root, cx| {
            if let Err(e) = save.await {
                let _ = root.update_in(cx, |root, _, cx| {
                    root.error = Some(tr("error.save_settings", &[("error", &format!("{e:#}"))]));
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }
    fn close_paste_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paste_dialog = None;
        self.focus_active(window, cx);
        cx.notify();
    }

    fn confirm_paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self.paste_dialog.as_ref() else {
            return;
        };
        let source = dialog.source.clone();
        let text = dialog.editor.read(cx).value().to_string();
        // The original session may have ended while the dialog was open.
        if !self
            .tabs
            .iter()
            .any(|tab| tab.panes.values().any(|view| view == &source))
        {
            self.close_paste_dialog(window, cx);
            return;
        }
        let bracketed = source
            .read(cx)
            .terminal
            .term()
            .mode()
            .contains(TermMode::BRACKETED_PASTE);
        if let Some(bytes) = paste_bytes(&text, bracketed) {
            source.update(cx, |view, cx| {
                if view.preferences.general.scroll_on_input {
                    view.terminal.scroll_to_bottom();
                }
                view.write(bytes);
                cx.notify();
            });
            self.close_paste_dialog(window, cx);
        } else if let Some(dialog) = &mut self.paste_dialog {
            dialog.error = Some(if text.len() > 65_536 {
                t("paste.error.too_long").into()
            } else {
                t("paste.error.multiline").into()
            });
            cx.notify();
        }
    }

    fn status_action(&mut self, action: StatusAction, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            StatusAction::Mode(mode) => self.enter_mode(mode, window, cx),
            StatusAction::Key(key) => self.on_key(
                &KeyDownEvent {
                    keystroke: gpui::Keystroke {
                        key: key.into(),
                        ..Default::default()
                    },
                    is_held: false,
                },
                window,
                cx,
            ),
        }
    }
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.paste_dialog.is_some() {
            return;
        }
        if self.settings && self.capture_shortcut(event, window, cx) {
            cx.stop_propagation();
            return;
        }
        if let Some((pane, name)) = &mut self.rename_pane {
            match event.keystroke.key.as_str() {
                "escape" => {
                    self.rename_pane = None;
                    self.focus_active(window, cx);
                }
                "enter" => {
                    let (pane, name) = (*pane, name.trim().to_owned());
                    if !name.is_empty()
                        && let Some(tab) = self
                            .tabs
                            .iter_mut()
                            .find(|tab| tab.panes.contains_key(&pane))
                    {
                        tab.pane_names.insert(pane, name);
                    }
                    self.rename_pane = None;
                    self.focus_active(window, cx);
                }
                "backspace" => {
                    name.pop();
                }
                _ if !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.alt =>
                {
                    let typed = with_capslock(&event.keystroke, window.capslock().on);
                    let text = typed
                        .key_char
                        .as_deref()
                        .or_else(|| (typed.key.chars().count() == 1).then_some(typed.key.as_str()));
                    if let Some(text) = text
                        && !text.chars().any(char::is_control)
                        && name.len() + text.len() <= 128
                    {
                        name.push_str(text);
                    }
                }
                _ => {}
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if let Some(name) = &mut self.rename_tab {
            match event.keystroke.key.as_str() {
                "escape" => {
                    self.rename_tab = None;
                    self.focus_active(window, cx);
                }
                "enter" => {
                    let name = name.trim().to_owned();
                    if !name.is_empty()
                        && let Some(tab) = self.tabs.get_mut(self.active)
                    {
                        tab.name = name;
                    }
                    self.rename_tab = None;
                    self.focus_active(window, cx);
                }
                "backspace" => {
                    name.pop();
                }
                _ if !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.platform
                    && !event.keystroke.modifiers.alt =>
                {
                    let typed = with_capslock(&event.keystroke, window.capslock().on);
                    let text = typed
                        .key_char
                        .as_deref()
                        .or_else(|| (typed.key.chars().count() == 1).then_some(typed.key.as_str()));
                    if let Some(text) = text
                        && !text.chars().any(char::is_control)
                        && name.len() + text.len() <= 128
                    {
                        name.push_str(text);
                    }
                }
                _ => {}
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if !self.settings {
            let selected_mode = match self.bindings.lookup(&event.keystroke) {
                Some(GlobalShortcut::ModeTab) => Some(CommandMode::Tab),
                Some(GlobalShortcut::ModePane) => Some(CommandMode::Pane),
                Some(GlobalShortcut::ModeResize) => Some(CommandMode::Resize),
                _ => None,
            };
            if let Some(mode) = selected_mode {
                self.enter_mode(mode, window, cx);
                cx.stop_propagation();
                return;
            }
            if self.mode != CommandMode::Normal {
                if let Some(action) = take_mode_action(&mut self.mode, &event.keystroke) {
                    self.focus_active(window, cx);
                    self.run_mode_action(action, window, cx);
                }
                cx.stop_propagation();
                return;
            }
        }
        if self.settings && event.keystroke.key == "escape" {
            if self.ui.theme_editor.is_some() {
                self.close_theme_editor(window, cx);
            } else {
                self.toggle_settings(window, cx);
            }
            cx.stop_propagation();
            return;
        }
        if self.settings
            && self.settings_page == SettingsPage::Appearance
            && self.ui.theme_editor.is_none()
            && self.opacity_focused
            && self.focus.is_focused(window)
            && !event.keystroke.modifiers.modified()
        {
            let opacity = self.preferences.appearance.background_opacity;
            let value = match event.keystroke.key.as_str() {
                "left" | "down" => Some(opacity - 0.01),
                "right" | "up" => Some(opacity + 0.01),
                "home" => Some(0.5),
                "end" => Some(1.0),
                _ => None,
            };
            if let Some(value) = value {
                self.set_opacity(value, window, cx);
                cx.stop_propagation();
                return;
            }
        }
        let Some(shortcut) = self.bindings.lookup(&event.keystroke) else {
            return;
        };
        if self.settings
            && matches!(
                shortcut,
                GlobalShortcut::SplitHorizontal
                    | GlobalShortcut::SplitVertical
                    | GlobalShortcut::ClosePane
                    | GlobalShortcut::NextPane
                    | GlobalShortcut::PreviousPane
                    | GlobalShortcut::MovePaneNext
                    | GlobalShortcut::MovePanePrevious
                    | GlobalShortcut::GrowPane
                    | GlobalShortcut::ShrinkPane
                    | GlobalShortcut::TogglePaneMaximize
                    | GlobalShortcut::PaneToNewTab
            )
        {
            cx.stop_propagation();
            return;
        }
        match shortcut {
            GlobalShortcut::NewTab => self.new_tab(window, cx),
            GlobalShortcut::CloseTab => self.close_tab(self.active, window, cx),
            GlobalShortcut::Settings => self.toggle_settings(window, cx),
            GlobalShortcut::SplitHorizontal => self.split_pane(Axis::Horizontal, window, cx),
            GlobalShortcut::SplitVertical => self.split_pane(Axis::Vertical, window, cx),
            GlobalShortcut::ClosePane => self.close_pane(window, cx),
            GlobalShortcut::NextPane => self.cycle_pane(false, false, window, cx),
            GlobalShortcut::PreviousPane => self.cycle_pane(true, false, window, cx),
            GlobalShortcut::MovePaneNext => self.cycle_pane(false, true, window, cx),
            GlobalShortcut::MovePanePrevious => self.cycle_pane(true, true, window, cx),
            GlobalShortcut::FontIncrease => self.change_font_size(FONT_STEP, window, cx),
            GlobalShortcut::FontDecrease => self.change_font_size(-FONT_STEP, window, cx),
            GlobalShortcut::GrowPane => self.resize_pane(0.05, window, cx),
            GlobalShortcut::ShrinkPane => self.resize_pane(-0.05, window, cx),
            GlobalShortcut::TogglePaneMaximize => {
                if let Some(tab) = self.tabs.get_mut(self.active)
                    && tab.panes.len() > 1
                {
                    tab.maximized = !tab.maximized;
                    self.focus_active(window, cx);
                    cx.notify();
                }
            }
            GlobalShortcut::PaneToNewTab => self.pane_to_new_tab(window, cx),
            GlobalShortcut::RenameTab if !self.settings => {
                if let Some(tab) = self.tabs.get(self.active) {
                    self.rename_tab = Some(tab.name.clone());
                    self.focus.focus(window);
                    cx.notify();
                }
            }
            GlobalShortcut::MoveTabLeft if !self.settings => self.move_tab(Side::Left, window, cx),
            GlobalShortcut::MoveTabRight if !self.settings => {
                self.move_tab(Side::Right, window, cx)
            }
            GlobalShortcut::TabToPaneLeft if !self.settings => {
                self.tab_into_neighbor(Side::Left, window, cx)
            }
            GlobalShortcut::TabToPaneRight if !self.settings => {
                self.tab_into_neighbor(Side::Right, window, cx)
            }
            GlobalShortcut::RenameTab
            | GlobalShortcut::MoveTabLeft
            | GlobalShortcut::MoveTabRight
            | GlobalShortcut::TabToPaneLeft
            | GlobalShortcut::TabToPaneRight
            | GlobalShortcut::ModeTab
            | GlobalShortcut::ModePane
            | GlobalShortcut::ModeResize => {}
            GlobalShortcut::NextTab if !self.tabs.is_empty() => {
                self.select_tab((self.active + 1) % self.tabs.len(), window, cx)
            }
            GlobalShortcut::PreviousTab if !self.tabs.is_empty() => self.select_tab(
                (self.active + self.tabs.len() - 1) % self.tabs.len(),
                window,
                cx,
            ),
            GlobalShortcut::NextTab | GlobalShortcut::PreviousTab => {}
        }
        cx.stop_propagation();
    }
}
impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = resolved_theme(self.preferences.appearance.theme, window.appearance());
        let chrome = terminal_palette(theme, &self.preferences).chrome();
        let Chrome {
            bg,
            bar,
            text,
            muted,
            selected,
            accent,
            border,
        } = chrome;
        let mut tabs = div()
            .id("tab-scroll")
            .flex()
            .items_center()
            .h_full()
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .track_scroll(&self.tab_scroll);
        let reduce_motion = !self.busy_tabs.is_empty() && reduce_motion();
        for (index, tab) in self.tabs.iter().enumerate() {
            let selected_tab = !self.settings && index == self.active;
            let busy = self.busy_tabs.get(&tab.id).copied();
            tabs = tabs.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .h_full()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_1()
                            .child(
                                div()
                                    .id(("tab", tab.id))
                                    .px_3()
                                    .cursor_pointer()
                                    .max_w(px(180.))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_size(px(12.))
                                    .text_color(rgb(if selected_tab { text } else { muted }))
                                    .when_some(busy, |label, started| {
                                        label.child(busy_mark(
                                            tab.id,
                                            started,
                                            accent,
                                            reduce_motion,
                                        ))
                                    })
                                    .child(if index == self.active {
                                        self.rename_tab.clone().unwrap_or_else(|| tab.name.clone())
                                    } else {
                                        tab.name.clone()
                                    })
                                    .on_click(cx.listener(move |root, _, window, cx| {
                                        root.select_tab(index, window, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .id(("close-tab", tab.id))
                                    .px_2()
                                    .cursor_pointer()
                                    .text_size(px(14.))
                                    .text_color(rgb(muted))
                                    .child("×")
                                    .on_click(cx.listener(move |root, _, window, cx| {
                                        root.close_tab(index, window, cx)
                                    })),
                            ),
                    )
                    .child(div().h(px(2.)).w_full().bg(rgb(if selected_tab {
                        accent
                    } else {
                        bar
                    }))),
            );
        }
        let header = div()
            .h(px(TAB_BAR_HEIGHT))
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .bg(rgb(bar))
            .when(
                cfg!(target_os = "macos") && !window.is_fullscreen(),
                |header| header.child(div().w(px(78.)).h_full().flex_none()),
            )
            .child(tabs)
            .when(
                cfg!(target_os = "macos") && !window.is_fullscreen(),
                |header| {
                    header.child(
                        div()
                            .id("window-drag")
                            .w(px(64.))
                            .h_full()
                            .flex_none()
                            .on_mouse_down(MouseButton::Left, |_, _, _| drag_native_window()),
                    )
                },
            )
            .child(
                div()
                    .id("new-tab")
                    .flex_none()
                    .px_3()
                    .h_full()
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .gap_1()
                    .text_color(rgb(muted))
                    .child(
                        div()
                            .text_size(px(11.))
                            .child(self.bindings.label(GlobalShortcut::NewTab)),
                    )
                    .child(
                        div()
                            .text_size(px(17.))
                            .child(if self.starting { "…" } else { "+" }),
                    )
                    .on_click(cx.listener(|root, _, window, cx| root.new_tab(window, cx))),
            );
        let mut root = div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .when(self.settings, |root| root.bg(rgb(bg)))
            .text_color(rgb(text))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_action(cx.listener(|root, _: &Quit, window, cx| {
                if root.request_quit(window, cx) {
                    cx.quit();
                }
            }))
            .on_mouse_move(cx.listener(|root, event: &MouseMoveEvent, window, cx| {
                if root.opacity_drag.is_some() && event.pressed_button == Some(MouseButton::Left) {
                    root.opacity_from_pointer(event.position.x, window, cx);
                }
                if event.pressed_button == Some(MouseButton::Left) {
                    root.color_from_pointer(event.position.x, window, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|root, _, _, _| root.end_drag()),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|root, _, _, _| root.end_drag()),
            )
            .when(
                tab_bar_visible(
                    self.tabs.len(),
                    cfg!(target_os = "macos"),
                    window.is_fullscreen(),
                ),
                |root| root.child(header),
            );
        if self.settings {
            root = root.child(self.render_settings(chrome, window, cx));
        } else if let Some(tab) = self.tabs.get(self.active) {
            let mut region = div().relative().flex_1().w_full().overflow_hidden();
            let header_height = tab_bar_height(self.tabs.len(), window.is_fullscreen());
            for (id, bounds) in tab.placements(window, header_height) {
                if let Some(view) = tab.panes.get(&id) {
                    region = region.child(
                        div()
                            .id(("pane", id.0))
                            .absolute()
                            .left(px(bounds.x))
                            .top(px(bounds.y - header_height))
                            .w(px(bounds.width))
                            .h(px(bounds.height))
                            .flex()
                            .flex_col()
                            .overflow_hidden()
                            .border_1()
                            .border_color(rgb(if tab.focused == id && tab.panes.len() > 1 {
                                accent
                            } else {
                                border
                            }))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |root, _, window, cx| {
                                    root.focus_pane(id, window, cx)
                                }),
                            )
                            .when(tab.panes.len() > 1, |pane| {
                                let name = self
                                    .rename_pane
                                    .as_ref()
                                    .filter(|(pane_id, _)| *pane_id == id)
                                    .map(|(_, name)| name.clone())
                                    .unwrap_or_else(|| tab.pane_label(id));
                                pane.child(
                                    div()
                                        .h(px(PANE_TITLE_HEIGHT))
                                        .flex_none()
                                        .px_3()
                                        .text_size(px(12.))
                                        .text_color(rgb(if tab.focused == id {
                                            accent
                                        } else {
                                            muted
                                        }))
                                        .bg(rgb(bar))
                                        .child(name),
                                )
                            })
                            .child(view.clone()),
                    );
                }
            }
            root = root.child(region);
            if let Some(error) = &self.error {
                root = root.child(div().text_color(rgb(0xd7786c)).child(error.clone()));
            }
        }
        let mut status = div()
            .id("status-commands")
            .h(px(STATUS_BAR_HEIGHT))
            .flex_none()
            .px_3()
            .w_full()
            .flex()
            .items_center()
            .gap_1()
            .overflow_x_scroll()
            .bg(rgb(bar))
            .text_size(px(11.));
        let mode_labels = [
            self.bindings.label(GlobalShortcut::ModeTab),
            self.bindings.label(GlobalShortcut::ModePane),
            self.bindings.label(GlobalShortcut::ModeResize),
        ];
        let mut controls: Vec<(&str, &str, Option<StatusAction>)> = Vec::new();
        if self.settings {
            controls.push(("Esc", t("status.back"), Some(StatusAction::Key("escape"))));
        } else if self.rename_tab.is_some() || self.rename_pane.is_some() {
            status = status.child(div().flex_none().text_color(rgb(accent)).child(
                if self.rename_pane.is_some() {
                    t("status.rename_pane")
                } else {
                    t("status.rename_tab")
                },
            ));
            let name = self
                .rename_pane
                .as_ref()
                .filter(|_| {
                    self.tabs
                        .get(self.active)
                        .is_some_and(|tab| tab.panes.len() == 1)
                })
                .map(|(_, name)| name.clone())
                .or_else(|| {
                    self.rename_tab
                        .as_ref()
                        .filter(|_| self.tabs.len() == 1)
                        .cloned()
                });
            if let Some(name) = name {
                status = status.child(
                    div()
                        .flex_none()
                        .max_w(px(220.))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_color(rgb(text))
                        .child(name),
                );
            }
            controls.extend([
                (
                    "Enter",
                    t("status.confirm"),
                    Some(StatusAction::Key("enter")),
                ),
                ("Esc", t("status.cancel"), Some(StatusAction::Key("escape"))),
            ]);
        } else {
            use StatusAction::{Key, Mode};
            match self.mode {
                CommandMode::Normal => {
                    controls.extend([
                        (
                            mode_labels[0].as_str(),
                            t("status.tab"),
                            Some(Mode(CommandMode::Tab)),
                        ),
                        (
                            mode_labels[1].as_str(),
                            t("status.panes"),
                            Some(Mode(CommandMode::Pane)),
                        ),
                        (
                            mode_labels[2].as_str(),
                            t("status.resize"),
                            Some(Mode(CommandMode::Resize)),
                        ),
                    ]);
                }
                CommandMode::Tab => controls.extend([
                    ("", t("status.mode.tab"), None),
                    ("n", t("status.new"), Some(Key("n"))),
                    ("", t("status.switch"), None),
                    ("←", "", Some(Key("left"))),
                    ("→", "", Some(Key("right"))),
                    ("", t("status.move_tab"), None),
                    ("h←", "", Some(Key("h"))),
                    ("l→", "", Some(Key("l"))),
                    ("", t("status.tab_to_pane"), None),
                    ("j←", "", Some(Key("j"))),
                    ("k→", "", Some(Key("k"))),
                    ("x", t("status.close"), Some(Key("x"))),
                    ("r", t("status.rename"), Some(Key("r"))),
                    ("Esc / Enter", t("status.exit"), Some(Key("escape"))),
                ]),
                CommandMode::Pane => controls.extend([
                    ("", t("status.mode.pane"), None),
                    ("n", t("status.new"), Some(Key("n"))),
                    ("", t("status.move"), None),
                    ("←", "", Some(Key("left"))),
                    ("↑", "", Some(Key("up"))),
                    ("↓", "", Some(Key("down"))),
                    ("→", "", Some(Key("right"))),
                    ("", t("status.focus"), None),
                    ("h←", "", Some(Key("h"))),
                    ("j↓", "", Some(Key("j"))),
                    ("k↑", "", Some(Key("k"))),
                    ("l→", "", Some(Key("l"))),
                    ("x", t("status.close"), Some(Key("x"))),
                    ("c", t("status.rename"), Some(Key("c"))),
                    ("t", t("status.to_tab"), Some(Key("t"))),
                    ("Esc / Enter", t("status.exit"), Some(Key("escape"))),
                ]),
                CommandMode::Resize => controls.extend([
                    ("", t("status.mode.resize"), None),
                    ("", t("status.grow"), None),
                    ("←", "", Some(Key("left"))),
                    ("↑", "", Some(Key("up"))),
                    ("↓", "", Some(Key("down"))),
                    ("→", "", Some(Key("right"))),
                    ("", t("status.shrink"), None),
                    ("h←", "", Some(Key("h"))),
                    ("j↓", "", Some(Key("j"))),
                    ("k↑", "", Some(Key("k"))),
                    ("l→", "", Some(Key("l"))),
                    ("", t("status.font"), None),
                    ("+", "", Some(Key("+"))),
                    ("-", "", Some(Key("-"))),
                    ("Esc / Enter", t("status.exit"), Some(Key("escape"))),
                ]),
            }
        }
        for (index, (key, label, action)) in controls.into_iter().enumerate() {
            if let Some(action) = action {
                status = status.child(
                    div()
                        .id(("status-action", index))
                        .h_full()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap_1()
                        .px_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .child(div().text_color(rgb(accent)).child(key.to_owned()))
                        .when(!label.is_empty(), |item| {
                            item.child(div().text_color(rgb(text)).child(label.to_owned()))
                        })
                        .on_click(cx.listener(move |root, _, window, cx| {
                            root.status_action(action, window, cx)
                        })),
                );
            } else {
                status = status.child(
                    div()
                        .flex_none()
                        .px_1()
                        .text_color(rgb(muted))
                        .child(label.to_owned()),
                );
            }
        }
        root = root.child(
            div()
                .h(px(STATUS_BAR_HEIGHT))
                .flex_none()
                .w_full()
                .flex()
                .items_center()
                .bg(rgb(bar))
                .child(status.flex_1().min_w_0())
                .when_some(self.updates.available.clone(), |bar, (version, _)| {
                    let ready = self.updates.ready().is_some();
                    bar.child(
                        div()
                            .id("update-available")
                            .flex_none()
                            .px_2()
                            .h_full()
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .text_size(px(11.))
                            .text_color(rgb(accent))
                            .child(tr(
                                if ready {
                                    "status.update_ready"
                                } else {
                                    "status.update"
                                },
                                &[("version", &version)],
                            ))
                            .on_click(cx.listener(|root, _, window, cx| {
                                root.open_update_notice(window, cx)
                            })),
                    )
                })
                .child(
                    div()
                        .id("settings")
                        .flex_none()
                        .px_3()
                        .h_full()
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .gap_1()
                        .text_color(rgb(if self.settings { accent } else { muted }))
                        .child(
                            div()
                                .text_size(px(11.))
                                .child(self.bindings.label(GlobalShortcut::Settings)),
                        )
                        .child(div().text_size(px(17.)).child("⚙"))
                        .on_click(
                            cx.listener(|root, _, window, cx| root.toggle_settings(window, cx)),
                        ),
                ),
        );
        if let Some(dialog) = &self.paste_dialog {
            let source = dialog.source.read(cx);
            let palette = terminal_palette(source.system_theme, &source.preferences);
            let modal = div()
                .id("paste-overlay")
                .key_context("MokkaPaste")
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .on_action(
                    cx.listener(|root, _: &Confirm, window, cx| root.confirm_paste(window, cx)),
                )
                .on_action(
                    cx.listener(|root, _: &gpui_component::input::Escape, window, cx| {
                        root.close_paste_dialog(window, cx)
                    }),
                )
                .bg(gpui::rgba(0x00000099))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .id("paste-dialog")
                        .w(px(640.))
                        .max_w(gpui::relative(0.9))
                        .max_h(gpui::relative(0.85))
                        .flex()
                        .flex_col()
                        .gap_3()
                        .p_5()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(border))
                        .bg(rgb(bar))
                        .text_color(rgb(text))
                        .child(div().text_size(px(18.)).child(t("paste.title")))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(muted))
                                .child(t("paste.help")),
                        )
                        .child(
                            div()
                                .w_full()
                                .max_h(gpui::relative(0.55))
                                .bg(rgb(palette.background))
                                .border_1()
                                .border_color(rgb(border))
                                .child(
                                    gpui_component::input::Input::new(&dialog.editor)
                                        .appearance(false)
                                        .h(px(220.)),
                                ),
                        )
                        .when_some(dialog.error.clone(), |d, error| {
                            d.child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(0xd7786c))
                                    .child(error),
                            )
                        })
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .gap_3()
                                .child(div().text_size(px(11.)).text_color(rgb(muted)).child(
                                    if cfg!(target_os = "macos") {
                                        t("paste.hint.mac")
                                    } else {
                                        t("paste.hint.other")
                                    },
                                ))
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .child(
                                            div()
                                                .id("paste-cancel")
                                                .px_4()
                                                .py_2()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgb(selected))
                                                .child(t("paste.cancel"))
                                                .on_click(cx.listener(|root, _, window, cx| {
                                                    root.close_paste_dialog(window, cx)
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("paste-confirm")
                                                .px_4()
                                                .py_2()
                                                .rounded_md()
                                                .cursor_pointer()
                                                .bg(rgb(accent))
                                                .text_color(rgb(bg))
                                                .child(t("paste.confirm"))
                                                .on_click(cx.listener(|root, _, window, cx| {
                                                    root.confirm_paste(window, cx)
                                                })),
                                        ),
                                ),
                        ),
                );
            root = root.child(modal);
        }
        root
    }
}
fn main() -> anyhow::Result<()> {
    let path = mokkaterm_config::default_path()?;
    let preferences = Preferences::load(&path)?;
    mokkaterm_i18n::set_locale(
        mokkaterm_i18n::Locale::from_code(&preferences.appearance.language).unwrap_or_default(),
    );
    let prepared = prepare_session(&preferences)?;
    let completions: Completions = Default::default();
    let completions_for_app = completions.clone();
    let mut prepared = Some(prepared);
    Application::new().run(move |cx: &mut App| {
        gpui_component::init(cx);
        // The component root paints its theme background behind all content.
        // Keep it transparent so terminal background opacity still works.
        gpui_component::Theme::global_mut(cx).colors.background = gpui::transparent_black();
        // The component root binds Tab to focus navigation; terminal sessions need it as input.
        cx.bind_keys([
            gpui::KeyBinding::new("tab", gpui::NoAction, Some("MokkaTerminal")),
            gpui::KeyBinding::new("shift-tab", gpui::NoAction, Some("MokkaTerminal")),
            gpui::KeyBinding::new(
                if cfg!(target_os = "macos") {
                    "cmd-enter"
                } else {
                    "ctrl-enter"
                },
                Confirm,
                Some("MokkaPaste > Input"),
            ),
        ]);
        // A native menu bar is required for macOS to reveal the menu bar (clock and
        // status icons) when the pointer reaches the top edge in full screen.
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![gpui::Menu {
            name: "MokkaTerm".into(),
            items: vec![gpui::MenuItem::action(t("menu.quit"), Quit)],
        }]);
        if cfg!(target_os = "macos") {
            cx.bind_keys([gpui::KeyBinding::new("cmd-q", Quit, None)]);
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        if let Some(prepared) = prepared.take()
            && let Err(error) = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_background: gpui::WindowBackgroundAppearance::Transparent,
                    titlebar: Some(gpui::TitlebarOptions {
                        appears_transparent: cfg!(target_os = "macos"),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let view = create_view(
                        prepared,
                        preferences.clone(),
                        &completions_for_app,
                        window,
                        cx,
                    );
                    let view = cx.new(|cx| {
                        let focus = cx.focus_handle();
                        let (tabs, error) = match view {
                            Ok(view) => {
                                Root::observe_pane(&view, PaneId(1), window, cx);
                                (vec![Tab::new(1, 1, view)], None)
                            }
                            Err(error) => (
                                Vec::new(),
                                Some(tr(
                                    "error.open_session",
                                    &[("error", &format!("{error:#}"))],
                                )),
                            ),
                        };
                        if tabs.is_empty() {
                            focus.focus(window);
                        }
                        cx.observe_window_bounds(window, |root: &mut Root, window, cx| {
                            root.resize_panes(window, cx);
                            cx.notify();
                        })
                        .detach();
                        cx.observe_window_appearance(window, |root: &mut Root, window, cx| {
                            root.sync_component_theme(window, cx);
                            cx.notify();
                        })
                        .detach();
                        let mut root = Root {
                            tabs,
                            active: 0,
                            next_id: 2,
                            next_tab_number: 2,
                            settings: false,
                            settings_page: SettingsPage::General,
                            ui: SettingsState::new(&preferences, window, cx),
                            bindings: std::rc::Rc::new(Bindings::new(&preferences)),
                            paste_dialog: None,
                            opacity_drag: None,
                            opacity_focused: false,
                            rename_tab: None,
                            rename_pane: None,
                            tab_scroll: gpui::ScrollHandle::new(),
                            closing_tabs: Default::default(),
                            closing_panes: Default::default(),
                            quitting: false,
                            mode: CommandMode::Normal,
                            starting: false,
                            preferences,
                            path,
                            completions: completions_for_app,
                            focus,
                            error,
                            save_generation: Default::default(),
                            save_lock: Default::default(),
                            updates: updates::UpdateState::new(),
                            busy_tabs: Default::default(),
                            activity_checks: 0,
                        };
                        root.start_update_checks(cx);
                        cx.on_app_quit(|root: &mut Root, _| {
                            root.install_update_on_quit();
                            async {}
                        })
                        .detach();
                        root.start_activity_watch(cx);
                        root.focus_active(window, cx);
                        let this = cx.weak_entity();
                        window.on_window_should_close(cx, move |window, cx| {
                            this.update(cx, |root, cx| root.request_quit(window, cx))
                                .unwrap_or(true)
                        });
                        root
                    });
                    cx.new(|cx| gpui_component::Root::new(view, window, cx))
                },
            )
        {
            eprintln!("window error: {error}");
            cx.quit();
        }
        cx.activate(true);
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut receivers = completions
        .lock()
        .map_err(|_| anyhow::anyhow!("completion lock poisoned"))?;
    for receiver in receivers.drain(..) {
        receiver
            .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .map_err(|error| anyhow::anyhow!("PTY shutdown did not complete: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shortcut for a key press with the default bindings of the current platform.
    fn global_shortcut(k: &gpui::Keystroke) -> Option<GlobalShortcut> {
        Bindings::new(&Preferences::default()).lookup(k)
    }

    #[test]
    fn tab_bar_visibility_tracks_platform_fullscreen_and_tab_count() {
        assert!(tab_bar_visible(1, true, false));
        assert!(!tab_bar_visible(1, true, true));
        assert!(tab_bar_visible(2, true, true));
        assert!(tab_bar_visible(2, true, false));
        assert!(!tab_bar_visible(1, false, false));
        assert!(!tab_bar_visible(1, false, true));
        assert!(tab_bar_visible(2, false, false));
        assert!(tab_bar_visible(2, false, true));
        assert_eq!(tab_bar_height(1, true), 0.);
        assert_eq!(tab_bar_height(2, true), TAB_BAR_HEIGHT);
    }

    #[test]
    fn tab_focus_after_a_session_ends_preserves_remaining_tab() {
        assert_eq!(active_index_after_removing_tab(0, 0, 0), None);
        assert_eq!(active_index_after_removing_tab(2, 0, 2), Some(1));
        assert_eq!(active_index_after_removing_tab(0, 2, 2), Some(0));
        assert_eq!(active_index_after_removing_tab(1, 1, 2), Some(1));
        assert_eq!(active_index_after_removing_tab(2, 2, 2), Some(1));
    }
    #[test]
    fn tab_neighbors_and_merge_bookkeeping() {
        assert_eq!(neighbor_tab(0, 3, Side::Left), None);
        assert_eq!(neighbor_tab(1, 3, Side::Left), Some(0));
        assert_eq!(neighbor_tab(1, 3, Side::Right), Some(2));
        assert_eq!(neighbor_tab(2, 3, Side::Right), None);
        assert_eq!(neighbor_tab(0, 1, Side::Right), None);
        assert_eq!(neighbor_tab(0, 0, Side::Left), None);
        assert_eq!(neighbor_tab(5, 3, Side::Left), None);
        // Merging into the left neighbour: it keeps its index; into the right
        // one: the removed source frees its index for the merged tab.
        assert_eq!(active_index_after_merging_tab(2, 1), 1);
        assert_eq!(active_index_after_merging_tab(1, 2), 1);
        assert_eq!(active_index_after_merging_tab(0, 1), 0);
        assert_eq!(merge_ratio(1, 1), 0.5);
        assert_eq!(merge_ratio(3, 1), 0.75);
        assert_eq!(merge_ratio(1, 30), 0.2);
        assert_eq!(merge_ratio(30, 1), 0.8);
    }
    #[test]
    fn tab_move_keys_repeat_but_merging_leaves_the_menu() {
        let key = |name: &str| gpui::Keystroke {
            key: name.into(),
            ..Default::default()
        };
        let mut mode = CommandMode::Tab;
        assert_eq!(
            take_mode_action(&mut mode, &key("l")),
            Some(ModeAction::MoveTab(Side::Right))
        );
        assert_eq!(mode, CommandMode::Tab);
        assert_eq!(
            take_mode_action(&mut mode, &key("j")),
            Some(ModeAction::TabToPane(Side::Left))
        );
        assert_eq!(mode, CommandMode::Normal);
        // j / k keep their own meaning in the other menus.
        assert_eq!(
            mode_action(CommandMode::Resize, &key("j")),
            Some(ModeAction::Resize(Direction::Down, false))
        );
        assert_eq!(
            mode_action(CommandMode::Pane, &key("k")),
            Some(ModeAction::Focus(Direction::Up))
        );
    }
    #[test]
    fn modal_keybindings_are_isolated_and_directional() {
        let key = |name: &str| gpui::Keystroke {
            key: name.into(),
            ..Default::default()
        };
        for (mode, key_name, expected) in [
            (CommandMode::Tab, "n", ModeAction::NewTab),
            (CommandMode::Tab, "left", ModeAction::PreviousTab),
            (CommandMode::Tab, "right", ModeAction::NextTab),
            (CommandMode::Tab, "x", ModeAction::CloseTab),
            (CommandMode::Tab, "r", ModeAction::RenameTab),
            (CommandMode::Tab, "h", ModeAction::MoveTab(Side::Left)),
            (CommandMode::Tab, "l", ModeAction::MoveTab(Side::Right)),
            (CommandMode::Tab, "j", ModeAction::TabToPane(Side::Left)),
            (CommandMode::Tab, "k", ModeAction::TabToPane(Side::Right)),
            (CommandMode::Pane, "n", ModeAction::NewPane),
            (CommandMode::Pane, "x", ModeAction::ClosePane),
            (CommandMode::Pane, "c", ModeAction::RenamePane),
            (CommandMode::Pane, "t", ModeAction::PaneToTab),
            (CommandMode::Pane, "h", ModeAction::Focus(Direction::Left)),
            (CommandMode::Pane, "j", ModeAction::Focus(Direction::Down)),
            (CommandMode::Pane, "k", ModeAction::Focus(Direction::Up)),
            (CommandMode::Pane, "l", ModeAction::Focus(Direction::Right)),
            (CommandMode::Pane, "up", ModeAction::Move(Direction::Up)),
            (CommandMode::Pane, "down", ModeAction::Move(Direction::Down)),
            (CommandMode::Pane, "left", ModeAction::Move(Direction::Left)),
            (
                CommandMode::Pane,
                "right",
                ModeAction::Move(Direction::Right),
            ),
            (
                CommandMode::Resize,
                "left",
                ModeAction::Resize(Direction::Left, true),
            ),
            (
                CommandMode::Resize,
                "up",
                ModeAction::Resize(Direction::Up, true),
            ),
            (
                CommandMode::Resize,
                "down",
                ModeAction::Resize(Direction::Down, true),
            ),
            (
                CommandMode::Resize,
                "right",
                ModeAction::Resize(Direction::Right, true),
            ),
            (
                CommandMode::Resize,
                "h",
                ModeAction::Resize(Direction::Left, false),
            ),
            (
                CommandMode::Resize,
                "j",
                ModeAction::Resize(Direction::Down, false),
            ),
            (
                CommandMode::Resize,
                "k",
                ModeAction::Resize(Direction::Up, false),
            ),
            (
                CommandMode::Resize,
                "l",
                ModeAction::Resize(Direction::Right, false),
            ),
        ] {
            assert_eq!(
                mode_action(mode, &key(key_name)),
                Some(expected),
                "{mode:?} {key_name}"
            );
        }
        for mode in [CommandMode::Tab, CommandMode::Pane, CommandMode::Resize] {
            assert_eq!(mode_action(mode, &key("escape")), Some(ModeAction::Exit));
            assert_eq!(mode_action(mode, &key("enter")), Some(ModeAction::Exit));
        }
        assert_eq!(
            mode_action(CommandMode::Resize, &key("H")),
            Some(ModeAction::Resize(Direction::Left, false))
        );
        let mut chord = key("t");
        chord.modifiers.alt = true;
        assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::ModeTab));
        chord.key = "p".into();
        assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::ModePane));
        chord.key = "n".into();
        assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::ModeResize));
        assert_eq!(mode_action(CommandMode::Tab, &chord), None);
        chord.modifiers.alt = false;
        chord.modifiers.control = true;
        for (name, expected) in [("t", 20), ("p", 16), ("n", 14)] {
            chord.key = name.into();
            assert_eq!(global_shortcut(&chord), None);
            assert_eq!(key_bytes(&chord, false), Some(vec![expected]));
        }
        let mut mode = CommandMode::Tab;
        assert_eq!(take_mode_action(&mut mode, &key("?")), None);
        assert_eq!(mode, CommandMode::Tab);
        assert_eq!(
            take_mode_action(&mut mode, &key("n")),
            Some(ModeAction::NewTab)
        );
        assert_eq!(mode, CommandMode::Normal);
        assert_eq!(take_mode_action(&mut mode, &key("n")), None);
        for mode_value in [CommandMode::Pane, CommandMode::Resize] {
            let mut mode = mode_value;
            assert!(take_mode_action(&mut mode, &key("left")).is_some());
            assert_eq!(mode, mode_value);
            assert!(take_mode_action(&mut mode, &key("right")).is_some());
            assert_eq!(mode, mode_value);
            assert_eq!(
                take_mode_action(&mut mode, &key("escape")),
                Some(ModeAction::Exit)
            );
            assert_eq!(mode, CommandMode::Normal);
        }
        for mode_value in [CommandMode::Pane, CommandMode::Resize] {
            let mut mode = mode_value;
            for key_name in ["h", "j", "k", "l", "H", "J", "K", "L"] {
                assert!(take_mode_action(&mut mode, &key(key_name)).is_some());
                assert_eq!(mode, mode_value, "{mode_value:?} {key_name}");
            }
            assert_eq!(
                take_mode_action(&mut mode, &key("escape")),
                Some(ModeAction::Exit)
            );
            assert_eq!(mode, CommandMode::Normal);
        }
        // Arrows in tab mode switch tabs without leaving the menu until Escape.
        let mut tab = CommandMode::Tab;
        assert_eq!(
            take_mode_action(&mut tab, &key("left")),
            Some(ModeAction::PreviousTab)
        );
        assert_eq!(tab, CommandMode::Tab);
        assert_eq!(
            take_mode_action(&mut tab, &key("right")),
            Some(ModeAction::NextTab)
        );
        assert_eq!(tab, CommandMode::Tab);
        assert_eq!(
            take_mode_action(&mut tab, &key("escape")),
            Some(ModeAction::Exit)
        );
        assert_eq!(tab, CommandMode::Normal);
    }
    #[test]
    fn font_zoom_shortcuts_and_resize_menu_keys() {
        let key = |name: &str| gpui::Keystroke {
            key: name.into(),
            ..Default::default()
        };
        let mut chord = gpui::Keystroke {
            key: "=".into(),
            ..Default::default()
        };
        if cfg!(target_os = "macos") {
            chord.modifiers.platform = true;
        } else {
            chord.modifiers.control = true;
            chord.modifiers.shift = true;
        }
        for name in ["=", "+"] {
            chord.key = name.into();
            assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::FontIncrease));
        }
        for name in ["-", "_"] {
            chord.key = name.into();
            assert_eq!(global_shortcut(&chord), Some(GlobalShortcut::FontDecrease));
        }
        // Plain keys stay terminal input.
        assert_eq!(global_shortcut(&key("-")), None);
        assert_eq!(global_shortcut(&key("=")), None);

        // In the resize menu + and - zoom and keep the menu open until Esc / Enter.
        let mut mode = CommandMode::Resize;
        for (name, expected) in [
            ("+", ModeAction::FontIncrease),
            ("=", ModeAction::FontIncrease),
            ("-", ModeAction::FontDecrease),
        ] {
            assert_eq!(take_mode_action(&mut mode, &key(name)), Some(expected));
            assert_eq!(mode, CommandMode::Resize);
        }
        assert_eq!(
            take_mode_action(&mut mode, &key("enter")),
            Some(ModeAction::Exit)
        );
        assert_eq!(mode, CommandMode::Normal);
        // The other menus do not zoom.
        for other in [CommandMode::Tab, CommandMode::Pane] {
            assert_eq!(mode_action(other, &key("+")), None);
        }
        assert_eq!(stepped_font_size(14., FONT_STEP), 15.);
        assert_eq!(stepped_font_size(MAX_FONT_SIZE, FONT_STEP), MAX_FONT_SIZE);
        assert_eq!(stepped_font_size(MIN_FONT_SIZE, -FONT_STEP), MIN_FONT_SIZE);
    }
    #[test]
    fn directional_focus_prefers_aligned_neighbours() {
        let panes = [
            (
                PaneId(1),
                PaneBounds {
                    x: 0.,
                    y: 0.,
                    width: 100.,
                    height: 100.,
                },
            ),
            (
                PaneId(2),
                PaneBounds {
                    x: 102.,
                    y: 0.,
                    width: 100.,
                    height: 48.,
                },
            ),
            (
                PaneId(3),
                PaneBounds {
                    x: 102.,
                    y: 52.,
                    width: 100.,
                    height: 48.,
                },
            ),
        ];
        assert_eq!(
            pane_in_direction(&panes, PaneId(2), Direction::Down),
            Some(PaneId(3))
        );
        assert_eq!(
            pane_in_direction(&panes, PaneId(3), Direction::Up),
            Some(PaneId(2))
        );
        assert_eq!(
            pane_in_direction(&panes, PaneId(3), Direction::Left),
            Some(PaneId(1))
        );
        assert_eq!(pane_in_direction(&panes, PaneId(1), Direction::Left), None);
        let diagonal = [
            (
                PaneId(1),
                PaneBounds {
                    x: 0.,
                    y: 0.,
                    width: 200.,
                    height: 50.,
                },
            ),
            (
                PaneId(2),
                PaneBounds {
                    x: 100.,
                    y: 50.,
                    width: 100.,
                    height: 50.,
                },
            ),
        ];
        assert_eq!(
            pane_in_direction(&diagonal, PaneId(2), Direction::Left),
            None
        );
        assert_eq!(
            pane_in_direction(&diagonal, PaneId(2), Direction::Up),
            Some(PaneId(1))
        );
    }
    #[test]
    fn moving_a_pane_swaps_positions_without_swapping_sessions() -> anyhow::Result<()> {
        let mut layout = Layout::Pane {
            pane_id: PaneId(1),
            session_id: SessionId(1),
            session: SessionDescriptor::default(),
        };
        layout.split(
            PaneId(1),
            Axis::Horizontal,
            0.5,
            PaneId(2),
            SessionId(2),
            SessionDescriptor::default(),
        )?;
        let before = layout.placements(100, 50, 1, 1)?;
        let bounds: Vec<_> = before
            .iter()
            .map(|p| {
                (
                    p.pane,
                    PaneBounds {
                        x: p.rect.x as f32,
                        y: p.rect.y as f32,
                        width: p.rect.columns as f32,
                        height: p.rect.lines as f32,
                    },
                )
            })
            .collect();
        let target =
            pane_in_direction(&bounds, PaneId(1), Direction::Right).expect("pane to the right");
        layout.swap_panes(PaneId(1), target)?;
        let after = layout.placements(100, 50, 1, 1)?;
        assert_eq!((after[0].pane, after[0].session), (PaneId(2), SessionId(2)));
        assert_eq!((after[1].pane, after[1].session), (PaneId(1), SessionId(1)));
        assert!(after[1].rect.x > before[0].rect.x);
        Ok(())
    }
    #[test]
    fn moving_stacked_panes_reorients_layout_in_all_directions() -> anyhow::Result<()> {
        let mut layout = Layout::Pane {
            pane_id: PaneId(1),
            session_id: SessionId(1),
            session: SessionDescriptor::default(),
        };
        layout.split(
            PaneId(1),
            Axis::Vertical,
            0.5,
            PaneId(2),
            SessionId(2),
            SessionDescriptor::default(),
        )?;
        for (direction, expected_first) in [
            (Direction::Left, PaneId(2)),
            (Direction::Down, PaneId(1)),
            (Direction::Up, PaneId(2)),
            (Direction::Right, PaneId(1)),
        ] {
            let positions: Vec<_> = layout
                .placements(100, 100, 1, 1)?
                .iter()
                .map(|p| {
                    (
                        p.pane,
                        PaneBounds {
                            x: p.rect.x as f32,
                            y: p.rect.y as f32,
                            width: p.rect.columns as f32,
                            height: p.rect.lines as f32,
                        },
                    )
                })
                .collect();
            assert!(move_pane_in_direction(
                &mut layout,
                &positions,
                PaneId(2),
                direction
            )?);
            let moved = layout.placements(100, 100, 1, 1)?;
            assert_eq!(moved[0].pane, expected_first, "{direction:?}");
            for p in moved {
                assert_eq!(p.pane.0, p.session.0, "session moved away from pane");
            }
        }
        Ok(())
    }

    #[test]
    fn capslock_upper_cases_letters_only() {
        let typed = |key: &str, ch: &str, shift: bool, control: bool| {
            let mut k = gpui::Keystroke {
                key: key.into(),
                key_char: (!control).then(|| ch.into()),
                ..Default::default()
            };
            k.modifiers.shift = shift;
            k.modifiers.control = control;
            k
        };
        let bytes = |k: &gpui::Keystroke, caps| key_bytes(&with_capslock(k, caps), false);
        assert_eq!(
            bytes(&typed("a", "a", false, false), true),
            Some(b"A".to_vec())
        );
        assert_eq!(
            bytes(&typed("a", "a", false, false), false),
            Some(b"a".to_vec())
        );
        // Shift with Caps Lock still gives upper case on macOS.
        assert_eq!(
            bytes(&typed("a", "A", true, false), true),
            Some(b"A".to_vec())
        );
        assert_eq!(
            bytes(&typed("è", "è", false, false), true),
            Some("È".as_bytes().to_vec())
        );
        assert_eq!(
            bytes(&typed("1", "1", false, false), true),
            Some(b"1".to_vec())
        );
        assert_eq!(
            bytes(&typed(";", ";", false, false), true),
            Some(b";".to_vec())
        );
        // Control chords are unchanged: Ctrl-C is still ETX.
        assert_eq!(bytes(&typed("c", "", false, true), true), Some(vec![3]));
        // Keys without text keep their escape sequences.
        let mut up = typed("up", "", false, false);
        up.key_char = None;
        assert_eq!(bytes(&up, true), Some(b"\x1b[A".to_vec()));
    }

    #[test]
    fn keyboard_encodes_control_and_text() {
        let mut key = gpui::Keystroke {
            key: "c".into(),
            ..Default::default()
        };
        key.modifiers.control = true;
        assert_eq!(key_bytes(&key, false), Some(vec![3]));
        key.modifiers.control = false;
        key.key_char = Some("è".into());
        assert_eq!(key_bytes(&key, false), Some("è".as_bytes().to_vec()));
        key.modifiers.platform = true;
        assert_eq!(key_bytes(&key, false), None);
    }

    #[test]
    fn palette_maps_indexed_and_true_color() {
        assert_eq!(color(Color::Indexed(1), 0), 0xd7786c);
        assert_eq!(color(Color::Indexed(196), 0), 0xff0000);
        assert_eq!(
            color(
                Color::Spec(alacritty_terminal::vte::ansi::Rgb { r: 1, g: 2, b: 3 }),
                0
            ),
            0x010203
        );
    }
    #[test]
    fn paste_rejects_unsafe_multiline_and_wraps_bracketed_text() {
        assert!(paste_bytes("one\ntwo", false).is_none());
        assert_eq!(
            paste_bytes("a\x1b[201~b\nc", true),
            Some(b"\x1b[200~a[201~b\rc\x1b[201~".to_vec())
        );
        assert!(paste_bytes(&"a".repeat(65_537), true).is_none());
    }
    #[test]
    fn arrows_follow_application_cursor_mode() {
        let key = gpui::Keystroke {
            key: "up".into(),
            ..Default::default()
        };
        assert_eq!(key_bytes(&key, false), Some(b"\x1b[A".to_vec()));
        assert_eq!(key_bytes(&key, true), Some(b"\x1bOA".to_vec()));
    }
    #[test]
    fn option_arrows_send_word_motion_in_both_cursor_modes() {
        let mut key = gpui::Keystroke {
            key: "left".into(),
            ..Default::default()
        };
        key.modifiers.alt = true;
        for mode in [false, true] {
            assert_eq!(key_bytes(&key, mode), Some(b"\x1bb".to_vec()));
            key.key = "right".into();
            assert_eq!(key_bytes(&key, mode), Some(b"\x1bf".to_vec()));
            key.key = "left".into();
        }
        key.modifiers.alt = false;
        assert_eq!(key_bytes(&key, false), Some(b"\x1b[D".to_vec()));
        assert_eq!(key_bytes(&key, true), Some(b"\x1bOD".to_vec()));
    }
    #[test]
    fn multiplexing_shortcuts_leave_option_arrows_for_shell_navigation() {
        let mut key = gpui::Keystroke {
            key: "d".into(),
            ..Default::default()
        };
        if cfg!(target_os = "macos") {
            key.modifiers.platform = true;
        } else {
            key.modifiers.control = true;
            key.modifiers.shift = true;
        }
        assert_eq!(global_shortcut(&key), Some(GlobalShortcut::SplitHorizontal));
        if cfg!(target_os = "macos") {
            key.modifiers.shift = true;
        } else {
            key.modifiers.alt = true;
        }
        assert_eq!(global_shortcut(&key), Some(GlobalShortcut::SplitVertical));
        key.key = "left".into();
        key.modifiers.alt = true;
        assert_eq!(
            global_shortcut(&key),
            Some(GlobalShortcut::MovePanePrevious)
        );
        key.modifiers = Default::default();
        key.modifiers.alt = true;
        assert_eq!(global_shortcut(&key), None);
        assert_eq!(key_bytes(&key, false), Some(b"\x1bb".to_vec()));
    }
    #[test]
    #[cfg(unix)]
    fn option_arrows_edit_a_zsh_command_over_a_pty() -> anyhow::Result<()> {
        use std::io::{Read, Write};
        use std::time::{Duration, Instant};

        if !std::path::Path::new("/bin/zsh").exists() {
            return Ok(());
        }
        let mut command = CommandBuilder::new("/bin/zsh");
        command.args(["-f", "-i"]);
        command.env("TERM", "xterm-256color");
        let session = mokkaterm_pty::PtySession::spawn(command, PtySize::default())?;
        let mut reader = session.reader()?;
        let mut writer = session.take_writer()?;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut buf = [0; 1024];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        writer.write_all(b"PS1='MOKKA_READY> '\r")?;
        writer.flush()?;
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut observed = Vec::new();
        while !observed
            .windows(b"MOKKA_READY> ".len())
            .any(|w| w == b"MOKKA_READY> ")
        {
            observed.extend(rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))?);
        }
        let mut key = gpui::Keystroke {
            key: "left".into(),
            ..Default::default()
        };
        key.modifiers.alt = true;
        writer.write_all(b"echo RESULT:one two")?;
        writer.write_all(&key_bytes(&key, true).unwrap())?;
        writer.write_all(b"X")?;
        key.key = "right".into();
        writer.write_all(&key_bytes(&key, true).unwrap())?;
        writer.write_all(b"Y\r")?;
        writer.flush()?;
        observed.clear();
        while !observed
            .windows(b"\r\nRESULT:one XtwoY\r\n".len())
            .any(|w| w == b"\r\nRESULT:one XtwoY\r\n")
        {
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                Ok(bytes) => observed.extend(bytes),
                Err(error) => anyhow::bail!(
                    "zsh word motion failed: {error}; output: {:?}",
                    String::from_utf8_lossy(&observed)
                ),
            }
        }
        Ok(())
    }
    #[test]
    fn wheel_routes_follow_terminal_modes() {
        let mut terminal = Terminal::new(Size {
            columns: 80,
            lines: 24,
        })
        .unwrap();
        assert_eq!(
            wheel_route(*terminal.term().mode(), false),
            WheelRoute::History
        );
        terminal.advance(b"\x1b[?1049h");
        assert_eq!(
            wheel_route(*terminal.term().mode(), false),
            WheelRoute::Alternate
        );
        assert_eq!(alternate_scroll_bytes(true, false), b"\x1b[A");
        assert_eq!(alternate_scroll_bytes(false, true), b"\x1bOB");
        terminal.advance(b"\x1b[?1000h\x1b[?1006h");
        let mode = *terminal.term().mode();
        assert_eq!(wheel_route(mode, false), WheelRoute::Mouse);
        assert_eq!(wheel_route(mode, true), WheelRoute::History);
        terminal.advance(b"\x1b[?1000l\x1b[?1007l");
        assert_eq!(
            wheel_route(*terminal.term().mode(), false),
            WheelRoute::History
        );
    }

    #[test]
    fn wheel_reports_sgr_legacy_utf8_and_modifiers() {
        let point = Point::new(Line(7), Column(12));
        let mut modifiers = gpui::Modifiers::default();
        assert_eq!(
            wheel_mouse_bytes(point, TermMode::SGR_MOUSE, true, modifiers),
            Some(b"\x1b[<64;13;8M".to_vec())
        );
        modifiers.alt = true;
        modifiers.control = true;
        assert_eq!(
            wheel_mouse_bytes(point, TermMode::SGR_MOUSE, false, modifiers),
            Some(b"\x1b[<89;13;8M".to_vec())
        );
        assert_eq!(
            wheel_mouse_bytes(point, TermMode::empty(), true, gpui::Modifiers::default()),
            Some(vec![27, b'[', b'M', 96, 45, 40])
        );
        let wide = Point::new(Line(0), Column(250));
        assert_eq!(
            wheel_mouse_bytes(wide, TermMode::empty(), true, gpui::Modifiers::default()),
            None
        );
        assert_eq!(
            wheel_mouse_bytes(wide, TermMode::UTF8_MOUSE, true, gpui::Modifiers::default()),
            Some("\x1b[M`ě!".as_bytes().to_vec())
        );
    }

    #[test]
    fn wheel_accumulates_fractions_and_resets_on_direction_or_route_change() {
        let mut wheel = WheelAccumulator::default();
        assert_eq!(wheel.consume(WheelRoute::Mouse, 0.4), 0);
        assert_eq!(wheel.consume(WheelRoute::Mouse, 0.7), 1);
        assert_eq!(wheel.consume(WheelRoute::Mouse, -0.5), 0);
        assert_eq!(wheel.consume(WheelRoute::Mouse, -0.5), -1);
        assert_eq!(wheel.consume(WheelRoute::Mouse, 0.8), 0);
        assert_eq!(wheel.consume(WheelRoute::History, 0.4), 0);
        assert_eq!(wheel.consume(WheelRoute::History, 0.6), 1);
        assert_eq!(wheel.consume(WheelRoute::History, 500.), 100);
    }

    #[test]
    fn mouse_encodes_sgr_and_legacy_events() {
        let point = Point::new(Line(1), Column(2));
        assert_eq!(
            mouse_bytes(point, true, false, false),
            Some(b"\x1b[<0;3;2M".to_vec())
        );
        assert_eq!(
            mouse_bytes(point, true, true, false),
            Some(b"\x1b[<0;3;2m".to_vec())
        );
        assert_eq!(
            mouse_bytes(point, false, false, false),
            Some(vec![27, b'[', b'M', 32, 35, 34])
        );
    }
    #[test]
    fn automatic_font_prefers_installed_nerd_and_respects_explicit() {
        let fonts = vec!["Menlo".to_string(), "MesloLGS Nerd Font Mono".to_string()];
        assert_eq!(choose_font("auto", &fonts), "MesloLGS Nerd Font Mono");
        assert_eq!(choose_font("My Custom Font", &fonts), "My Custom Font");
        assert_eq!(
            choose_font("auto", &[]),
            if cfg!(target_os = "macos") {
                "Menlo"
            } else {
                "monospace"
            }
        );
    }
    #[test]
    fn identical_cells_are_grouped_without_losing_width_or_unicode() {
        let mut terminal = Terminal::new(Size {
            columns: 80,
            lines: 4,
        })
        .unwrap();
        terminal.advance("hello界".as_bytes());
        let runs = line_runs(&terminal, 0, 80, 0, 0xffffff, 0x00ff00, false);
        assert!(runs.len() <= 3, "{} runs for a simple line", runs.len());
        assert_eq!(runs.iter().map(|run| run.columns).sum::<usize>(), 80);
        assert!(runs.iter().any(|run| run.text.contains("hello界")));
        assert!(runs.iter().any(|run| run.style.background == 0x00ff00));
    }
    #[test]
    fn color_changes_split_runs_without_changing_cell_positions() {
        let mut terminal = Terminal::new(Size {
            columns: 20,
            lines: 2,
        })
        .unwrap();
        terminal.advance(b"one\x1b[31mtwo\x1b[0mthree");
        let runs = line_runs(&terminal, 0, 20, 0, 0xffffff, 0x00ff00, false);
        assert!(
            runs.iter()
                .any(|run| run.text == "two" && run.style.foreground == 0xd7786c)
        );
        assert_eq!(runs.iter().map(|run| run.columns).sum::<usize>(), 20);
    }
    #[test]
    #[ignore = "manual headless renderer microbenchmark"]
    fn measure_grouping_for_typical_terminal() {
        let mut terminal = Terminal::new(Size {
            columns: 120,
            lines: 40,
        })
        .unwrap();
        for _ in 0..39 {
            terminal.advance("\x1b[32muser\x1b[0m ~/project ❯ git status\r\n".as_bytes());
        }
        let start = std::time::Instant::now();
        let mut count = 0;
        for _ in 0..100 {
            for row in 0..40 {
                count += std::hint::black_box(line_runs(
                    &terminal, row, 120, 0x17191d, 0xe4e3dd, 0xa4c9ab, false,
                ))
                .len();
            }
        }
        eprintln!(
            "100 frames 120x40: {} runs, {:?} (unoptimized build, no GUI)",
            count,
            start.elapsed()
        );
        assert!(count < 100 * 120 * 40);
    }
    #[test]
    fn terminal_palette_changes_affect_rendered_runs() {
        let mut terminal = Terminal::new(Size {
            columns: 20,
            lines: 2,
        })
        .unwrap();
        terminal.advance(b"\x1b]4;1;rgb:12/34/56\x07\x1b[31mX");
        let runs = line_runs(&terminal, 0, 20, 0, 0xffffff, 0x00ff00, false);
        assert!(
            runs.iter()
                .any(|run| run.text == "X" && run.style.foreground == 0x123456)
        );
    }
    #[test]
    fn ghostty_palette_renders_ansi_and_respects_dynamic_overrides() {
        let mut terminal = Terminal::new(Size {
            columns: 20,
            lines: 2,
        })
        .unwrap();
        terminal.advance(b"\x1b[31mred\x1b[38;5;12mblue");
        let runs = line_runs(&terminal, 0, 20, 0x282c34, 0xffffff, 0xffffff, true);
        assert!(
            runs.iter()
                .any(|r| r.text == "red" && r.style.foreground == 0xcc6666)
        );
        assert!(
            runs.iter()
                .any(|r| r.text == "blue" && r.style.foreground == 0x7aa6da)
        );
        terminal.advance(b"\x1b]4;1;rgb:12/34/56\x07");
        let runs = line_runs(&terminal, 0, 20, 0x282c34, 0xffffff, 0xffffff, true);
        assert!(
            runs.iter()
                .any(|r| r.text == "red" && r.style.foreground == 0x123456)
        );
        assert_eq!(
            palette_color(Color::Indexed(200), 0, true),
            color(Color::Indexed(200), 0)
        );
    }
    #[test]
    fn theme_follows_system_and_respects_explicit_choice() {
        assert_eq!(
            resolved_theme(Theme::System, gpui::WindowAppearance::Light),
            Theme::Light
        );
        assert_eq!(
            resolved_theme(Theme::System, gpui::WindowAppearance::VibrantDark),
            Theme::Dark
        );
        assert_eq!(
            resolved_theme(Theme::Dark, gpui::WindowAppearance::Light),
            Theme::Dark
        );
        assert_eq!(
            resolved_theme(Theme::Light, gpui::WindowAppearance::Dark),
            Theme::Light
        );
    }
    #[test]
    fn selected_terminal_palettes_follow_the_resolved_mode() {
        let mut prefs = Preferences::default();
        prefs.appearance.dark_palette = "dusk".into();
        prefs.appearance.light_palette = "paper".into();
        assert_eq!(terminal_palette(Theme::Dark, &prefs).background, 0x252321);
        assert_eq!(terminal_palette(Theme::Light, &prefs).background, 0xfaf6ef);
        assert_eq!(terminal_palette(Theme::Dark, &prefs).cursor, 0xa8c6a0);
    }
    #[test]
    fn mokka_is_the_default_global_theme_and_drives_the_chrome() {
        let prefs = Preferences::default();
        let palette = terminal_palette(Theme::Dark, &prefs);
        assert_eq!(palette, DARK_PALETTES[0].palette());
        assert_eq!(DARK_PALETTES[0].id, "mokka");
        let chrome = palette.chrome();
        assert_eq!(chrome.accent, 0xe39b45);
        assert_eq!(chrome.text, palette.foreground);
        assert_ne!(chrome.bar, chrome.bg);
        // Every theme yields a distinct chrome so a theme change repaints the whole window.
        let dusk = DARK_PALETTES
            .iter()
            .find(|p| p.id == "dusk")
            .unwrap()
            .palette()
            .chrome();
        assert_ne!(dusk.bar, chrome.bar);
        assert_eq!(
            terminal_palette(Theme::Light, &prefs),
            LIGHT_PALETTES[0].palette()
        );
        assert_eq!(LIGHT_PALETTES[0].id, "latte");
        assert_eq!(mix(0x000000, 0xffffff, 0.5), 0x808080);
        assert_eq!(mix(0x102030, 0x102030, 0.7), 0x102030);
    }
    fn sample_theme(name: &str, mode: ThemeVariant) -> mokkaterm_config::CustomTheme {
        mokkaterm_config::CustomTheme {
            name: name.into(),
            mode,
            background: "#010203".into(),
            foreground: "#fafbfc".into(),
            cursor: "#ff0000".into(),
            window: "#111111".into(),
            bar: "#222222".into(),
            muted: "#777777".into(),
            selected: "#333333".into(),
            accent: "#00ff00".into(),
            border: "#444444".into(),
        }
    }
    #[test]
    fn custom_themes_override_every_colour_and_appear_in_the_lists() {
        let mut prefs = Preferences::default();
        prefs
            .themes
            .insert("mine".into(), sample_theme("Mine", ThemeVariant::Dark));
        prefs.appearance.dark_palette = "mine".into();
        let palette = terminal_palette(Theme::Dark, &prefs);
        assert_eq!(
            palette.fields(),
            [
                0x010203, 0xfafbfc, 0xff0000, 0x111111, 0x222222, 0x777777, 0x333333, 0x00ff00,
                0x444444
            ]
        );
        assert!(!palette.ghostty);
        let chrome = palette.chrome();
        assert_eq!(
            (chrome.bg, chrome.bar, chrome.accent, chrome.border),
            (0x111111, 0x222222, 0x00ff00, 0x444444)
        );
        let dark = theme_entries(&prefs, ThemeVariant::Dark);
        assert_eq!(dark.len(), DARK_PALETTES.len() + 1);
        assert!(dark.last().is_some_and(|e| e.id == "mine" && !e.builtin));
        assert_eq!(
            theme_entries(&prefs, ThemeVariant::Light).len(),
            LIGHT_PALETTES.len()
        );
        // A missing theme falls back to the first built-in one.
        prefs.themes.clear();
        assert_eq!(
            terminal_palette(Theme::Dark, &prefs),
            DARK_PALETTES[0].palette()
        );
    }
    #[test]
    fn every_dynamic_translation_key_exists() {
        // `t` asserts on a missing key in debug builds.
        for spec in mokkaterm_config::shortcuts::ACTIONS {
            assert!(!t(&format!("action.{}", spec.id)).is_empty());
            assert!(!t(&format!("group.{}", spec.group)).is_empty());
        }
        for (id, _, _) in mokkaterm_config::shortcuts::FIXED {
            assert!(!t(&format!("fixed.{id}")).is_empty());
        }
        for field in THEME_FIELDS {
            assert!(!t(&format!("theme_field.{field}")).is_empty());
            assert!(!t(&format!("theme_field.{field}.help")).is_empty());
        }
        assert_eq!(tr("pane.default_name", &[("number", "2")]), "Pane 2");
    }
    #[test]
    fn hsl_conversion_round_trips_and_handles_extremes() {
        for color in [
            0x000000, 0xffffff, 0xe39b45, 0x1f130d, 0x71d7ce, 0x808080, 0xff0000,
        ] {
            let (h, s, l) = settings::rgb_to_hsl(color);
            let back = settings::hsl_to_rgb(h, s, l);
            for shift in [16, 8, 0] {
                let a = ((color >> shift) & 0xff) as i32;
                let b = ((back >> shift) & 0xff) as i32;
                assert!((a - b).abs() <= 1, "{color:06x} -> {back:06x}");
            }
        }
        assert_eq!(settings::hsl_to_rgb(0., 1., 0.5), 0xff0000);
        assert_eq!(settings::hsl_to_rgb(120., 1., 0.5), 0x00ff00);
        assert_eq!(settings::hsl_to_rgb(240., 1., 0.5), 0x0000ff);
        assert_eq!(settings::hsl_to_rgb(50., 0.4, 0.), 0x000000);
        assert_eq!(settings::hsl_to_rgb(50., 0.4, 1.), 0xffffff);
    }
    #[test]
    fn every_shortcut_action_is_wired_and_defaults_do_not_conflict() {
        use mokkaterm_config::shortcuts::ACTIONS;
        for spec in ACTIONS {
            let action = GlobalShortcut::from_id(spec.id);
            assert!(action.is_some(), "{} is not wired", spec.id);
            assert_eq!(action.map(GlobalShortcut::id), Some(spec.id));
        }
        for mac in [true, false] {
            let bindings = Bindings::for_platform(&Preferences::default(), mac);
            for spec in ACTIONS {
                for chord in spec.defaults(mac) {
                    let key = gpui::Keystroke {
                        key: chord.key.clone(),
                        modifiers: gpui::Modifiers {
                            platform: chord.platform,
                            control: chord.control,
                            alt: chord.alt,
                            shift: chord.shift,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    assert_eq!(
                        bindings.lookup(&key),
                        GlobalShortcut::from_id(spec.id),
                        "{} {mac}",
                        spec.id
                    );
                }
            }
        }
    }
    #[test]
    fn user_shortcuts_replace_defaults_and_are_captured_from_keystrokes() {
        let mut prefs = Preferences::default();
        prefs
            .shortcuts
            .insert("tab.new".into(), "cmd+shift+n".into());
        let bindings = Bindings::for_platform(&prefs, true);
        let press = |key: &str, platform: bool, shift: bool| gpui::Keystroke {
            key: key.into(),
            modifiers: gpui::Modifiers {
                platform,
                shift,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(
            bindings.lookup(&press("n", true, true)),
            Some(GlobalShortcut::NewTab)
        );
        // The old default no longer opens a tab.
        assert_eq!(bindings.lookup(&press("t", true, false)), None);
        assert_eq!(bindings.label(GlobalShortcut::NewTab), "⇧ ⌘ N");
        // Shifted symbols match their base key.
        assert_eq!(
            bindings.lookup(&press("}", true, true)),
            Some(GlobalShortcut::NextTab)
        );
        let chord = bindings::chord_from_keystroke(&press("_", true, true)).unwrap();
        assert_eq!(chord.to_config(), "cmd+shift+-");
        assert!(
            bindings::chord_from_keystroke(&press("t", false, false))
                .is_some_and(|c| !c.is_valid_binding())
        );
    }
    #[test]
    fn keyboard_shortcuts_do_not_conflict_with_regular_input() {
        let mut key = gpui::Keystroke {
            key: "t".into(),
            ..Default::default()
        };
        assert_eq!(global_shortcut(&key), None);
        if cfg!(target_os = "macos") {
            key.modifiers.platform = true;
        } else {
            key.modifiers.control = true;
            key.modifiers.shift = true;
        }
        assert_eq!(global_shortcut(&key), Some(GlobalShortcut::NewTab));
        key.key = "w".into();
        assert_eq!(global_shortcut(&key), Some(GlobalShortcut::CloseTab));
        key.key = ",".into();
        assert_eq!(global_shortcut(&key), Some(GlobalShortcut::Settings));
        key.modifiers = Default::default();
        key.modifiers.control = true;
        key.key = "tab".into();
        assert_eq!(global_shortcut(&key), Some(GlobalShortcut::NextTab));
        key.modifiers.shift = true;
        assert_eq!(global_shortcut(&key), Some(GlobalShortcut::PreviousTab));
    }
}
