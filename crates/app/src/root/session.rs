//! The tabs that are open, saved so that the next launch shows them again: the same
//! layout and names, with new shells that start in the same directories. Processes and
//! screen content are not saved, and nothing is run again.

use crate::*;
use mokkaterm_workspace::{
    PaneLabel, Tab as SavedTab, TabId, VERSION, Workspace, WorkspaceId, WorkspaceState, set_aside,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

/// The saved state has one workspace until the app has more than one.
const WORKSPACE: WorkspaceId = WorkspaceId(1);

/// The state to save for `tabs`, `active` being the one on screen. `None` without tabs.
pub(crate) fn saved_state(tabs: Vec<ClosedTab>, active: usize) -> Option<WorkspaceState> {
    let active = active.min(tabs.len().checked_sub(1)?);
    let tabs = tabs
        .into_iter()
        .zip(1..)
        .map(|(tab, id)| saved_tab(tab, TabId(id)))
        .collect::<Vec<_>>();
    Some(WorkspaceState {
        version: VERSION,
        active_workspace: WORKSPACE,
        workspaces: vec![Workspace {
            id: WORKSPACE,
            name: "default".into(),
            active_tab: tabs[active].id,
            tabs,
        }],
    })
}

fn saved_tab(tab: ClosedTab, id: TabId) -> SavedTab {
    let panes = tab
        .panes()
        .into_iter()
        .map(|(pane, _)| PaneLabel {
            pane,
            number: tab.pane_numbers.get(&pane).copied().unwrap_or(1),
            name: tab.pane_names.get(&pane).cloned(),
        })
        .collect();
    let mut layout = tab.layout;
    forget_unwritable_directories(&mut layout);
    SavedTab {
        id,
        name: tab.name,
        number: tab.number,
        focused: tab.focused,
        maximized: tab.maximized,
        next_pane_number: tab.next_pane_number,
        layout,
        panes,
    }
}

/// The file is text: a path that is not valid Unicode cannot be written in it.
fn forget_unwritable_directories(layout: &mut Layout) {
    match layout {
        Layout::Pane { session, .. } => {
            if session
                .directory
                .as_ref()
                .is_some_and(|directory| directory.to_str().is_none())
            {
                session.directory = None;
            }
        }
        Layout::Split { first, second, .. } => {
            forget_unwritable_directories(first);
            forget_unwritable_directories(second);
        }
    }
}

/// The tabs of the saved state, in order, and the one that was on screen.
pub(crate) fn saved_tabs(state: WorkspaceState) -> (Vec<ClosedTab>, usize) {
    let Some(workspace) = state
        .workspaces
        .into_iter()
        .find(|workspace| workspace.id == state.active_workspace)
    else {
        return (Vec::new(), 0);
    };
    let active = workspace
        .tabs
        .iter()
        .position(|tab| tab.id == workspace.active_tab)
        .unwrap_or(0);
    let tabs = workspace
        .tabs
        .into_iter()
        .enumerate()
        .map(|(index, tab)| ClosedTab {
            name: tab.name,
            number: tab.number,
            index,
            layout: tab.layout,
            focused: tab.focused,
            maximized: tab.maximized,
            pane_names: tab
                .panes
                .iter()
                .filter_map(|pane| Some((pane.pane, pane.name.clone()?)))
                .collect(),
            pane_numbers: tab
                .panes
                .iter()
                .map(|pane| (pane.pane, pane.number))
                .collect(),
            next_pane_number: tab.next_pane_number,
        })
        .collect();
    (tabs, active)
}

/// The file the open tabs are saved in, next to the preferences.
pub(crate) struct SessionStore {
    path: PathBuf,
    /// What the file holds as far as this window knows: `None` until it is known,
    /// `Some(None)` when there is no file.
    written: Option<Option<WorkspaceState>>,
    generation: Arc<AtomicU64>,
    lock: Arc<Mutex<()>>,
    /// Set when the file could neither be read nor moved: it is then left alone.
    blocked: bool,
    /// Where the shell of every pane was, the last time it was looked up.
    pub(crate) directories: HashMap<PaneId, PathBuf>,
}

impl SessionStore {
    pub(crate) fn new(preferences_path: &Path) -> Self {
        Self {
            path: preferences_path.with_file_name("workspaces.toml"),
            written: None,
            generation: Default::default(),
            lock: Default::default(),
            blocked: false,
            directories: Default::default(),
        }
    }

    /// The saved tabs, if any. A file that cannot be read is moved aside, and the second
    /// value says so.
    pub(crate) fn load(&mut self) -> (Option<WorkspaceState>, Option<String>) {
        match WorkspaceState::load(&self.path) {
            Ok(state) => {
                self.written = Some(state.clone());
                (state, None)
            }
            Err(error) => (None, Some(self.put_aside(&format!("{error:#}")))),
        }
    }

    /// Move the file away because of `problem`, and say what happened.
    pub(crate) fn put_aside(&mut self, problem: &str) -> String {
        match set_aside(&self.path) {
            Ok(aside) => {
                self.written = Some(None);
                tr(
                    "error.restore_session",
                    &[("error", problem), ("path", &aside.display().to_string())],
                )
            }
            Err(error) => {
                self.blocked = true;
                tr("error.save_session", &[("error", &format!("{error:#}"))])
            }
        }
    }

    /// Make the file hold `state`, or remove it for `None`. Returns the work to do, which
    /// may run on another thread: a later call overtakes one that has not run yet.
    /// `None` when the file is already as wanted.
    pub(crate) fn write(
        &mut self,
        state: Option<WorkspaceState>,
    ) -> Option<impl FnOnce() -> anyhow::Result<()> + Send + 'static> {
        if self.blocked || self.written.as_ref() == Some(&state) {
            return None;
        }
        self.written = Some(state.clone());
        let generation = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let latest = self.generation.clone();
        let lock = self.lock.clone();
        let path = self.path.clone();
        Some(move || {
            let _guard = lock
                .lock()
                .map_err(|_| anyhow::anyhow!("session lock poisoned"))?;
            if latest.load(Ordering::SeqCst) != generation {
                return Ok(());
            }
            match state {
                Some(state) => state.save(&path),
                None => match std::fs::remove_file(&path) {
                    Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error.into()),
                    _ => Ok(()),
                },
            }
        })
    }
}

/// What the window opens with.
pub(crate) enum Startup {
    /// One new tab, with the reason when saved tabs could not be brought back.
    Fresh(PreparedSession, Option<String>),
    Restored(PreparedRestore),
}

impl Startup {
    /// Start the shells: those of the saved tabs when there are any.
    pub(crate) fn prepare(
        preferences: &Preferences,
        store: &mut SessionStore,
    ) -> anyhow::Result<Self> {
        let (state, problem) = if preferences.general.restore_session {
            store.load()
        } else {
            (None, None)
        };
        let failure = match state.map(|state| prepare_restore(preferences, state)) {
            Some(Ok(restore)) => return Ok(Self::Restored(restore)),
            Some(Err(error)) => Some(error),
            None => None,
        };
        // A shell that cannot start at all leaves the saved tabs where they are.
        let session = prepare_session(preferences, None)?;
        let problem = failure
            .map(|error| store.put_aside(&format!("{error:#}")))
            .or(problem);
        Ok(Self::Fresh(session, problem))
    }
}

/// The saved tabs with a new shell for every pane.
pub(crate) struct PreparedRestore {
    tabs: Vec<(ClosedTab, HashMap<PaneId, PreparedSession>)>,
    active: usize,
}

pub(crate) fn prepare_restore(
    preferences: &Preferences,
    state: WorkspaceState,
) -> anyhow::Result<PreparedRestore> {
    let (tabs, active) = saved_tabs(state);
    let tabs = tabs
        .into_iter()
        .map(|tab| {
            let sessions = tab
                .panes()
                .into_iter()
                .map(|(pane, directory)| {
                    // A directory that cannot be entered does not lose the pane.
                    let session = prepare_session(preferences, directory)
                        .or_else(|_| prepare_session(preferences, None))?;
                    Ok((pane, session))
                })
                .collect::<anyhow::Result<HashMap<_, _>>>()?;
            Ok((tab, sessions))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    Ok(PreparedRestore { tabs, active })
}

impl Root {
    /// Put the tabs of the launch in the empty window.
    pub(crate) fn open_startup(
        &mut self,
        startup: Startup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opened = match startup {
            Startup::Restored(restore) => self.show_restored(restore, window, cx),
            Startup::Fresh(session, problem) => {
                self.error = problem;
                create_view(
                    session,
                    self.preferences.clone(),
                    &self.completions,
                    window,
                    cx,
                )
                .map(|view| {
                    Self::observe_pane(&view, PaneId(1), window, cx);
                    self.tabs.push(Tab::new(1, 1, view));
                    self.next_id = 2;
                    self.next_tab_number = 2;
                })
            }
        };
        if let Err(error) = opened {
            self.error = Some(tr(
                "error.open_session",
                &[("error", &format!("{error:#}"))],
            ));
        }
    }

    /// Show the restored tabs in a window that has none yet.
    pub(crate) fn show_restored(
        &mut self,
        restore: PreparedRestore,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        for (saved, sessions) in restore.tabs {
            let views = sessions
                .into_iter()
                .map(|(pane, session)| {
                    let preferences = self.preferences.clone();
                    let view = create_view(session, preferences, &self.completions, window, cx)?;
                    Ok((pane, view))
                })
                .collect::<anyhow::Result<HashMap<_, _>>>()?;
            if let Some(tab) = self.rebuild_tab(&saved, views, window, cx) {
                self.next_tab_number = self.next_tab_number.max(tab.number.saturating_add(1));
                self.tabs.push(tab);
            }
        }
        let active = restore.active.min(self.tabs.len().saturating_sub(1));
        self.select_tab(active, window, cx);
        Ok(())
    }

    /// The open tabs as they would be saved, `directory` telling where each pane is.
    fn session_state(
        &self,
        directory: impl Fn(PaneId, &Entity<View>) -> Option<PathBuf>,
    ) -> Option<WorkspaceState> {
        let tabs = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| {
                let directories = tab
                    .panes
                    .iter()
                    .filter_map(|(pane, view)| Some((*pane, directory(*pane, view)?)))
                    .collect();
                ClosedTab::of(tab, index, &directories)
            })
            .collect();
        saved_state(tabs, self.active)
    }

    /// Bring the file up to date, off the UI thread. Without tabs there is nothing to say:
    /// closing the last one goes through [`Self::forget_session`].
    pub(crate) fn save_session(&mut self, cx: &mut Context<Self>) {
        let state = if self.preferences.general.restore_session {
            let state = self.session_state(|pane, _| self.session.directories.get(&pane).cloned());
            if state.is_none() {
                return;
            }
            state
        } else {
            // Nothing is kept about the folders in use once restoring is turned off.
            None
        };
        let Some(write) = self.session.write(state) else {
            return;
        };
        let write = cx.background_spawn(async move { write() });
        cx.spawn(async move |root, cx| {
            if let Err(error) = write.await {
                let _ = root.update(cx, |root, cx| {
                    root.error = Some(tr(
                        "error.save_session",
                        &[("error", &format!("{error:#}"))],
                    ));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Save before the app goes away: asks every shell where it is, and waits for the file.
    pub(crate) fn save_session_now(&mut self, cx: &App) {
        let state = if self.preferences.general.restore_session {
            let state = self.session_state(|_, view| view.read(cx).working_directory());
            if state.is_none() {
                return;
            }
            state
        } else {
            None
        };
        self.write_session_now(state);
    }

    /// The last tab was closed: the next launch starts afresh.
    pub(crate) fn forget_session(&mut self) {
        self.write_session_now(None);
    }

    fn write_session_now(&mut self, state: Option<WorkspaceState>) {
        if let Some(Err(error)) = self.session.write(state).map(|write| write()) {
            eprintln!("could not save the session: {error:#}");
        }
    }
}
