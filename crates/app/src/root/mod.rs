use crate::*;

mod activity;
mod keys;
mod panes;
mod paste;
mod prefs;
mod render;
mod shell;
mod tabs;

pub(crate) use activity::*;
pub(crate) use paste::*;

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
    pub(crate) opacity_drag: Option<gpui::Bounds<gpui::Pixels>>,
    pub(crate) opacity_focused: bool,
    pub(crate) rename_tab: Option<String>,
    pub(crate) rename_pane: Option<(PaneId, String)>,
    pub(crate) tab_scroll: gpui::ScrollHandle,
    pub(crate) closing_tabs: std::collections::HashSet<u64>,
    pub(crate) closing_panes: std::collections::HashSet<PaneId>,
    /// A quit confirmation is being worked out or shown.
    pub(crate) quitting: bool,
    pub(crate) mode: CommandMode,
    pub(crate) starting: bool,
    pub(crate) preferences: Preferences,
    pub(crate) path: std::path::PathBuf,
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
}
