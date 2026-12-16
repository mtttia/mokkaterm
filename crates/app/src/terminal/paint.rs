use crate::*;
use alacritty_terminal::vte::ansi::CursorShape;

/// Shells emit glyphs rather than font names. Prefer an installed monospace Nerd Font
/// for automatic selection; never replace an explicit user preference.
pub(crate) fn choose_font(requested: &str, available: &[String]) -> String {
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

pub(crate) fn color(c: Color, fallback: u32) -> u32 {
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
pub(crate) const GHOSTTY_ANSI: [u32; 16] = [
    0x1d1f21, 0xcc6666, 0xb5bd68, 0xf0c674, 0x81a2be, 0xb294bb, 0x8abeb7, 0xc5c8c6, 0x666666,
    0xd54e53, 0xb9ca4a, 0xe7c547, 0x7aa6da, 0xc397d8, 0x70c0b1, 0xeaeaea,
];

pub(crate) fn palette_color(c: Color, fallback: u32, ghostty: bool) -> u32 {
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

pub(crate) fn rgb_to_u32(rgb: alacritty_terminal::vte::ansi::Rgb) -> u32 {
    (u32::from(rgb.r) << 16) | (u32::from(rgb.g) << 8) | u32::from(rgb.b)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct RunStyle {
    pub(crate) foreground: u32,
    pub(crate) background: u32,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) default_background: bool,
}
pub(crate) struct CellRun {
    pub(crate) text: String,
    pub(crate) columns: usize,
    pub(crate) style: RunStyle,
}

/// Thickness of the bar, underline and outline cursors.
const CURSOR_STROKE: f32 = 2.;

/// A cursor drawn over its cell: the shapes other than the block, which a program asks
/// for with DECSCUSR (`CSI n SP q`). The position is relative to the first cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CursorMark {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) width: f32,
    pub(crate) height: f32,
    /// Only the border is drawn.
    pub(crate) hollow: bool,
}

pub(crate) fn cursor_mark(
    terminal: &Terminal,
    rows: usize,
    cell_w: f32,
    cell_h: f32,
) -> Option<CursorMark> {
    let term = terminal.term();
    let renderable = term.renderable_content();
    let cursor = renderable.cursor;
    let row = cursor.point.line.0 + renderable.display_offset as i32;
    if row < 0 || row >= rows as i32 {
        return None;
    }
    let wide = term.grid()[cursor.point].flags.contains(Flags::WIDE_CHAR);
    let width = if wide { cell_w * 2. } else { cell_w };
    let (x, y) = (cursor.point.column.0 as f32 * cell_w, row as f32 * cell_h);
    let mark = |y, width, height, hollow| CursorMark {
        x,
        y,
        width,
        height,
        hollow,
    };
    match cursor.shape {
        CursorShape::Beam => Some(mark(y, CURSOR_STROKE, cell_h, false)),
        CursorShape::Underline => Some(mark(
            y + cell_h - CURSOR_STROKE,
            width,
            CURSOR_STROKE,
            false,
        )),
        CursorShape::HollowBlock => Some(mark(y, width, cell_h, true)),
        CursorShape::Block | CursorShape::Hidden => None,
    }
}

pub(crate) fn line_runs(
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
        let cursor =
            renderable.cursor.point == point && renderable.cursor.shape == CursorShape::Block;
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
        let search_match = terminal.search_match_at(point);
        match search_match {
            Some(MatchKind::Current) => {
                fg = CURRENT_MATCH_FOREGROUND;
                bg = CURRENT_MATCH_BACKGROUND;
            }
            Some(MatchKind::Other) => bg = MATCH_BACKGROUND,
            None => {}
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
            underline: cell.flags.intersects(Flags::ALL_UNDERLINES)
                || terminal.is_link_highlighted(point),
            default_background: cell.bg == Color::Named(NamedColor::Background)
                && !cell.flags.contains(Flags::INVERSE)
                && !cursor
                && search_match.is_none()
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
            .relative()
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
        if let Some(mark) = cursor_mark(&self.terminal, self.rows, self.cell_w, self.cell_h) {
            let color = rgb(cursor_color);
            body = body.child(
                div()
                    .absolute()
                    .left(px(mark.x))
                    .top(px(mark.y))
                    .w(px(mark.width))
                    .h(px(mark.height))
                    .when(!mark.hollow, |d| d.bg(color))
                    .when(mark.hollow, |d| d.border_1().border_color(color)),
            );
        }
        div()
            .key_context("MokkaTerminal")
            .relative()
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
            .on_modifiers_changed(cx.listener(
                |view, event: &gpui::ModifiersChangedEvent, _, cx| {
                    view.modifiers_changed(event.modifiers, cx)
                },
            ))
            .when(self.hover_link.is_some(), |d| d.cursor_pointer())
            .child(body)
            .when_some(self.status.clone(), |d, s| {
                d.child(div().text_color(rgb(0xd7786c)).child(s))
            })
            .children(self.render_search_bar(cx))
            .children(self.render_link_target().or_else(|| self.render_notice()))
    }
}
