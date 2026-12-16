//! The menu a right click opens on a pane: copy and paste, clear and find, split and close.
//! It looks and behaves like the command palette, at the pointer.

use crate::*;

const WIDTH: f32 = 264.;
const ROW_HEIGHT: f32 = 28.;
/// A separator is a one-pixel line with space around it.
const SEPARATOR_HEIGHT: f32 = 9.;
/// Padding and border above and below the rows.
const FRAME: f32 = 10.;
/// Space kept between the menu and the edges of the window.
const MARGIN: f32 = 4.;

pub(crate) struct ContextMenu {
    pub(crate) pane: PaneId,
    /// Where the pointer was.
    position: gpui::Point<gpui::Pixels>,
    /// The highlighted row, moved by the pointer and by the arrow keys.
    selected: Option<usize>,
    /// Whether there is selected text to copy.
    can_copy: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Row {
    Item {
        title: &'static str,
        action: Do,
        keys: String,
        enabled: bool,
    },
    Separator,
}

/// The keys of a fixed shortcut, as the settings list them.
fn fixed_keys(id: &str) -> String {
    mokkaterm_config::shortcuts::FIXED
        .iter()
        .find(|(known, _, _)| *known == id)
        .map(|(_, mac, other)| {
            if cfg!(target_os = "macos") {
                *mac
            } else {
                *other
            }
        })
        .unwrap_or_default()
        .to_owned()
}

pub(crate) fn context_rows(bindings: &Bindings, can_copy: bool) -> Vec<Row> {
    let item = |title, action, keys| Row::Item {
        title,
        action,
        keys,
        enabled: true,
    };
    let shortcut =
        |title, what: GlobalShortcut| item(title, Do::Shortcut(what), bindings.label(what));
    vec![
        Row::Item {
            title: t("menu.copy"),
            action: Do::Copy,
            keys: fixed_keys("copy"),
            enabled: can_copy,
        },
        item(t("menu.paste"), Do::Paste, fixed_keys("paste")),
        Row::Separator,
        shortcut(t("menu.clear"), GlobalShortcut::ClearTerminal),
        shortcut(t("menu.find"), GlobalShortcut::Find),
        Row::Separator,
        shortcut(
            t("action.pane.split_horizontal"),
            GlobalShortcut::SplitHorizontal,
        ),
        shortcut(
            t("action.pane.split_vertical"),
            GlobalShortcut::SplitVertical,
        ),
        Row::Separator,
        shortcut(t("action.pane.close"), GlobalShortcut::ClosePane),
    ]
}

/// The next row that can be chosen after `from`, going down or up and wrapping around.
/// With no row highlighted, the first one going down and the last one going up.
pub(crate) fn step_row(rows: &[Row], from: Option<usize>, down: bool) -> Option<usize> {
    let len = rows.len();
    let start = from.unwrap_or(if down { len.checked_sub(1)? } else { 0 });
    (1..=len)
        .map(|step| {
            if down {
                (start + step) % len
            } else {
                (start + len - step % len) % len
            }
        })
        .find(|&index| matches!(rows[index], Row::Item { enabled: true, .. }))
}

/// Top left corner of a menu of `size` opened at `pointer`: to the right and below it, or
/// on the other side where the window ends.
pub(crate) fn menu_origin(pointer: (f32, f32), size: (f32, f32), window: (f32, f32)) -> (f32, f32) {
    let place = |at: f32, length: f32, limit: f32| {
        if at + length + MARGIN <= limit {
            at
        } else {
            (at - length).max(MARGIN)
        }
    };
    (
        place(pointer.0, size.0, window.0),
        place(pointer.1, size.1, window.1),
    )
}

impl Root {
    pub(crate) fn open_context_menu(
        &mut self,
        pane: PaneId,
        position: gpui::Point<gpui::Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings || self.paste_dialog.is_some() || self.palette.is_some() {
            return;
        }
        let Some(view) = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.panes.get(&pane))
        else {
            return;
        };
        let can_copy = view
            .read(cx)
            .terminal
            .selected_text()
            .is_some_and(|text| !text.is_empty());
        self.mode = CommandMode::Normal;
        self.rename_tab = None;
        self.rename_pane = None;
        self.context_menu = Some(ContextMenu {
            pane,
            position,
            selected: None,
            can_copy,
        });
        // The menu acts on the pane under the pointer, and takes the keys while it is open.
        self.focus_pane(pane, window, cx);
    }

    pub(crate) fn close_context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.context_menu.take().is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    /// A key while the menu is open. Returns whether it was used: a shortcut closes the
    /// menu and then runs as usual.
    pub(crate) fn context_menu_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(menu) = &mut self.context_menu else {
            return false;
        };
        let rows = context_rows(&self.bindings, menu.can_copy);
        match event.keystroke.key.as_str() {
            "escape" => self.close_context_menu(window, cx),
            "down" => menu.selected = step_row(&rows, menu.selected, true),
            "up" => menu.selected = step_row(&rows, menu.selected, false),
            "enter" => {
                if let Some(Row::Item { action, .. }) = menu.selected.and_then(|i| rows.get(i)) {
                    let action = *action;
                    self.choose_in_context_menu(action, window, cx);
                }
            }
            _ => {
                let shortcut = self.bindings.lookup(&event.keystroke).is_some();
                self.close_context_menu(window, cx);
                return !shortcut;
            }
        }
        cx.notify();
        true
    }

    fn choose_in_context_menu(&mut self, action: Do, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = self.context_menu.take() else {
            return;
        };
        self.focus_active(window, cx);
        // The tab may have changed under the menu, when a new one finished starting.
        if self
            .tabs
            .get(self.active)
            .is_some_and(|tab| tab.focused == menu.pane)
        {
            self.run_command(action, window, cx);
        }
        cx.notify();
    }

    pub(crate) fn context_menu_view(
        &self,
        menu: &ContextMenu,
        chrome: Chrome,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let Chrome {
            bar,
            text,
            muted,
            selected,
            border,
            ..
        } = chrome;
        let rows = context_rows(&self.bindings, menu.can_copy);
        let height = FRAME
            + rows
                .iter()
                .map(|row| match row {
                    Row::Item { .. } => ROW_HEIGHT,
                    Row::Separator => SEPARATOR_HEIGHT,
                })
                .sum::<f32>();
        let viewport = window.viewport_size();
        let (left, top) = menu_origin(
            (f32::from(menu.position.x), f32::from(menu.position.y)),
            (WIDTH, height),
            (f32::from(viewport.width), f32::from(viewport.height)),
        );
        let mut list = div()
            .id("context-menu")
            .absolute()
            .left(px(left))
            .top(px(top))
            .w(px(WIDTH))
            .p_1()
            .flex()
            .flex_col()
            .rounded_lg()
            .border_1()
            .border_color(rgb(border))
            .bg(rgb(bar))
            .text_color(rgb(text))
            .shadow_lg()
            // Clicks inside must not reach the overlay that closes it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation());
        for (index, row) in rows.into_iter().enumerate() {
            let Row::Item {
                title,
                action,
                keys,
                enabled,
            } = row
            else {
                list = list.child(div().h(px(1.)).flex_none().my_1().mx_2().bg(rgb(border)));
                continue;
            };
            list = list.child(
                div()
                    .id(("context-row", index))
                    .h(px(ROW_HEIGHT))
                    .flex_none()
                    .px_3()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .rounded_md()
                    .text_size(px(13.))
                    .when(!enabled, |row| row.text_color(rgb(muted)).opacity(0.6))
                    .when(enabled, |row| {
                        row.cursor_pointer()
                            .when(menu.selected == Some(index), |row| row.bg(rgb(selected)))
                            .on_hover(cx.listener(move |root, hovered: &bool, _, cx| {
                                if *hovered && let Some(menu) = &mut root.context_menu {
                                    menu.selected = Some(index);
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |root, _, window, cx| {
                                root.choose_in_context_menu(action, window, cx)
                            }))
                    })
                    .child(div().whitespace_nowrap().child(title))
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(rgb(muted))
                            .child(keys),
                    ),
            );
        }
        div()
            .id("context-menu-overlay")
            .absolute()
            .inset_0()
            .occlude()
            // Stopping here keeps the window from taking the focus back from the pane.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|root, _, window, cx| {
                    cx.stop_propagation();
                    root.close_context_menu(window, cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|root, _, window, cx| {
                    cx.stop_propagation();
                    root.close_context_menu(window, cx);
                }),
            )
            .child(list)
    }
}
