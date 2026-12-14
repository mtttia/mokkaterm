use alacritty_terminal::{
    event::Event,
    index::{Column, Line, Point},
    term::{TermMode, cell::Flags},
    vte::ansi::{Color, NamedColor},
};
use gpui::{
    App, AppContext, Application, Bounds, ClipboardItem, Context, Entity, FocusHandle, Focusable,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollDelta,
    ScrollWheelEvent, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use mokkaterm_config::{Preferences, Theme, ThemeVariant};
use mokkaterm_pty::threaded::{Output, Session};
use mokkaterm_terminal::{MatchKind, SelectionKind, Size, Terminal};
use mokkaterm_workspace::geometry::{PaneBounds, move_pane_in_direction, pane_in_direction};
use mokkaterm_workspace::{Axis, Direction, Layout, PaneId, SessionDescriptor, SessionId};
use platform::{drag_native_window, reduce_motion, request_bell_attention};
use portable_pty::{CommandBuilder, PtySize};

mod bindings;
mod keyboard;
mod metrics;
mod modal;
mod platform;
mod root;
mod settings;
mod tab;
mod terminal;
mod text_input;
mod theme;
mod updates;
mod widgets;

use bindings::{Bindings, GlobalShortcut};
use metrics::*;
use modal::*;
use mokkaterm_i18n::{t, tr};
use root::*;
use settings::{SettingsPage, SettingsState};
use tab::*;
use terminal::*;
use text_input::*;
use theme::*;
use widgets::*;

gpui::actions!(paste_dialog, [Confirm]);
gpui::actions!(mokkaterm, [Quit]);

fn main() -> anyhow::Result<()> {
    let path = mokkaterm_config::default_path()?;
    let preferences = Preferences::load(&path)?;
    mokkaterm_i18n::set_locale(
        mokkaterm_i18n::Locale::from_code(&preferences.appearance.language).unwrap_or_default(),
    );
    let prepared = prepare_session(&preferences, None)?;
    let completions: Completions = Default::default();
    let completions_for_app = completions.clone();
    let mut prepared = Some(prepared);
    Application::new().run(move |cx: &mut App| {
        gpui_component::init(cx);
        // The component root paints its theme background behind all content.
        // Keep it transparent so terminal background opacity still works.
        gpui_component::Theme::global_mut(cx).colors.background = gpui::transparent_black();
        // The component root binds Tab to focus navigation; terminal sessions need it as input.
        cx.bind_keys([
            gpui::KeyBinding::new("tab", gpui::NoAction, Some("MokkaTerminal")),
            gpui::KeyBinding::new("shift-tab", gpui::NoAction, Some("MokkaTerminal")),
            gpui::KeyBinding::new(
                if cfg!(target_os = "macos") {
                    "cmd-enter"
                } else {
                    "ctrl-enter"
                },
                Confirm,
                Some("MokkaPaste > Input"),
            ),
        ]);
        // A native menu bar is required for macOS to reveal the menu bar (clock and
        // status icons) when the pointer reaches the top edge in full screen.
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.set_menus(vec![gpui::Menu {
            name: "MokkaTerm".into(),
            items: vec![gpui::MenuItem::action(t("menu.quit"), Quit)],
        }]);
        if cfg!(target_os = "macos") {
            cx.bind_keys([gpui::KeyBinding::new("cmd-q", Quit, None)]);
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit()
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(900.), px(600.)), cx);
        if let Some(prepared) = prepared.take()
            && let Err(error) = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_background: gpui::WindowBackgroundAppearance::Transparent,
                    titlebar: Some(gpui::TitlebarOptions {
                        appears_transparent: cfg!(target_os = "macos"),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                |window, cx| {
                    let view = create_view(
                        prepared,
                        preferences.clone(),
                        &completions_for_app,
                        window,
                        cx,
                    );
                    let view = cx.new(|cx| {
                        let focus = cx.focus_handle();
                        let (tabs, error) = match view {
                            Ok(view) => {
                                Root::observe_pane(&view, PaneId(1), window, cx);
                                (vec![Tab::new(1, 1, view)], None)
                            }
                            Err(error) => (
                                Vec::new(),
                                Some(tr(
                                    "error.open_session",
                                    &[("error", &format!("{error:#}"))],
                                )),
                            ),
                        };
                        if tabs.is_empty() {
                            focus.focus(window);
                        }
                        cx.observe_window_bounds(window, |root: &mut Root, window, cx| {
                            root.resize_panes(window, cx);
                            cx.notify();
                        })
                        .detach();
                        cx.observe_window_activation(window, |root: &mut Root, window, cx| {
                            root.clear_finished_mark(window, cx);
                        })
                        .detach();
                        cx.observe_window_appearance(window, |root: &mut Root, window, cx| {
                            root.sync_component_theme(window, cx);
                            cx.notify();
                        })
                        .detach();
                        let mut root = Root {
                            tabs,
                            active: 0,
                            next_id: 2,
                            next_tab_number: 2,
                            settings: false,
                            settings_page: SettingsPage::General,
                            ui: SettingsState::new(&preferences, window, cx),
                            bindings: std::rc::Rc::new(Bindings::new(&preferences)),
                            paste_dialog: None,
                            opacity_drag: None,
                            opacity_focused: false,
                            rename_tab: None,
                            rename_pane: None,
                            tab_scroll: gpui::ScrollHandle::new(),
                            closing_tabs: Default::default(),
                            closing_panes: Default::default(),
                            quitting: false,
                            mode: CommandMode::Normal,
                            starting: false,
                            preferences,
                            path,
                            completions: completions_for_app,
                            focus,
                            error,
                            save_generation: Default::default(),
                            save_lock: Default::default(),
                            updates: updates::UpdateState::new(),
                            busy_tabs: Default::default(),
                            finished_tabs: Default::default(),
                            activity_checks: 0,
                        };
                        root.start_update_checks(cx);
                        cx.on_app_quit(|root: &mut Root, _| {
                            root.install_update_on_quit();
                            async {}
                        })
                        .detach();
                        root.start_activity_watch(cx);
                        root.focus_active(window, cx);
                        let this = cx.weak_entity();
                        window.on_window_should_close(cx, move |window, cx| {
                            this.update(cx, |root, cx| root.request_quit(window, cx))
                                .unwrap_or(true)
                        });
                        root
                    });
                    cx.new(|cx| gpui_component::Root::new(view, window, cx))
                },
            )
        {
            eprintln!("window error: {error}");
            cx.quit();
        }
        cx.activate(true);
    });
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let mut receivers = completions
        .lock()
        .map_err(|_| anyhow::anyhow!("completion lock poisoned"))?;
    for receiver in receivers.drain(..) {
        receiver
            .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
            .map_err(|error| anyhow::anyhow!("PTY shutdown did not complete: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
