//! Closed tabs, kept so that the latest can be opened again: the same layout and names,
//! with new shells that start in the directories the old ones were in.

use crate::*;
use std::{collections::HashMap, path::PathBuf};

/// How many closed tabs can be brought back.
const MAX_CLOSED_TABS: usize = 10;

/// What is left of a closed tab. Its processes are gone: only the shape is kept.
pub(crate) struct ClosedTab {
    pub(crate) name: Option<String>,
    pub(crate) number: u64,
    /// Where the tab was in the bar.
    pub(crate) index: usize,
    /// The descriptor of every pane holds the directory its shell was in.
    pub(crate) layout: Layout,
    pub(crate) focused: PaneId,
    pub(crate) maximized: bool,
    pub(crate) pane_names: HashMap<PaneId, String>,
    pub(crate) pane_numbers: HashMap<PaneId, u32>,
    pub(crate) next_pane_number: u32,
}

impl ClosedTab {
    pub(crate) fn of(tab: &Tab, index: usize, directories: &HashMap<PaneId, PathBuf>) -> Self {
        let mut layout = tab.layout.clone();
        record_directories(&mut layout, directories);
        Self {
            name: tab.name.clone(),
            number: tab.number,
            index,
            layout,
            focused: tab.focused,
            maximized: tab.maximized,
            pane_names: tab.pane_names.clone(),
            pane_numbers: tab.pane_numbers.clone(),
            next_pane_number: tab.next_pane_number,
        }
    }

    /// The panes in layout order, each with the directory to start its shell in.
    pub(crate) fn panes(&self) -> Vec<(PaneId, Option<PathBuf>)> {
        fn visit(layout: &Layout, out: &mut Vec<(PaneId, Option<PathBuf>)>) {
            match layout {
                Layout::Pane {
                    pane_id, session, ..
                } => out.push((*pane_id, session.directory.clone())),
                Layout::Split { first, second, .. } => {
                    visit(first, out);
                    visit(second, out);
                }
            }
        }
        let mut panes = Vec::new();
        visit(&self.layout, &mut panes);
        panes
    }

    /// The tab to show again, with the new `id` of every pane and its new view. `V` is the
    /// view, so that the renumbering can be checked without opening a window.
    pub(crate) fn restore<V>(
        &self,
        id: u64,
        mut panes: impl FnMut(PaneId) -> (PaneId, V),
    ) -> (RestoredTab, Vec<(PaneId, V)>) {
        let mut layout = self.layout.clone();
        let mut ids = HashMap::new();
        let mut views = Vec::new();
        layout.renumber(&mut |old| {
            let (new, view) = panes(old);
            ids.insert(old, new);
            views.push((new, view));
            (new, SessionId(new.0))
        });
        let new = |old: &PaneId| ids.get(old).copied();
        let restored = RestoredTab {
            id,
            name: self.name.clone(),
            number: self.number,
            focused: new(&self.focused).unwrap_or_else(|| layout.first_pane()),
            maximized: self.maximized,
            pane_names: self
                .pane_names
                .iter()
                .filter_map(|(old, name)| Some((new(old)?, name.clone())))
                .collect(),
            pane_numbers: self
                .pane_numbers
                .iter()
                .filter_map(|(old, number)| Some((new(old)?, *number)))
                .collect(),
            next_pane_number: self.next_pane_number,
            layout,
        };
        (restored, views)
    }
}

/// A closed tab with its new ids, before the views are put in it.
pub(crate) struct RestoredTab {
    pub(crate) id: u64,
    pub(crate) name: Option<String>,
    pub(crate) number: u64,
    pub(crate) layout: Layout,
    pub(crate) focused: PaneId,
    pub(crate) maximized: bool,
    pub(crate) pane_names: HashMap<PaneId, String>,
    pub(crate) pane_numbers: HashMap<PaneId, u32>,
    pub(crate) next_pane_number: u32,
}

fn record_directories(layout: &mut Layout, directories: &HashMap<PaneId, PathBuf>) {
    match layout {
        Layout::Pane {
            pane_id, session, ..
        } => session.directory = directories.get(pane_id).cloned(),
        Layout::Split { first, second, .. } => {
            record_directories(first, directories);
            record_directories(second, directories);
        }
    }
}

/// Keep `tab` as the latest closed one, forgetting the oldest when there are too many.
pub(crate) fn remember(closed: &mut Vec<ClosedTab>, tab: ClosedTab) {
    closed.push(tab);
    if closed.len() > MAX_CLOSED_TABS {
        closed.remove(0);
    }
}

impl Root {
    /// Remember the tab at `index`, which is about to be closed.
    pub(crate) fn remember_tab(&mut self, index: usize, cx: &App) {
        let Some(tab) = self.tabs.get(index) else {
            return;
        };
        let directories = tab
            .panes
            .iter()
            .filter_map(|(id, view)| Some((*id, view.read(cx).working_directory()?)))
            .collect();
        let closed = ClosedTab::of(tab, index, &directories);
        remember(&mut self.closed_tabs, closed);
    }

    /// Open the latest closed tab again, where it was.
    pub(crate) fn reopen_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.starting {
            return;
        }
        let Some(closed) = self.closed_tabs.pop() else {
            return;
        };
        self.starting = true;
        self.error = None;
        cx.notify();
        let prefs = self.preferences.clone();
        let panes = closed.panes();
        let task = cx.background_spawn(async move {
            panes
                .into_iter()
                .map(|(id, directory)| Ok((id, prepare_session(&prefs, directory)?)))
                .collect::<anyhow::Result<Vec<_>>>()
        });
        cx.spawn_in(window, async move |root, cx| {
            let prepared = task.await;
            let _ = root.update_in(cx, |root, window, cx| {
                root.starting = false;
                let views = prepared.and_then(|prepared| {
                    prepared
                        .into_iter()
                        .map(|(old, session)| {
                            let preferences = root.preferences.clone();
                            let view =
                                create_view(session, preferences, &root.completions, window, cx)?;
                            Ok((old, view))
                        })
                        .collect::<anyhow::Result<HashMap<_, _>>>()
                });
                match views {
                    Ok(views) => root.show_reopened(&closed, views, window, cx),
                    Err(e) => {
                        root.error = Some(tr("error.open_tab", &[("error", &format!("{e:#}"))]));
                        root.closed_tabs.push(closed);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn show_reopened(
        &mut self,
        closed: &ClosedTab,
        views: HashMap<PaneId, Entity<View>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.rebuild_tab(closed, views, window, cx) else {
            return;
        };
        let at = closed.index.min(self.tabs.len());
        self.tabs.insert(at, tab);
        self.rename_tab = None;
        self.rename_pane = None;
        self.select_tab(at, window, cx);
    }

    /// The tab `closed` describes, with new ids and `views` in its panes, ready to be put
    /// in the bar.
    pub(crate) fn rebuild_tab(
        &mut self,
        closed: &ClosedTab,
        mut views: HashMap<PaneId, Entity<View>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Tab> {
        // Every pane of the layout needs its view.
        if closed.panes().iter().any(|(id, _)| !views.contains_key(id)) {
            return None;
        }
        let tab_id = self.next_id;
        let mut next = tab_id + 1;
        let (restored, panes) = closed.restore(tab_id, |old| {
            let id = PaneId(next);
            next += 1;
            (id, views.remove(&old))
        });
        self.next_id = next;
        let panes: HashMap<PaneId, Entity<View>> = panes
            .into_iter()
            .filter_map(|(id, view)| Some((id, view?)))
            .collect();
        for (id, view) in &panes {
            Self::observe_pane(view, *id, window, cx);
        }
        Some(Tab {
            id: restored.id,
            name: restored.name,
            number: restored.number,
            layout: restored.layout,
            focused: restored.focused,
            maximized: restored.maximized,
            panes,
            pane_names: restored.pane_names,
            next_pane_number: restored.next_pane_number,
            pane_numbers: restored.pane_numbers,
        })
    }
}
