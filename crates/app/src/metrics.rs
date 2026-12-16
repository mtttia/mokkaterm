use crate::*;

pub(crate) const PADDING: f32 = 18.;
pub(crate) const TAB_BAR_HEIGHT: f32 = 32.;

pub(crate) fn tab_bar_visible(tab_count: usize, macos: bool, fullscreen: bool) -> bool {
    tab_count > 1 || (macos && !fullscreen)
}

pub(crate) fn tab_bar_height(tab_count: usize, fullscreen: bool) -> f32 {
    if tab_bar_visible(tab_count, cfg!(target_os = "macos"), fullscreen) {
        TAB_BAR_HEIGHT
    } else {
        0.
    }
}
pub(crate) const STATUS_BAR_HEIGHT: f32 = 30.;
pub(crate) const MIN_FONT_SIZE: f32 = 8.;
pub(crate) const MAX_FONT_SIZE: f32 = 36.;
pub(crate) const FONT_STEP: f32 = 1.;

/// Next font size after a zoom step, kept inside the range accepted by the configuration.
pub(crate) fn stepped_font_size(current: f32, delta: f32) -> f32 {
    (current + delta).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
}

/// Terminal cell size in pixels for a font and size.
pub(crate) fn cell_metrics(cx: &App, font: &gpui::Font, size: f32) -> (f32, f32) {
    let font_id = cx.text_system().resolve_font(font);
    let cell_w = cx
        .text_system()
        .advance(font_id, px(size), 'M')
        .map(|advance| f32::from(advance.width))
        .unwrap_or(size * 0.6)
        .max(1.0);
    (cell_w, (size * 1.36).ceil())
}
/// Space around each pane of a split tab, painted with the theme's border colour.
pub(crate) const PANE_GAP: f32 = 2.;
pub(crate) const PANE_TITLE_HEIGHT: f32 = 24.;
