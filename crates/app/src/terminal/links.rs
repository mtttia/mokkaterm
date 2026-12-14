//! Following links in the output: Cmd-click (Ctrl-click on Linux) opens the web or mail
//! address under the pointer. While the modifier is held the link is underlined and its
//! real target is shown, because the text of an explicit link may say something else.

use crate::*;
use mokkaterm_terminal::Link;

/// Longest address that is followed, in bytes.
const MAX_URI_BYTES: usize = 4096;

/// The address to open for `uri`, or `None` when it must not be followed.
///
/// Only web and mail addresses are opened. Programs choose what a link leads to, and
/// other schemes (`file:`, application handlers, `javascript:`…) could start programs or
/// reach data on this machine.
pub(crate) fn followable_uri(uri: &str) -> Option<&str> {
    if uri.len() > MAX_URI_BYTES || uri.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let (scheme, rest) = uri.split_once(':')?;
    let allowed = ["http", "https", "mailto"]
        .iter()
        .any(|allowed| scheme.eq_ignore_ascii_case(allowed));
    (allowed && !rest.is_empty()).then_some(uri)
}

/// The modifier that turns a click into following a link.
pub(crate) fn link_modifier(modifiers: gpui::Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.platform
    } else {
        modifiers.control
    }
}

impl View {
    /// The link at the pointer that may be followed, if the modifier is held.
    fn followable_link_at(&self, position: gpui::Point<gpui::Pixels>) -> Option<Link> {
        let link = self.terminal.link_at(self.point_for_mouse(position))?;
        followable_uri(&link.uri)?;
        Some(link)
    }

    /// Follow the link under a click made with the modifier held. Returns whether there was one.
    pub(crate) fn open_link_at(
        &mut self,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(link) = self.followable_link_at(position) else {
            return false;
        };
        cx.open_url(&link.uri);
        true
    }

    /// Underline the link under the pointer while the modifier is held, and forget it otherwise.
    pub(crate) fn update_hover_link(&mut self, cx: &mut Context<Self>) {
        let link = match self.last_mouse {
            Some(position) if self.link_modifier_held && !self.selecting => {
                self.followable_link_at(position)
            }
            _ => None,
        };
        if link != self.hover_link {
            self.terminal
                .set_link_highlight(link.as_ref().map(|l| (l.start, l.end)));
            self.hover_link = link;
            cx.notify();
        }
    }

    /// Look the link under the pointer up again: output or scrolling moved the text.
    pub(crate) fn refresh_hover_link(&mut self, cx: &mut Context<Self>) {
        if self.hover_link.is_some() {
            self.terminal.set_link_highlight(None);
            self.hover_link = None;
            self.update_hover_link(cx);
        }
    }

    pub(crate) fn modifiers_changed(&mut self, modifiers: gpui::Modifiers, cx: &mut Context<Self>) {
        self.link_modifier_held = link_modifier(modifiers);
        self.update_hover_link(cx);
    }

    /// The target of the link under the pointer, in the corner of the pane.
    pub(crate) fn render_link_target(&self) -> Option<gpui::AnyElement> {
        let link = self.hover_link.as_ref()?;
        let Chrome {
            bar, text, border, ..
        } = terminal_palette(self.system_theme, &self.preferences).chrome();
        Some(
            div()
                .absolute()
                .bottom(px(6.))
                .left(px(8.))
                .max_w(gpui::relative(0.8))
                .px_2()
                .py_1()
                .rounded_md()
                .border_1()
                .border_color(rgb(border))
                .bg(rgb(bar))
                .text_color(rgb(text))
                .text_size(px(12.))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(link.uri.clone())
                .into_any_element(),
        )
    }
}
