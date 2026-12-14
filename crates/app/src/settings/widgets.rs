use super::*;
use gpui::{AnyElement, Div, Stateful};

pub(crate) fn button(
    id: impl Into<gpui::ElementId>,
    label: &str,
    primary: bool,
    c: Chrome,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_4()
        .py_2()
        .rounded_md()
        .cursor_pointer()
        .text_size(px(13.))
        .bg(rgb(if primary { c.accent } else { c.bar }))
        .text_color(rgb(if primary { c.bg } else { c.text }))
        .border_1()
        .border_color(rgb(if primary { c.accent } else { c.border }))
        .child(label.to_owned())
}

pub(crate) fn small_button(
    id: impl Into<gpui::ElementId>,
    label: &str,
    c: Chrome,
) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_md()
        .cursor_pointer()
        .text_size(px(12.))
        .bg(rgb(c.bar))
        .text_color(rgb(c.text))
        .border_1()
        .border_color(rgb(c.border))
        .child(label.to_owned())
}

/// Text of a page: its title and a line of help.
pub(crate) fn page_header(title: &str, help: Option<&str>, c: Chrome) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .text_size(px(22.))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(title.to_owned()),
        )
        .when_some(help, |d, help| {
            d.child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(c.muted))
                    .child(help.to_owned()),
            )
        })
}

/// Name of a group of settings, set above its card.
pub(crate) fn group_title(title: &str) -> Div {
    div()
        .text_size(px(13.))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(title.to_owned())
}

/// A card holding rows divided by hairlines.
pub(crate) fn card(rows: Vec<AnyElement>, c: Chrome) -> Div {
    let mut card = div()
        .flex()
        .flex_col()
        .rounded_lg()
        .overflow_hidden()
        .border_1()
        .border_color(rgb(c.border))
        .bg(rgb(c.bar));
    for (index, row) in rows.into_iter().enumerate() {
        card = card.child(
            div()
                .when(index > 0, |d| d.border_t_1().border_color(rgb(c.border)))
                .child(row),
        );
    }
    card
}

/// A group: its title above a card of rows.
pub(crate) fn group(title: &str, rows: Vec<AnyElement>, c: Chrome) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(group_title(title))
        .child(card(rows, c))
}

/// A row: title and help on the left, the control on the right. `nested`
/// indents a row that depends on the one above it.
pub(crate) fn setting_row(
    title: &str,
    help: &str,
    control: impl IntoElement,
    nested: bool,
    c: Chrome,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap_6()
        .px_4()
        .py_3()
        .when(nested, |d| d.pl(px(40.)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(13.)).child(title.to_owned()))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(c.muted))
                        .child(help.to_owned()),
                ),
        )
        .child(div().flex_none().child(control))
}

/// A row whose control sits under its title instead of beside it.
pub(crate) fn block_row(title: &str, help: &str, content: impl IntoElement, c: Chrome) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .px_4()
        .py_3()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().text_size(px(13.)).child(title.to_owned()))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(c.muted))
                        .child(help.to_owned()),
                ),
        )
        .child(content)
}

/// A card row that is only a line of help above its content, for groups whose
/// title already names it.
pub(crate) fn help_block(help: &str, content: impl IntoElement, c: Chrome) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_3()
        .px_4()
        .py_3()
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(c.muted))
                .child(help.to_owned()),
        )
        .child(content)
}

/// The on/off control of a flag. It only shows state: the row around it is
/// what is clicked.
pub(crate) fn switch(on: bool, c: Chrome) -> Div {
    div()
        .flex()
        .items_center()
        .w(px(36.))
        .h(px(20.))
        .px(px(2.))
        .rounded_full()
        .border_1()
        .border_color(rgb(if on { c.accent } else { c.border }))
        .bg(rgb(if on {
            c.accent
        } else {
            mix(c.bar, c.text, 0.12)
        }))
        .when(on, |d| d.justify_end())
        .child(
            div()
                .size(px(14.))
                .rounded_full()
                .bg(rgb(if on { c.bg } else { c.muted })),
        )
}

/// A row of options of which one is chosen.
pub(crate) fn segmented(c: Chrome) -> Div {
    div()
        .flex()
        .rounded_md()
        .overflow_hidden()
        .border_1()
        .border_color(rgb(c.border))
        .bg(rgb(c.bg))
}

pub(crate) fn segment(id: &'static str, label: &str, active: bool, c: Chrome) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py(px(5.))
        .cursor_pointer()
        .text_size(px(13.))
        .bg(rgb(if active { c.selected } else { c.bg }))
        .text_color(rgb(if active { c.text } else { c.muted }))
        .hover(move |s| if active { s } else { s.text_color(rgb(c.text)) })
        .child(label.to_owned())
}

pub(crate) fn stepper_button(
    id: &'static str,
    label: &str,
    enabled: bool,
    c: Chrome,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.))
        .rounded_md()
        .text_size(px(15.))
        .border_1()
        .border_color(rgb(c.border))
        .bg(rgb(c.bg))
        .text_color(rgb(if enabled { c.text } else { c.muted }))
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.border_color(rgb(c.accent)))
        })
        .when(!enabled, |d| d.opacity(0.5))
        .child(label.to_owned())
}

/// The value between the buttons of a stepper.
pub(crate) fn stepper_value(text: String, width: f32) -> Div {
    div()
        .min_w(px(width))
        .flex()
        .justify_center()
        .text_size(px(13.))
        .child(text)
}

pub(crate) fn error_note(message: &str, c: Chrome) -> Div {
    div()
        .px_3()
        .py_2()
        .rounded_md()
        .bg(rgb(c.bar))
        .border_1()
        .border_color(rgb(ERROR_COLOR))
        .text_size(px(12.))
        .text_color(rgb(ERROR_COLOR))
        .child(message.to_owned())
}

pub(crate) const ERROR_COLOR: u32 = 0xd7786c;

/// `10000` as `10,000`.
pub(crate) fn group_digits(value: usize) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
