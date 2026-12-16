//! The menu bar of macOS. It shows the commands with the keys that run them, but it never
//! takes a key away from the window: the bindings that put the keys beside the items are in
//! a context no element has, so a key reaches the terminal first and the menu only what the
//! window did not use.

use crate::*;
use gpui::{KeyBinding, Menu, MenuItem, OsAction, SystemMenuType};
use gpui_component::input::{Copy, Cut, Paste, SelectAll};

gpui::actions!(
    mokkaterm_app,
    [Hide, HideOthers, ShowAll, Minimize, Zoom, FullScreen]
);

/// A command of the window chosen from the menu bar. The keys are part of the action so
/// that a changed shortcut shows in the menu.
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = mokkaterm_app, no_json)]
pub(crate) struct MenuCommand {
    pub(crate) command: Do,
    pub(crate) keys: Option<String>,
}

/// The context of the display-only bindings; no element declares it.
const MENU_ONLY: &str = "MokkaMenuOnly";

/// A configuration chord the way GPUI writes key strokes.
pub(crate) fn gpui_keys(chord: &mokkaterm_config::shortcuts::Chord) -> String {
    let mut keys = String::new();
    for (on, name) in [
        (chord.platform, "cmd-"),
        (chord.control, "ctrl-"),
        (chord.alt, "alt-"),
        (chord.shift, "shift-"),
    ] {
        if on {
            keys.push_str(name);
        }
    }
    keys.push_str(&chord.key);
    keys
}

/// A binding that only puts `keys` beside the menu item of `action`. Keys GPUI cannot read
/// are left out rather than shown wrong.
fn shown(keys: &str, action: &dyn gpui::Action) -> Option<KeyBinding> {
    let context = gpui::KeyBindingContextPredicate::parse(MENU_ONLY).ok()?;
    KeyBinding::load(
        keys,
        action.boxed_clone(),
        Some(context.into()),
        false,
        None,
        &gpui::DummyKeyboardMapper,
    )
    .ok()
}

/// A command of the window, with the keys that run it when there are some.
fn command(
    bindings: &mut Vec<KeyBinding>,
    title: &'static str,
    command: Do,
    keys: Option<String>,
) -> MenuItem {
    let action = MenuCommand { command, keys };
    if let Some(keys) = &action.keys {
        bindings.extend(shown(keys, &action));
    }
    MenuItem::action(title, action)
}

/// A command the system expects, with its usual keys.
fn system<A: gpui::Action>(
    bindings: &mut Vec<KeyBinding>,
    title: &'static str,
    action: A,
    keys: &str,
) -> MenuItem {
    bindings.extend(shown(keys, &action));
    MenuItem::action(title, action)
}

fn menu(name: &'static str, items: Vec<MenuItem>) -> Menu {
    Menu {
        name: name.into(),
        items,
    }
}

/// Show the menu bar with the current shortcuts. Call again when they change.
pub(crate) fn install(cx: &mut App, shortcuts: &Bindings) {
    use GlobalShortcut as S;
    let mut keys = Vec::new();
    let item = |keys: &mut Vec<KeyBinding>, title: &'static str, what: GlobalShortcut| {
        let chord = shortcuts.chord(what).map(gpui_keys);
        command(keys, title, Do::Shortcut(what), chord)
    };
    let app = vec![
        command(
            &mut keys,
            t("menu.about"),
            Do::OpenSettings(SettingsPage::About),
            None,
        ),
        MenuItem::separator(),
        item(&mut keys, t("menu.settings"), S::Settings),
        MenuItem::separator(),
        MenuItem::os_submenu(t("menu.services"), SystemMenuType::Services),
        MenuItem::separator(),
        system(&mut keys, t("menu.hide"), Hide, "cmd-h"),
        system(&mut keys, t("menu.hide_others"), HideOthers, "cmd-alt-h"),
        MenuItem::action(t("menu.show_all"), ShowAll),
        MenuItem::separator(),
        MenuItem::action(t("menu.quit"), Quit),
    ];
    let shell = vec![
        item(&mut keys, t("action.tab.new"), S::NewTab),
        item(
            &mut keys,
            t("action.pane.split_horizontal"),
            S::SplitHorizontal,
        ),
        item(&mut keys, t("action.pane.split_vertical"), S::SplitVertical),
        MenuItem::separator(),
        item(&mut keys, t("action.tab.rename"), S::RenameTab),
        item(&mut keys, t("action.tab.reopen"), S::ReopenTab),
        MenuItem::separator(),
        item(&mut keys, t("action.pane.close"), S::ClosePane),
        item(&mut keys, t("action.tab.close"), S::CloseTab),
    ];
    // Copy and paste are the actions of the text field, so they also work in the dialog
    // that reviews a paste; cut and select all only do something there.
    let edit = vec![
        MenuItem::os_action(t("menu.cut"), Cut, OsAction::Cut),
        MenuItem::os_action(t("menu.copy"), Copy, OsAction::Copy),
        MenuItem::os_action(t("menu.paste"), Paste, OsAction::Paste),
        MenuItem::os_action(t("menu.select_all"), SelectAll, OsAction::SelectAll),
        MenuItem::separator(),
        item(&mut keys, t("menu.find"), S::Find),
        item(&mut keys, t("action.terminal.clear"), S::ClearTerminal),
        item(&mut keys, t("action.output.select"), S::SelectOutput),
    ];
    let view = vec![
        item(&mut keys, t("action.palette.open"), S::CommandPalette),
        MenuItem::separator(),
        item(&mut keys, t("action.font.increase"), S::FontIncrease),
        item(&mut keys, t("action.font.decrease"), S::FontDecrease),
        MenuItem::separator(),
        item(&mut keys, t("action.pane.maximize"), S::TogglePaneMaximize),
        MenuItem::separator(),
        system(&mut keys, t("menu.full_screen"), FullScreen, "cmd-ctrl-f"),
    ];
    let window = vec![
        system(&mut keys, t("menu.minimize"), Minimize, "cmd-m"),
        MenuItem::action(t("menu.zoom"), Zoom),
        MenuItem::separator(),
        item(&mut keys, t("action.tab.next"), S::NextTab),
        item(&mut keys, t("action.tab.previous"), S::PreviousTab),
    ];
    // The menu reads the keys from the key map, so they go in first.
    cx.bind_keys(keys);
    cx.set_menus(vec![
        menu("MokkaTerm", app),
        menu(t("menu.shell"), shell),
        menu(t("menu.edit"), edit),
        menu(t("menu.view"), view),
        menu(t("menu.window"), window),
    ]);
}

impl Root {
    /// Run a command chosen in the menu bar, as the palette would.
    pub(crate) fn menu_command(
        &mut self,
        action: &MenuCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.paste_dialog.is_some() || self.config_problem.is_some() {
            return;
        }
        self.palette = None;
        self.context_menu = None;
        self.mode = CommandMode::Normal;
        self.rename_tab = None;
        self.rename_pane = None;
        self.focus_active(window, cx);
        self.run_command(action.command, window, cx);
        cx.notify();
    }

    /// Copy or paste chosen in the menu bar while a pane has the focus.
    pub(crate) fn menu_clipboard(&mut self, paste: bool, cx: &mut Context<Self>) {
        if self.settings || self.paste_dialog.is_some() || self.palette.is_some() {
            return;
        }
        if let Some(tab) = self.tabs.get(self.active)
            && let Some(view) = tab.panes.get(&tab.focused)
        {
            view.update(cx, |view, cx| {
                if paste {
                    view.paste_clipboard(cx);
                } else {
                    view.copy_selection(cx);
                }
            });
        }
    }
}
