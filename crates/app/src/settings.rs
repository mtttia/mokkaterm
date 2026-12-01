//! Settings: a theme page (mode, preferred light and dark themes, theme editor)
//! and a shortcut page (list, search, rebinding).
use super::*;
use gpui::{
    AnyElement, Bounds, Div, Pixels, SharedString, Stateful, linear_color_stop, linear_gradient,
};
use gpui_component::input::{Input, InputEvent, InputState};
use mokkaterm_config::{
    CustomTheme, format_hex_color, parse_hex_color, shortcuts as keymap, theme_id,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SettingsPage {
    Theme,
    Shortcuts,
    About,
}

#[derive(Clone, Copy)]
pub(crate) struct ColorDrag {
    field: usize,
    channel: usize,
    bounds: Bounds<Pixels>,
}

pub(crate) struct ThemeEditor {
    /// Id of the custom theme being edited; `None` for a new theme.
    original: Option<String>,
    name: Entity<InputState>,
    variant: ThemeVariant,
    colors: [u32; 9],
    /// Hue, saturation and lightness of each colour, kept apart so a slider
    /// at 0 or 100% does not lose the hue.
    hsl: [(f32, f32, f32); 9],
    hex: Vec<Entity<InputState>>,
    open: Option<usize>,
    error: Option<String>,
}

pub(crate) struct SettingsState {
    pub(crate) theme_editor: Option<ThemeEditor>,
    color_drag: Option<ColorDrag>,
    search: Entity<InputState>,
    capturing: Option<&'static str>,
    message: Option<String>,
}

impl SettingsState {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Root>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t("shortcuts.search")));
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        Self {
            theme_editor: None,
            color_drag: None,
            search,
            capturing: None,
            message: None,
        }
    }
    fn reset(&mut self) {
        self.theme_editor = None;
        self.color_drag = None;
        self.capturing = None;
        self.message = None;
    }
}

pub(crate) fn rgb_to_hsl(color: u32) -> (f32, f32, f32) {
    let r = ((color >> 16) & 0xff) as f32 / 255.;
    let g = ((color >> 8) & 0xff) as f32 / 255.;
    let b = (color & 0xff) as f32 / 255.;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.;
    let d = max - min;
    if d < 1e-6 {
        return (0., 0., l);
    }
    let s = d / (1. - (2. * l - 1.).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.)
    } else if max == g {
        (b - r) / d + 2.
    } else {
        (r - g) / d + 4.
    } * 60.;
    (h, s.clamp(0., 1.), l)
}

pub(crate) fn hsl_to_rgb(h: f32, s: f32, l: f32) -> u32 {
    let (s, l) = (s.clamp(0., 1.), l.clamp(0., 1.));
    let c = (1. - (2. * l - 1.).abs()) * s;
    let h6 = (h.rem_euclid(360.)) / 60.;
    let x = c * (1. - (h6 % 2. - 1.).abs());
    let (r, g, b) = match h6 as u32 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let m = l - c / 2.;
    let to = |v: f32| ((v + m) * 255.).round().clamp(0., 255.) as u32;
    to(r) << 16 | to(g) << 8 | to(b)
}

fn parse_color_input(text: &str) -> Option<u32> {
    let text = text.trim();
    let with_hash = if text.starts_with('#') {
        text.to_owned()
    } else {
        format!("#{text}")
    };
    parse_hex_color(&with_hash)
}

pub(crate) enum EditorSource {
    New,
    Edit(String),
    Duplicate(ThemeVariant, String),
}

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

fn small_button(id: impl Into<gpui::ElementId>, label: &str, c: Chrome) -> Stateful<Div> {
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

pub(crate) fn heading(title: &str, help: &str, c: Chrome) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .pt_3()
        .child(div().text_size(px(16.)).child(title.to_owned()))
        .child(
            div()
                .text_size(px(13.))
                .text_color(rgb(c.muted))
                .child(help.to_owned()),
        )
}

impl Root {
    // ----- component theme ---------------------------------------------------

    /// Make the `gpui-component` widgets (text inputs) follow the active theme.
    pub(crate) fn sync_component_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = resolved_theme(self.preferences.appearance.theme, window.appearance());
        let palette = terminal_palette(theme, &self.preferences);
        let mode = if variant_of(theme) == ThemeVariant::Light {
            gpui_component::ThemeMode::Light
        } else {
            gpui_component::ThemeMode::Dark
        };
        gpui_component::Theme::change(mode, Some(window), cx);
        let colors = &mut gpui_component::Theme::global_mut(cx).colors;
        // The component root paints its background: keep it transparent so the
        // terminal background opacity still works.
        colors.background = gpui::transparent_black();
        colors.foreground = rgb(palette.foreground).into();
        colors.muted_foreground = rgb(palette.muted).into();
        colors.border = rgb(palette.border).into();
        colors.input = rgb(palette.border).into();
        colors.caret = rgb(palette.accent).into();
        colors.primary = rgb(palette.accent).into();
        colors.ring = rgb(palette.accent).into();
        let mut selection: gpui::Hsla = rgb(palette.accent).into();
        selection.a = 0.35;
        colors.selection = selection;
    }

    /// Copy appearance, themes and bindings into every terminal view.
    pub(crate) fn sync_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let resolved = resolved_theme(self.preferences.appearance.theme, window.appearance());
        let bindings = self.bindings.clone();
        for tab in &self.tabs {
            for view in tab.panes.values() {
                view.update(cx, |view, cx| {
                    view.preferences.appearance = self.preferences.appearance.clone();
                    view.preferences.themes = self.preferences.themes.clone();
                    view.system_theme = resolved;
                    view.bindings = bindings.clone();
                    cx.notify();
                });
            }
        }
        self.sync_component_theme(window, cx);
    }

    pub(crate) fn set_theme(&mut self, theme: Theme, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences.appearance.theme = theme;
        self.sync_views(window, cx);
        self.save_preferences(window, cx);
    }

    pub(crate) fn select_theme(
        &mut self,
        variant: ThemeVariant,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match variant {
            ThemeVariant::Light => self.preferences.appearance.light_palette = id.into(),
            ThemeVariant::Dark => self.preferences.appearance.dark_palette = id.into(),
        }
        self.sync_views(window, cx);
        self.save_preferences(window, cx);
    }

    // ----- theme editor ------------------------------------------------------

    pub(crate) fn open_theme_editor(
        &mut self,
        source: EditorSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (original, variant, name, colors) = match source {
            EditorSource::New => {
                let theme = resolved_theme(self.preferences.appearance.theme, window.appearance());
                let variant = variant_of(theme);
                let base = terminal_palette(theme, &self.preferences);
                (
                    None,
                    variant,
                    t("editor.default_name").to_owned(),
                    base.fields(),
                )
            }
            EditorSource::Edit(id) => match self.preferences.themes.get(&id) {
                Some(t) => (
                    Some(id.clone()),
                    t.mode,
                    t.name.clone(),
                    Palette::custom(t).fields(),
                ),
                None => return,
            },
            EditorSource::Duplicate(variant, id) => {
                match theme_entries(&self.preferences, variant)
                    .into_iter()
                    .find(|e| e.id == id)
                {
                    Some(e) => (
                        None,
                        variant,
                        tr("editor.copy_name", &[("name", &e.name)]),
                        e.palette.fields(),
                    ),
                    None => return,
                }
            }
        };
        let name_input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t("editor.name_placeholder"))
                .default_value(name)
        });
        let hex: Vec<Entity<InputState>> = colors
            .iter()
            .enumerate()
            .map(|(index, color)| {
                let input = cx
                    .new(|cx| InputState::new(window, cx).default_value(format_hex_color(*color)));
                cx.subscribe_in(
                    &input,
                    window,
                    move |root, input, event: &InputEvent, _window, cx| {
                        if matches!(event, InputEvent::Change) {
                            let text = input.read(cx).value().to_string();
                            root.hex_changed(index, &text, cx);
                        }
                    },
                )
                .detach();
                input
            })
            .collect();
        self.ui.theme_editor = Some(ThemeEditor {
            original,
            name: name_input,
            variant,
            hsl: colors.map(rgb_to_hsl),
            colors,
            hex,
            open: None,
            error: None,
        });
        self.ui.message = None;
        cx.notify();
    }

    pub(crate) fn close_theme_editor(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        self.ui.theme_editor = None;
        self.ui.color_drag = None;
        cx.notify();
    }

    fn hex_changed(&mut self, index: usize, text: &str, cx: &mut Context<Self>) {
        let Some(editor) = self.ui.theme_editor.as_mut() else {
            return;
        };
        if let Some(color) = parse_color_input(text)
            && color != editor.colors[index]
        {
            editor.colors[index] = color;
            editor.hsl[index] = rgb_to_hsl(color);
            cx.notify();
        }
    }

    fn set_hsl(
        &mut self,
        index: usize,
        hsl: (f32, f32, f32),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.ui.theme_editor.as_mut() else {
            return;
        };
        let color = hsl_to_rgb(hsl.0, hsl.1, hsl.2);
        editor.hsl[index] = hsl;
        if editor.colors[index] != color {
            editor.colors[index] = color;
            let input = editor.hex[index].clone();
            input.update(cx, |state, cx| {
                state.set_value(format_hex_color(color), window, cx)
            });
        }
        cx.notify();
    }

    pub(crate) fn color_from_pointer(
        &mut self,
        x: gpui::Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.ui.color_drag else {
            return;
        };
        let width = f32::from(drag.bounds.size.width);
        let Some(editor) = self.ui.theme_editor.as_ref() else {
            return;
        };
        if width <= 0. {
            return;
        }
        let fraction = (f32::from(x - drag.bounds.origin.x) / width).clamp(0., 1.);
        let (mut h, mut s, mut l) = editor.hsl[drag.field];
        match drag.channel {
            0 => h = fraction * 360.,
            1 => s = fraction,
            _ => l = fraction,
        }
        self.set_hsl(drag.field, (h, s, l), window, cx);
    }

    fn save_theme_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.ui.theme_editor.as_ref() else {
            return;
        };
        let name = editor.name.read(cx).value().trim().to_owned();
        let fail = |root: &mut Root, message: &str, cx: &mut Context<Root>| {
            if let Some(editor) = root.ui.theme_editor.as_mut() {
                editor.error = Some(message.to_owned());
            }
            cx.notify();
        };
        if name.is_empty() {
            return fail(self, t("editor.error.empty_name"), cx);
        }
        let Some(base_id) = theme_id(&name) else {
            return fail(self, t("editor.error.bad_name"), cx);
        };
        let original = editor.original.clone();
        let variant = editor.variant;
        let colors = editor.colors;
        let id = match &original {
            Some(id) => id.clone(),
            None => {
                let taken = |id: &str| {
                    DARK_PALETTES.iter().any(|b| b.id == id)
                        || LIGHT_PALETTES.iter().any(|b| b.id == id)
                        || self.preferences.themes.contains_key(id)
                };
                let mut id = base_id.clone();
                let mut n = 2;
                while taken(&id) {
                    id = format!("{base_id}-{n}");
                    n += 1;
                }
                id
            }
        };
        let hex: Vec<String> = colors.iter().map(|c| format_hex_color(*c)).collect();
        let theme = CustomTheme {
            name,
            mode: variant,
            background: hex[0].clone(),
            foreground: hex[1].clone(),
            cursor: hex[2].clone(),
            window: hex[3].clone(),
            bar: hex[4].clone(),
            muted: hex[5].clone(),
            selected: hex[6].clone(),
            accent: hex[7].clone(),
            border: hex[8].clone(),
        };
        let backup = self.preferences.clone();
        self.preferences.themes.insert(id.clone(), theme);
        // A theme moved to the other family cannot stay the preferred one of the old.
        if variant == ThemeVariant::Light && self.preferences.appearance.dark_palette == id {
            self.preferences.appearance.dark_palette = DARK_PALETTES[0].id.into();
        }
        if variant == ThemeVariant::Dark && self.preferences.appearance.light_palette == id {
            self.preferences.appearance.light_palette = LIGHT_PALETTES[0].id.into();
        }
        match variant {
            ThemeVariant::Light => self.preferences.appearance.light_palette = id,
            ThemeVariant::Dark => self.preferences.appearance.dark_palette = id,
        }
        self.preferences.appearance.theme = match variant {
            ThemeVariant::Light => Theme::Light,
            ThemeVariant::Dark => Theme::Dark,
        };
        if let Err(error) = self.preferences.validate() {
            self.preferences = backup;
            return fail(self, &format!("{error:#}"), cx);
        }
        self.ui.theme_editor = None;
        self.sync_views(window, cx);
        self.save_preferences(window, cx);
    }

    fn delete_theme(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.preferences.themes.remove(id).is_none() {
            return;
        }
        if self.preferences.appearance.dark_palette == id {
            self.preferences.appearance.dark_palette = DARK_PALETTES[0].id.into();
        }
        if self.preferences.appearance.light_palette == id {
            self.preferences.appearance.light_palette = LIGHT_PALETTES[0].id.into();
        }
        self.sync_views(window, cx);
        self.save_preferences(window, cx);
    }

    // ----- shortcuts ---------------------------------------------------------

    fn rebuild_bindings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.bindings = std::rc::Rc::new(Bindings::new(&self.preferences));
        self.sync_views(window, cx);
        self.save_preferences(window, cx);
    }

    fn start_capture(&mut self, id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.ui.capturing = Some(id);
        self.ui.message = None;
        self.focus.focus(window);
        cx.notify();
    }

    /// Record the next key press as the shortcut being edited. Returns whether
    /// the key press was consumed.
    pub(crate) fn capture_shortcut(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(id) = self.ui.capturing else {
            return false;
        };
        let key = &event.keystroke;
        if key.key == "escape" && !key.modifiers.modified() {
            self.ui.capturing = None;
            cx.notify();
            return true;
        }
        let mac = cfg!(target_os = "macos");
        let Some(chord) = bindings::chord_from_keystroke(key) else {
            self.ui.message = Some(t("shortcuts.error.unsupported_key").into());
            cx.notify();
            return true;
        };
        if !chord.is_valid_binding() {
            self.ui.message = Some(
                if mac {
                    t("shortcuts.error.needs_modifier.mac")
                } else {
                    t("shortcuts.error.needs_modifier.other")
                }
                .into(),
            );
            cx.notify();
            return true;
        }
        if let Some(other) = keymap::conflict(&self.preferences.shortcuts, mac, id, &chord) {
            self.ui.message = Some(tr(
                "shortcuts.error.conflict",
                &[
                    ("keys", &chord.display(mac)),
                    ("action", t(&format!("action.{}", other.id))),
                ],
            ));
            cx.notify();
            return true;
        }
        let spec = keymap::action(id);
        let is_default = spec.is_some_and(|s| s.defaults(mac) == vec![chord.clone()]);
        if is_default {
            self.preferences.shortcuts.remove(id);
        } else {
            self.preferences
                .shortcuts
                .insert(id.into(), chord.to_config());
        }
        self.ui.capturing = None;
        self.ui.message = None;
        self.rebuild_bindings(window, cx);
        true
    }

    fn reset_shortcut(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.preferences.shortcuts.remove(id).is_some() {
            self.ui.message = None;
            self.rebuild_bindings(window, cx);
        }
    }

    fn reset_all_shortcuts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.preferences.shortcuts.is_empty() {
            self.preferences.shortcuts.clear();
            self.ui.message = None;
            self.ui.capturing = None;
            self.rebuild_bindings(window, cx);
        }
    }

    pub(crate) fn reset_settings_ui(&mut self) {
        self.ui.reset();
    }

    pub(crate) fn end_drag(&mut self) {
        self.opacity_drag = None;
        self.ui.color_drag = None;
    }

    // ----- rendering ---------------------------------------------------------

    pub(crate) fn render_settings(
        &mut self,
        c: Chrome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut tabs = div().flex().items_center().gap_6();
        for (id, label, page) in [
            (
                "settings-theme",
                t("settings.tab.theme"),
                SettingsPage::Theme,
            ),
            (
                "settings-shortcuts",
                t("settings.tab.shortcuts"),
                SettingsPage::Shortcuts,
            ),
            (
                "settings-about",
                t("settings.tab.about"),
                SettingsPage::About,
            ),
        ] {
            let active = self.settings_page == page;
            tabs = tabs.child(
                div()
                    .id(id)
                    .flex()
                    .flex_col()
                    .cursor_pointer()
                    .text_color(rgb(if active { c.text } else { c.muted }))
                    .child(div().pb_3().child(label))
                    .child(
                        div()
                            .h(px(2.))
                            .w_full()
                            .bg(rgb(if active { c.accent } else { c.bg })),
                    )
                    .on_click(cx.listener(move |root, _, window, cx| {
                        root.settings_page = page;
                        root.ui.capturing = None;
                        root.ui.message = None;
                        let _ = window;
                        cx.notify();
                    })),
            );
        }
        let mut page = div()
            .id("settings-page")
            .flex_1()
            .overflow_y_scroll()
            .px_8()
            .py_6()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_size(px(24.)).child(t("settings.title")))
            .child(
                div()
                    .text_size(px(13.))
                    .text_color(rgb(c.muted))
                    .child(t("settings.subtitle")),
            )
            .child(
                div()
                    .pt_3()
                    .border_b_1()
                    .border_color(rgb(c.border))
                    .child(tabs),
            );
        page = match self.settings_page {
            SettingsPage::Theme if self.ui.theme_editor.is_some() => {
                page.child(self.render_theme_editor(c, window, cx))
            }
            SettingsPage::Theme => page.child(self.render_theme_page(c, window, cx)),
            SettingsPage::Shortcuts => page.child(self.render_shortcuts_page(c, cx)),
            SettingsPage::About => page.child(self.render_about_page(c, cx)),
        };
        page = page.child(
            div()
                .pt_3()
                .text_size(px(12.))
                .text_color(rgb(c.muted))
                .child(if self.ui.theme_editor.is_some() {
                    t("settings.footer.editor")
                } else {
                    t("settings.footer.back")
                }),
        );
        if let Some(error) = &self.error {
            page = page.child(div().text_color(rgb(0xd7786c)).child(error.clone()));
        }
        page.into_any_element()
    }

    fn theme_card(
        &self,
        variant: ThemeVariant,
        entry: &ThemeEntry,
        active: bool,
        c: Chrome,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = entry.palette;
        let id = entry.id.clone();
        let family = if variant == ThemeVariant::Light {
            "light"
        } else {
            "dark"
        };
        div()
            .id(SharedString::from(format!(
                "theme-card-{family}-{}",
                entry.id
            )))
            .w(px(150.))
            .p_2()
            .rounded_md()
            .cursor_pointer()
            .bg(rgb(c.bar))
            .border_1()
            .border_color(rgb(if active { c.accent } else { c.border }))
            .child(
                div()
                    .h(px(60.))
                    .rounded_md()
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .h(px(10.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap_1()
                            .px_2()
                            .bg(rgb(p.bar))
                            .child(div().w(px(18.)).h(px(3.)).rounded_full().bg(rgb(p.accent)))
                            .child(div().w(px(18.)).h(px(3.)).rounded_full().bg(rgb(p.border))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .px_3()
                            .pt_1()
                            .bg(rgb(p.background))
                            .text_color(rgb(p.cursor))
                            .child("❯  _"),
                    ),
            )
            .child(
                div()
                    .px_1()
                    .pt_2()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_color(rgb(if active { c.text } else { c.muted }))
                    .child(entry.name.clone())
                    .when(!entry.builtin, |row| {
                        row.child(
                            div()
                                .text_size(px(10.))
                                .text_color(rgb(c.accent))
                                .child(t("theme.card.custom")),
                        )
                    }),
            )
            .on_click(
                cx.listener(move |root, _, window, cx| root.select_theme(variant, &id, window, cx)),
            )
    }

    fn render_theme_page(
        &mut self,
        c: Chrome,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut page = div().flex().flex_col().gap_4();
        // Mode.
        page = page
            .child(heading(t("theme.mode.title"), t("theme.mode.help"), c))
            .child({
                let mut modes = div().flex().flex_wrap().gap_2();
                for (id, label, mode) in [
                    ("mode-system", t("theme.mode.system"), Theme::System),
                    ("mode-light", t("theme.mode.light"), Theme::Light),
                    ("mode-dark", t("theme.mode.dark"), Theme::Dark),
                ] {
                    let active = self.preferences.appearance.theme == mode;
                    modes = modes.child(
                        div()
                            .id(id)
                            .px_4()
                            .py_3()
                            .rounded_md()
                            .cursor_pointer()
                            .bg(rgb(if active { c.selected } else { c.bar }))
                            .border_1()
                            .border_color(rgb(if active { c.accent } else { c.border }))
                            .text_color(rgb(if active { c.text } else { c.muted }))
                            .child(label)
                            .on_click(cx.listener(move |root, _, window, cx| {
                                root.set_theme(mode, window, cx)
                            })),
                    );
                }
                modes
            });
        // Preferred light and dark themes.
        for (title, help, variant) in [
            (
                t("theme.light.title"),
                t("theme.light.help"),
                ThemeVariant::Light,
            ),
            (
                t("theme.dark.title"),
                t("theme.dark.help"),
                ThemeVariant::Dark,
            ),
        ] {
            let chosen = selected_theme_id(&self.preferences, variant).to_owned();
            let mut cards = div().flex().flex_wrap().gap_3();
            for entry in theme_entries(&self.preferences, variant) {
                let active = entry.id == chosen;
                cards = cards.child(self.theme_card(variant, &entry, active, c, cx));
            }
            page = page.child(heading(title, help, c)).child(cards);
        }
        // Opacity.
        page = page
            .child(heading(
                t("theme.opacity.title"),
                t("theme.opacity.help"),
                c,
            ))
            .child(self.render_opacity(c, cx));
        // Theme editor entry points.
        page = page
            .child(heading(t("theme.editor.title"), t("theme.editor.help"), c))
            .child(div().flex().child(
                button("theme-new", t("theme.editor.new"), true, c).on_click(cx.listener(
                    |root, _, window, cx| root.open_theme_editor(EditorSource::New, window, cx),
                )),
            ));
        for variant in [ThemeVariant::Light, ThemeVariant::Dark] {
            for entry in theme_entries(&self.preferences, variant) {
                page = page.child(self.theme_row(variant, &entry, c, cx));
            }
        }
        page.child(
            div()
                .pt_2()
                .text_size(px(12.))
                .text_color(rgb(c.muted))
                .child(t("theme.saved_note")),
        )
    }

    fn theme_row(
        &self,
        variant: ThemeVariant,
        entry: &ThemeEntry,
        c: Chrome,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = entry.palette;
        let family = if variant == ThemeVariant::Light {
            "light"
        } else {
            "dark"
        };
        let key = format!("{family}-{}", entry.id);
        let (id_edit, id_dup, id_del) = (entry.id.clone(), entry.id.clone(), entry.id.clone());
        let mut swatches = div()
            .flex()
            .rounded_md()
            .overflow_hidden()
            .border_1()
            .border_color(rgb(c.border));
        for color in [p.background, p.bar, p.accent, p.foreground] {
            swatches = swatches.child(div().w(px(18.)).h(px(24.)).bg(rgb(color)));
        }
        let mut actions = div().flex().gap_2().child(
            small_button(
                SharedString::from(format!("dup-{key}")),
                t("theme.row.duplicate"),
                c,
            )
            .on_click(cx.listener(move |root, _, window, cx| {
                root.open_theme_editor(EditorSource::Duplicate(variant, id_dup.clone()), window, cx)
            })),
        );
        if !entry.builtin {
            actions = actions
                .child(
                    small_button(
                        SharedString::from(format!("edit-{key}")),
                        t("theme.row.edit"),
                        c,
                    )
                    .on_click(cx.listener(move |root, _, window, cx| {
                        root.open_theme_editor(EditorSource::Edit(id_edit.clone()), window, cx)
                    })),
                )
                .child(
                    small_button(
                        SharedString::from(format!("del-{key}")),
                        t("theme.row.delete"),
                        c,
                    )
                    .on_click(cx.listener(move |root, _, window, cx| {
                        root.delete_theme(&id_del, window, cx)
                    })),
                );
        }
        div()
            .id(SharedString::from(format!("row-{key}")))
            .flex()
            .items_center()
            .gap_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(c.border))
            .child(swatches)
            .child(div().flex_1().child(entry.name.clone()))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(c.muted))
                    .child(format!(
                        "{} · {}",
                        if variant == ThemeVariant::Light {
                            t("theme.row.light")
                        } else {
                            t("theme.row.dark")
                        },
                        if entry.builtin {
                            t("theme.row.builtin")
                        } else {
                            t("theme.row.custom")
                        }
                    )),
            )
            .child(actions)
    }

    fn render_opacity(&mut self, c: Chrome, cx: &mut Context<Self>) -> Div {
        let opacity = self.preferences.appearance.background_opacity;
        let fraction = ((opacity - 0.5) / 0.5).clamp(0., 1.);
        let bounds = std::rc::Rc::new(std::cell::Cell::new(None));
        let measured = bounds.clone();
        let slider = div()
            .id("background-opacity")
            .relative()
            .w(px(260.))
            .max_w_full()
            .h(px(32.))
            .cursor_pointer()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(13.))
                    .h(px(6.))
                    .rounded_full()
                    .bg(rgb(c.border)),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(13.))
                    .h(px(6.))
                    .w(gpui::relative(fraction))
                    .rounded_full()
                    .bg(rgb(c.accent)),
            )
            .child(
                div()
                    .absolute()
                    .left(gpui::relative(fraction))
                    .top(px(9.))
                    .ml(px(-7.))
                    .size(px(14.))
                    .rounded_full()
                    .bg(rgb(c.accent)),
            )
            .child(
                gpui::canvas(move |area, _, _| measured.set(Some(area)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |root, event: &MouseDownEvent, window, cx| {
                    root.opacity_drag = bounds.get();
                    root.opacity_focused = true;
                    root.focus.focus(window);
                    root.opacity_from_pointer(event.position.x, window, cx);
                }),
            );
        div().flex().items_center().gap_4().child(slider).child(
            div()
                .min_w(px(48.))
                .text_size(px(13.))
                .child(format!("{:.0}%", opacity * 100.)),
        )
    }

    // ----- theme editor ------------------------------------------------------

    fn channel_slider(
        &self,
        field: usize,
        channel: usize,
        label: &str,
        hsl: (f32, f32, f32),
        c: Chrome,
        cx: &mut Context<Self>,
    ) -> Div {
        let (h, s, l) = hsl;
        let fraction = match channel {
            0 => h / 360.,
            1 => s,
            _ => l,
        }
        .clamp(0., 1.);
        let mut track = div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(11.))
            .h(px(10.))
            .rounded_full()
            .overflow_hidden()
            .flex();
        match channel {
            0 => {
                for step in 0..36 {
                    track = track.child(div().flex_1().h_full().bg(rgb(hsl_to_rgb(
                        step as f32 * 10. + 5.,
                        1.,
                        0.5,
                    ))));
                }
            }
            1 => {
                track = track.bg(linear_gradient(
                    90.,
                    linear_color_stop(rgb(hsl_to_rgb(h, 0., l)), 0.),
                    linear_color_stop(rgb(hsl_to_rgb(h, 1., l)), 1.),
                ));
            }
            _ => {
                track = track
                    .child(div().flex_1().h_full().bg(linear_gradient(
                        90.,
                        linear_color_stop(rgb(0x000000), 0.),
                        linear_color_stop(rgb(hsl_to_rgb(h, s, 0.5)), 1.),
                    )))
                    .child(div().flex_1().h_full().bg(linear_gradient(
                        90.,
                        linear_color_stop(rgb(hsl_to_rgb(h, s, 0.5)), 0.),
                        linear_color_stop(rgb(0xffffff), 1.),
                    )));
            }
        }
        let bounds = std::rc::Rc::new(std::cell::Cell::new(None));
        let measured = bounds.clone();
        let slider = div()
            .id(("color-slider", field * 3 + channel))
            .relative()
            .w(px(220.))
            .h(px(32.))
            .cursor_pointer()
            .child(track)
            .child(
                div()
                    .absolute()
                    .left(gpui::relative(fraction))
                    .top(px(8.))
                    .ml(px(-7.))
                    .size(px(16.))
                    .rounded_full()
                    .border_2()
                    .border_color(rgb(0xffffff))
                    .bg(rgb(hsl_to_rgb(h, s, l))),
            )
            .child(
                gpui::canvas(move |area, _, _| measured.set(Some(area)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |root, event: &MouseDownEvent, window, cx| {
                    if let Some(area) = bounds.get() {
                        root.ui.color_drag = Some(ColorDrag {
                            field,
                            channel,
                            bounds: area,
                        });
                        root.color_from_pointer(event.position.x, window, cx);
                    }
                }),
            );
        let value = match channel {
            0 => format!("{:.0}°", h),
            1 => format!("{:.0}%", s * 100.),
            _ => format!("{:.0}%", l * 100.),
        };
        div()
            .flex()
            .items_center()
            .gap_3()
            .child(
                div()
                    .w(px(96.))
                    .text_size(px(12.))
                    .text_color(rgb(c.muted))
                    .child(label.to_owned()),
            )
            .child(slider)
            .child(div().w(px(44.)).text_size(px(12.)).child(value))
    }

    fn render_theme_editor(
        &mut self,
        c: Chrome,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(editor) = self.ui.theme_editor.as_ref() else {
            return div();
        };
        let colors = editor.colors;
        let preview = Palette::from_fields(colors);
        let variant = editor.variant;
        let open = editor.open;
        let name_input = editor.name.clone();
        let error = editor.error.clone();
        let hex_inputs = editor.hex.clone();
        let hsl = editor.hsl;
        let is_new = editor.original.is_none();

        let mut rows = div().flex().flex_col().flex_1().min_w(px(380.));
        for (index, field) in THEME_FIELDS.iter().enumerate() {
            let label = t(&format!("theme_field.{field}"));
            let help = t(&format!("theme_field.{field}.help"));
            let is_open = open == Some(index);
            let swatch = div()
                .id(("color-swatch", index))
                .w(px(40.))
                .h(px(30.))
                .flex_none()
                .rounded_md()
                .cursor_pointer()
                .border_2()
                .border_color(rgb(if is_open { c.accent } else { c.border }))
                .bg(rgb(colors[index]))
                .on_click(cx.listener(move |root, _, _, cx| {
                    if let Some(editor) = root.ui.theme_editor.as_mut() {
                        editor.open = if editor.open == Some(index) {
                            None
                        } else {
                            Some(index)
                        };
                    }
                    cx.notify();
                }));
            let mut row = div()
                .flex()
                .flex_col()
                .gap_2()
                .py_2()
                .border_b_1()
                .border_color(rgb(c.border))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(swatch)
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .child(div().text_size(px(13.)).child(label))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(rgb(c.muted))
                                        .child(help),
                                ),
                        )
                        .child(div().w(px(112.)).child(Input::new(&hex_inputs[index]))),
                );
            if is_open {
                row = row.child(
                    div()
                        .flex()
                        .flex_col()
                        .pl(px(52.))
                        .child(self.channel_slider(index, 0, t("editor.hue"), hsl[index], c, cx))
                        .child(self.channel_slider(
                            index,
                            1,
                            t("editor.saturation"),
                            hsl[index],
                            c,
                            cx,
                        ))
                        .child(self.channel_slider(
                            index,
                            2,
                            t("editor.lightness"),
                            hsl[index],
                            c,
                            cx,
                        )),
                );
            }
            rows = rows.child(row);
        }

        // Live preview.
        let sample = div()
            .w(px(300.))
            .h(px(200.))
            .flex_none()
            .rounded_md()
            .overflow_hidden()
            .border_1()
            .border_color(rgb(preview.border))
            .bg(rgb(preview.window))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(26.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_3()
                    .bg(rgb(preview.bar))
                    .text_size(px(11.))
                    .child(
                        div()
                            .text_color(rgb(preview.foreground))
                            .child("Terminal 1"),
                    )
                    .child(div().text_color(rgb(preview.muted)).child("Terminal 2"))
                    .child(div().ml_auto().text_color(rgb(preview.accent)).child("+")),
            )
            .child(
                div()
                    .h(px(2.))
                    .w(px(72.))
                    .ml(px(8.))
                    .bg(rgb(preview.accent)),
            )
            .child(
                div()
                    .flex_1()
                    .px_3()
                    .py_2()
                    .bg(rgb(preview.background))
                    .text_size(px(12.))
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_color(rgb(preview.foreground))
                            .child("~ % ls -la"),
                    )
                    .child(
                        div()
                            .text_color(rgb(preview.muted))
                            .child(t("editor.sample.secondary")),
                    )
                    .child(
                        div()
                            .bg(rgb(preview.selected))
                            .text_color(rgb(preview.foreground))
                            .child(t("editor.sample.selected")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_color(rgb(preview.foreground)).child("~ %"))
                            .child(div().w(px(7.)).h(px(14.)).bg(rgb(preview.cursor))),
                    ),
            )
            .child(
                div()
                    .h(px(20.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px_3()
                    .gap_2()
                    .bg(rgb(preview.bar))
                    .text_size(px(10.))
                    .child(div().text_color(rgb(preview.accent)).child("⌥ T"))
                    .child(
                        div()
                            .text_color(rgb(preview.foreground))
                            .child(t("status.tab")),
                    ),
            );

        let mut variant_buttons = div().flex().gap_2();
        for (id, label, value) in [
            ("variant-dark", t("theme.mode.dark"), ThemeVariant::Dark),
            ("variant-light", t("theme.mode.light"), ThemeVariant::Light),
        ] {
            let active = variant == value;
            variant_buttons = variant_buttons.child(
                div()
                    .id(id)
                    .px_4()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .bg(rgb(if active { c.selected } else { c.bar }))
                    .border_1()
                    .border_color(rgb(if active { c.accent } else { c.border }))
                    .text_color(rgb(if active { c.text } else { c.muted }))
                    .child(label)
                    .on_click(cx.listener(move |root, _, _, cx| {
                        if let Some(editor) = root.ui.theme_editor.as_mut() {
                            editor.variant = value;
                        }
                        cx.notify();
                    })),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(small_button("editor-back", t("editor.back"), c).on_click(
                        cx.listener(|root, _, window, cx| root.close_theme_editor(window, cx)),
                    ))
                    .child(div().text_size(px(18.)).child(if is_new {
                        t("editor.title.new")
                    } else {
                        t("editor.title.edit")
                    })),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(c.muted))
                                    .child(t("editor.name")),
                            )
                            .child(div().w(px(260.)).child(Input::new(&name_input))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(rgb(c.muted))
                                    .child(t("editor.family")),
                            )
                            .child(variant_buttons),
                    ),
            )
            .child(
                div().flex().flex_wrap().gap_6().child(rows).child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgb(c.muted))
                                .child(t("editor.preview")),
                        )
                        .child(sample),
                ),
            )
            .when_some(error, |d, message| {
                d.child(div().text_color(rgb(0xd7786c)).child(message))
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(button("editor-save", t("editor.save"), true, c).on_click(
                        cx.listener(|root, _, window, cx| root.save_theme_editor(window, cx)),
                    ))
                    .child(
                        button("editor-cancel", t("editor.cancel"), false, c).on_click(
                            cx.listener(|root, _, window, cx| root.close_theme_editor(window, cx)),
                        ),
                    ),
            )
    }

    // ----- shortcuts page ----------------------------------------------------

    fn render_shortcuts_page(&mut self, c: Chrome, cx: &mut Context<Self>) -> Div {
        let mac = cfg!(target_os = "macos");
        let query = self.ui.search.read(cx).value().trim().to_lowercase();
        let effective = keymap::effective(&self.preferences.shortcuts, mac);

        let mut page = div().flex().flex_col().gap_3();
        page = page
            .child(heading(t("shortcuts.title"), t("shortcuts.help"), c))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .w(px(320.))
                            .child(Input::new(&self.ui.search).cleanable(true)),
                    )
                    .child(
                        small_button("shortcuts-reset-all", t("shortcuts.reset_all"), c).on_click(
                            cx.listener(|root, _, window, cx| root.reset_all_shortcuts(window, cx)),
                        ),
                    ),
            );
        if let Some(message) = &self.ui.message {
            page = page.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .bg(rgb(c.bar))
                    .border_1()
                    .border_color(rgb(0xd7786c))
                    .text_size(px(12.))
                    .text_color(rgb(0xd7786c))
                    .child(message.clone()),
            );
        }
        let mut shown = 0;
        let mut groups: Vec<&str> = Vec::new();
        for (spec, _) in &effective {
            if !groups.contains(&spec.group) {
                groups.push(spec.group);
            }
        }
        for group in groups {
            let mut list = div().flex().flex_col();
            let mut count = 0;
            for (spec, chords) in effective.iter().filter(|(s, _)| s.group == group) {
                let display = chords
                    .iter()
                    .map(|chord| chord.display(mac))
                    .collect::<Vec<_>>()
                    .join("   ·   ");
                let label = t(&format!("action.{}", spec.id));
                let haystack = format!(
                    "{label} {} {display} {}",
                    t(&format!("group.{}", spec.group)),
                    spec.id
                )
                .to_lowercase();
                if !query.is_empty() && !haystack.contains(&query) {
                    continue;
                }
                count += 1;
                let id: &'static str = spec.id;
                let capturing = self.ui.capturing == Some(id);
                let overridden = self.preferences.shortcuts.contains_key(id);
                let pill = div()
                    .id(SharedString::from(format!("shortcut-{id}")))
                    .min_w(px(150.))
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .cursor_pointer()
                    .text_size(px(13.))
                    .flex()
                    .justify_center()
                    .bg(rgb(if capturing { c.selected } else { c.bar }))
                    .border_1()
                    .border_color(rgb(if capturing { c.accent } else { c.border }))
                    .text_color(rgb(if capturing { c.accent } else { c.text }))
                    .child(if capturing {
                        t("shortcuts.capturing").to_owned()
                    } else {
                        display
                    })
                    .on_click(
                        cx.listener(move |root, _, window, cx| root.start_capture(id, window, cx)),
                    );
                let mut row = div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(c.border))
                    .child(div().flex_1().child(label))
                    .child(pill);
                row = row.child(
                    div()
                        .w(px(84.))
                        .flex()
                        .justify_end()
                        .when(overridden, |slot| {
                            slot.child(
                                small_button(
                                    SharedString::from(format!("shortcut-reset-{id}")),
                                    t("shortcuts.reset"),
                                    c,
                                )
                                .on_click(cx.listener(
                                    move |root, _, window, cx| root.reset_shortcut(id, window, cx),
                                )),
                            )
                        }),
                );
                list = list.child(row);
            }
            if count > 0 {
                shown += count;
                page = page
                    .child(
                        div()
                            .pt_3()
                            .text_size(px(15.))
                            .child(t(&format!("group.{group}"))),
                    )
                    .child(list);
            }
        }
        // Fixed shortcuts, for reference.
        let mut fixed = div().flex().flex_col();
        let mut fixed_count = 0;
        for (id, mac_keys, other_keys) in keymap::FIXED {
            let keys = if mac { *mac_keys } else { *other_keys };
            let label = t(&format!("fixed.{id}"));
            let haystack = format!("{label} {keys} {}", t("shortcuts.fixed.title")).to_lowercase();
            if !query.is_empty() && !haystack.contains(&query) {
                continue;
            }
            fixed_count += 1;
            fixed = fixed.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(c.border))
                    .child(div().flex_1().text_color(rgb(c.muted)).child(label))
                    .child(
                        div()
                            .min_w(px(150.))
                            .px_3()
                            .py_2()
                            .flex()
                            .justify_center()
                            .text_size(px(13.))
                            .text_color(rgb(c.muted))
                            .child(keys),
                    )
                    .child(div().w(px(84.))),
            );
        }
        if fixed_count > 0 {
            shown += fixed_count;
            page = page
                .child(
                    div()
                        .pt_3()
                        .text_size(px(15.))
                        .child(t("shortcuts.fixed.title")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(rgb(c.muted))
                        .child(t("shortcuts.fixed.help")),
                )
                .child(fixed);
        }
        if shown == 0 {
            page = page.child(
                div()
                    .py_4()
                    .text_color(rgb(c.muted))
                    .child(t("shortcuts.empty")),
            );
        }
        page
    }
}
