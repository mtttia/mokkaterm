use crate::*;

/// Mark shown next to the name of a tab whose shell is running a process.
/// It appears once with a short arrival (the dot grows and a ring spreads and
/// fades) and then stays still: a perpetual loop would repaint the window at
/// frame rate for as long as a server or build keeps running.
pub(crate) fn busy_mark(
    tab: u64,
    started: u64,
    accent: u32,
    reduce_motion: bool,
) -> gpui::AnyElement {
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

/// Colours of the mark of a finished command: it went well, or it failed.
const FINISHED_OK: u32 = 0x7fb88c;
const FINISHED_FAILED: u32 = 0xd7786c;

/// Mark shown next to the name of a tab where a long command finished out of sight.
pub(crate) fn finished_mark(succeeded: bool) -> gpui::AnyElement {
    div()
        .flex_none()
        .size(px(7.))
        .rounded_full()
        .bg(rgb(if succeeded {
            FINISHED_OK
        } else {
            FINISHED_FAILED
        }))
        .into_any_element()
}
