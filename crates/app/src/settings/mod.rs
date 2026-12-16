//! Settings: a sidebar of pages (general behaviour, appearance with the theme
//! editor, terminal, shortcuts, about). Every row is a title and a help line on
//! the left and its control on the right; rows are grouped into cards.
use super::*;
use gpui::{Bounds, Pixels};

use gpui_component::input::{InputEvent, InputState};

mod general;
mod page;
mod shortcuts;
mod theme;
mod widgets;

pub(crate) use widgets::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsPage {
    General,
    Appearance,
    Terminal,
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
    pub(crate) capturing: Option<&'static str>,
    pub(crate) message: Option<String>,
    font_input: Entity<InputState>,
    shell_program: Entity<InputState>,
    shell_args: Entity<InputState>,
    shell_directory: Entity<InputState>,
    shell_error: Option<String>,
}

/// A single-line field that applies its text when Enter is pressed or focus leaves.
pub(crate) fn text_field(
    window: &mut Window,
    cx: &mut Context<Root>,
    placeholder: &str,
    value: String,
    apply: fn(&mut Root, &mut Window, &mut Context<Root>),
) -> Entity<InputState> {
    let input = cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder.to_owned())
            .default_value(value)
    });
    cx.subscribe_in(
        &input,
        window,
        move |root, _, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                apply(root, window, cx);
            }
        },
    )
    .detach();
    input
}

impl SettingsState {
    pub(crate) fn new(
        preferences: &Preferences,
        window: &mut Window,
        cx: &mut Context<Root>,
    ) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(t("shortcuts.search")));
        cx.observe(&search, |_, _, cx| cx.notify()).detach();
        let shell = &preferences.shell;
        let text = |path: &Option<std::path::PathBuf>| {
            path.as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_default()
        };
        Self {
            theme_editor: None,
            color_drag: None,
            font_input: text_field(
                window,
                cx,
                "auto",
                preferences.appearance.font_family.clone(),
                Root::apply_font_family,
            ),
            shell_program: text_field(
                window,
                cx,
                t("terminal.shell.program.placeholder"),
                text(&shell.program),
                Root::apply_shell,
            ),
            shell_args: text_field(
                window,
                cx,
                t("terminal.shell.args.placeholder"),
                shell.args.join(" "),
                Root::apply_shell,
            ),
            shell_directory: text_field(
                window,
                cx,
                t("terminal.shell.directory.placeholder"),
                text(&shell.directory),
                Root::apply_shell,
            ),
            shell_error: None,
            search,
            capturing: None,
            message: None,
        }
    }
    pub(crate) fn reset(&mut self) {
        self.theme_editor = None;
        self.color_drag = None;
        self.capturing = None;
        self.message = None;
        self.shell_error = None;
    }
}
