use crate::*;

pub(crate) struct PasteDialog {
    pub(crate) source: Entity<View>,
    pub(crate) editor: Entity<gpui_component::input::InputState>,
    pub(crate) error: Option<String>,
}

impl Root {
    pub(crate) fn close_paste_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.paste_dialog = None;
        self.focus_active(window, cx);
        cx.notify();
    }

    pub(crate) fn confirm_paste(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
                view.write_input(bytes);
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
}
