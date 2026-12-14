use super::*;
use gpui::AnyElement;

impl Root {
    pub(crate) fn reset_settings_ui(&mut self) {
        self.ui.reset();
    }

    pub(crate) fn render_settings(
        &mut self,
        c: Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut nav = div().flex().flex_col().gap(px(2.));
        for (id, label, page) in [
            (
                "settings-general",
                t("settings.nav.general"),
                SettingsPage::General,
            ),
            (
                "settings-appearance",
                t("settings.nav.appearance"),
                SettingsPage::Appearance,
            ),
            (
                "settings-terminal",
                t("settings.nav.terminal"),
                SettingsPage::Terminal,
            ),
            (
                "settings-shortcuts",
                t("settings.nav.shortcuts"),
                SettingsPage::Shortcuts,
            ),
            (
                "settings-about",
                t("settings.nav.about"),
                SettingsPage::About,
            ),
        ] {
            let active = self.settings_page == page;
            nav = nav.child(
                div()
                    .id(id)
                    .px_3()
                    .py(px(7.))
                    .rounded_md()
                    .cursor_pointer()
                    .text_size(px(13.))
                    .bg(rgb(if active { c.selected } else { c.bg }))
                    .text_color(rgb(if active { c.text } else { c.muted }))
                    .when(!active, |d| {
                        d.hover(move |s| s.bg(rgb(c.bar)).text_color(rgb(c.text)))
                    })
                    .child(label)
                    .on_click(cx.listener(move |root, _, _, cx| {
                        root.settings_page = page;
                        root.ui.capturing = None;
                        root.ui.message = None;
                        cx.notify();
                    })),
            );
        }
        let sidebar = div()
            .w(px(216.))
            .flex_none()
            .flex()
            .flex_col()
            .gap_4()
            .px_3()
            .py_5()
            .border_r_1()
            .border_color(rgb(c.border))
            .child(
                div()
                    .px_3()
                    .text_size(px(15.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(t("settings.title")),
            )
            .child(nav)
            .child(div().flex_1())
            .child(
                div()
                    .px_3()
                    .text_size(px(11.))
                    .text_color(rgb(c.muted))
                    .child(t("settings.saved")),
            )
            .child(
                div()
                    .id("settings-back")
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py(px(7.))
                    .rounded_md()
                    .cursor_pointer()
                    .text_size(px(13.))
                    .border_1()
                    .border_color(rgb(c.border))
                    .bg(rgb(c.bar))
                    .hover(move |s| s.border_color(rgb(c.accent)))
                    .child(t("settings.back"))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgb(c.muted))
                            .child(t("settings.back.hint")),
                    )
                    .on_click(cx.listener(|root, _, window, cx| root.toggle_settings(window, cx))),
            );

        let (title, help) = match self.settings_page {
            SettingsPage::General => (
                t("settings.page.general"),
                Some(t("settings.page.general.help")),
            ),
            SettingsPage::Appearance => (
                t("settings.page.appearance"),
                Some(t("settings.page.appearance.help")),
            ),
            SettingsPage::Terminal => (
                t("settings.page.terminal"),
                Some(t("settings.page.terminal.help")),
            ),
            SettingsPage::Shortcuts => (t("shortcuts.title"), Some(t("shortcuts.help"))),
            SettingsPage::About => (t("settings.page.about"), None),
        };
        let editing =
            self.settings_page == SettingsPage::Appearance && self.ui.theme_editor.is_some();
        let body = match self.settings_page {
            SettingsPage::Appearance if editing => self.render_theme_editor(c, window, cx),
            SettingsPage::General => self.render_general_page(c, cx),
            SettingsPage::Appearance => self.render_theme_page(c, window, cx),
            SettingsPage::Terminal => self.render_terminal_page(c, cx),
            SettingsPage::Shortcuts => self.render_shortcuts_page(c, cx),
            SettingsPage::About => self.render_about_page(c, cx),
        };
        // Nothing in the page may shrink: the scroll container gives the page all the
        // height it needs, and a card (it clips its content) would otherwise be
        // squeezed into the visible height and cut off the end of a long page.
        let mut column = div()
            .w_full()
            .max_w(px(760.))
            .flex()
            .flex_col()
            .flex_none()
            .gap_6();
        if !editing {
            column = column.child(page_header(title, help, c).flex_none());
        }
        column = column.child(div().flex_none().child(body));
        if let Some(error) = &self.error {
            column = column.child(error_note(error, c));
        }
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .child(sidebar)
            .child(
                div()
                    .id("settings-page")
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .w_full()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .px_10()
                            .py_8()
                            .child(column),
                    ),
            )
            .into_any_element()
    }
}
