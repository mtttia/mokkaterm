use crate::*;

mod activity;
mod attention;
mod closed;
mod config_reset;
mod context_menu;
mod drag;
mod keys;
mod palette;
mod panes;
mod paste;
mod prefs;
mod render;
mod session;
mod shell;
mod tabs;

pub(crate) use activity::*;
pub(crate) use attention::*;
pub(crate) use closed::*;
pub(crate) use context_menu::*;
pub(crate) use drag::*;
pub(crate) use palette::CommandPalette;
pub(crate) use paste::*;
pub(crate) use session::*;

pub(crate) struct Root {
    pub(crate) tabs: Vec<Tab>,
    pub(crate) active: usize,
    pub(crate) next_id: u64,
    /// Global tab counter used for default tab names.
    pub(crate) next_tab_number: u64,
    pub(crate) settings: bool,
    pub(crate) settings_page: SettingsPage,
    pub(crate) ui: SettingsState,
    pub(crate) bindings: std::rc::Rc<Bindings>,
    pub(crate) paste_dialog: Option<PasteDialog>,
    /// The command palette, while it is open.
    pub(crate) palette: Option<CommandPalette>,
    pub(crate) opacity_drag: Option<gpui::Bounds<gpui::Pixels>>,
    pub(crate) opacity_focused: bool,
    pub(crate) rename_tab: Option<String>,
    pub(crate) rename_pane: Option<(PaneId, String)>,
    pub(crate) tab_scroll: gpui::ScrollHandle,
    pub(crate) closing_tabs: std::collections::HashSet<u64>,
    pub(crate) closing_panes: std::collections::HashSet<PaneId>,
    /// Closed tabs that can be opened again, the latest last.
    pub(crate) closed_tabs: Vec<ClosedTab>,
    /// The menu of a right click, while it is open.
    pub(crate) context_menu: Option<ContextMenu>,
    /// A quit confirmation is being worked out or shown.
    pub(crate) quitting: bool,
    pub(crate) mode: CommandMode,
    pub(crate) starting: bool,
    pub(crate) preferences: Preferences,
    pub(crate) path: std::path::PathBuf,
    /// The open tabs, saved for the next launch.
    pub(crate) session: SessionStore,
    pub(crate) completions: Completions,
    pub(crate) focus: FocusHandle,
    pub(crate) error: Option<String>,
    pub(crate) save_generation: std::sync::Arc<std::sync::atomic::AtomicU64>,
    pub(crate) save_lock: std::sync::Arc<std::sync::Mutex<()>>,
    pub(crate) updates: updates::UpdateState,
    /// Tabs with a running process, mapped to the check that first saw it,
    /// so the arrival of the mark replays each time a process starts.
    pub(crate) busy_tabs: std::collections::HashMap<u64, u64>,
    /// Tabs where a long command finished while they were out of sight, mapped to
    /// whether it succeeded. The mark goes away when the tab is looked at.
    pub(crate) finished_tabs: std::collections::HashMap<u64, bool>,
    pub(crate) activity_checks: u64,
    /// Tabs with a notification (an agent finished, a program asked for attention) that
    /// the user has not looked at yet.
    pub(crate) notified_tabs: std::collections::HashSet<u64>,
    /// When the last alert went out, so that a program that floods notifications is heard once.
    pub(crate) last_alert: Option<std::time::Instant>,
    /// Why the configuration file could not be used at start-up, until it is reset.
    pub(crate) config_problem: Option<String>,
}
