//! What the pointer drags: the dividers between panes and the tabs in the bar.
use crate::*;
use gpui::DragMoveEvent;

/// Smallest pane a dragged divider leaves, in pixels.
const MIN_PANE_WIDTH: u16 = 80;
const MIN_PANE_HEIGHT: u16 = 60;
/// Width of the strip around a divider that can be grabbed.
const HANDLE: f32 = 8.;

/// A divider being dragged: the split at `path` in the layout of `tab`.
#[derive(Debug, Clone)]
pub(crate) struct DividerDrag {
    tab: u64,
    path: Vec<bool>,
}

/// A tab being dragged along the bar.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TabDrag(pub(crate) u64);

/// GPUI wants something that follows the pointer. Dividers and tabs move for
/// real while they are dragged, so there is nothing to draw.
pub(crate) struct DragGhost;

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// Where the dragged tab goes while the pointer is over the tab at `over`, which
/// spans `width` pixels from `left`. It moves once the pointer passes the middle
/// of that tab, so that tabs of different widths do not swap back and forth.
pub(crate) fn reorder_target(
    pointer: f32,
    (left, width): (f32, f32),
    over: usize,
    dragged: usize,
) -> Option<usize> {
    if pointer < left || pointer >= left + width {
        return None;
    }
    let middle = left + width / 2.;
    let passed = (over > dragged && pointer > middle) || (over < dragged && pointer < middle);
    passed.then_some(over)
}

impl Root {
    /// The strips over the dividers of `tab`, in the coordinates of the pane region.
    pub(crate) fn divider_handles(
        &self,
        tab: &Tab,
        chrome: Chrome,
        window: &Window,
    ) -> Vec<gpui::AnyElement> {
        if tab.maximized {
            return Vec::new();
        }
        let header_height = tab_bar_height(self.tabs.len(), window.is_fullscreen());
        let (width, height) = Tab::area(window, header_height);
        tab.layout
            .dividers(width, height)
            .into_iter()
            .enumerate()
            .map(|(index, divider)| {
                let side_by_side = divider.axis == Axis::Horizontal;
                let group: gpui::SharedString = format!("divider-{index}").into();
                let line = div().group_hover(group.clone(), |line| line.bg(rgb(chrome.accent)));
                let handle = div()
                    .id(("divider", index))
                    .group(group)
                    .absolute()
                    .flex()
                    .justify_center()
                    .items_center()
                    // The wheel still reaches the terminal; presses do not, so it keeps
                    // the keyboard and receives no click.
                    .block_mouse_except_scroll()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_drag(
                        DividerDrag {
                            tab: tab.id,
                            path: divider.path,
                        },
                        |_, _, _, cx| cx.new(|_| DragGhost),
                    );
                if side_by_side {
                    handle
                        .left(px(f32::from(divider.at) - HANDLE / 2.))
                        .top(px(f32::from(divider.area.y)))
                        .w(px(HANDLE))
                        .h(px(f32::from(divider.area.lines)))
                        .cursor_col_resize()
                        .child(line.w(px(2.)).h_full())
                        .into_any_element()
                } else {
                    handle
                        .left(px(f32::from(divider.area.x)))
                        .top(px(f32::from(divider.at) - HANDLE / 2.))
                        .w(px(f32::from(divider.area.columns)))
                        .h(px(HANDLE))
                        .cursor_row_resize()
                        .child(line.h(px(2.)).w_full())
                        .into_any_element()
                }
            })
            .collect()
    }

    /// Follow the pointer with the divider being dragged over the pane region.
    pub(crate) fn drag_divider(
        &mut self,
        event: &DragMoveEvent<DividerDrag>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let drag = event.drag(cx).clone();
        let header_height = tab_bar_height(self.tabs.len(), window.is_fullscreen());
        let size = Tab::area(window, header_height);
        let pointer = event.event.position - event.bounds.origin;
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if tab.id != drag.tab || tab.maximized {
            return;
        }
        let side_by_side = tab
            .layout
            .dividers(size.0, size.1)
            .iter()
            .any(|divider| divider.path == drag.path && divider.axis == Axis::Horizontal);
        let position = f32::from(if side_by_side { pointer.x } else { pointer.y });
        if tab.layout.move_divider(
            &drag.path,
            position,
            size,
            (MIN_PANE_WIDTH, MIN_PANE_HEIGHT),
        ) {
            self.resize_panes(window, cx);
            cx.notify();
        }
    }

    /// The pointer moved during a tab drag, seen by the tab `over`: the dragged
    /// tab comes to the front and takes the place the pointer has passed.
    pub(crate) fn drag_tab(
        &mut self,
        over: u64,
        event: &DragMoveEvent<TabDrag>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dragged = event.drag(cx).0;
        let index_of = |tabs: &[Tab], id| tabs.iter().position(|tab| tab.id == id);
        let Some(from) = index_of(&self.tabs, dragged) else {
            return;
        };
        if from != self.active || self.settings {
            self.rename_tab = None;
            self.rename_pane = None;
            self.mode = CommandMode::Normal;
            self.select_tab(from, window, cx);
        }
        let Some(to) = index_of(&self.tabs, over) else {
            return;
        };
        let bounds = (
            f32::from(event.bounds.origin.x),
            f32::from(event.bounds.size.width),
        );
        let pointer = f32::from(event.event.position.x);
        if let Some(to) = reorder_target(pointer, bounds, to, from) {
            let tab = self.tabs.remove(from);
            self.tabs.insert(to, tab);
            self.active = to;
            self.tab_scroll.scroll_to_item(to);
            cx.notify();
        }
    }
}
