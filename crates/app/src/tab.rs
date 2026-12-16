use crate::*;

/// Index of the tab next to `index` on `side`, if there is one (no wrapping).
pub(crate) fn neighbor_tab(index: usize, len: usize, side: Side) -> Option<usize> {
    match side {
        Side::Left => index.checked_sub(1),
        Side::Right => Some(index + 1).filter(|next| *next < len),
    }
    .filter(|_| index < len)
}
/// Index of the merged tab once the tab at `source` was merged into `target`
/// and removed from the bar.
pub(crate) fn active_index_after_merging_tab(source: usize, target: usize) -> usize {
    if target < source { target } else { source }
}
/// Root split ratio giving every pane of a merged tab the same share of space.
pub(crate) fn merge_ratio(first_panes: usize, second_panes: usize) -> f32 {
    (first_panes as f32 / (first_panes + second_panes).max(1) as f32).clamp(0.2, 0.8)
}

pub(crate) struct Tab {
    pub(crate) id: u64,
    /// The name the user gave; `None` while the tab shows its default one.
    pub(crate) name: Option<String>,
    /// The user-visible tab counter, for the default "Terminal N" name.
    pub(crate) number: u64,
    pub(crate) layout: Layout,
    pub(crate) focused: PaneId,
    pub(crate) maximized: bool,
    pub(crate) panes: std::collections::HashMap<PaneId, Entity<View>>,
    pub(crate) pane_names: std::collections::HashMap<PaneId, String>,
    /// Per-tab pane counter: the number given to the next pane created in this tab.
    pub(crate) next_pane_number: u32,
    pub(crate) pane_numbers: std::collections::HashMap<PaneId, u32>,
}
impl Tab {
    /// What the tab is called: the user's name, or else the default one the setting asks for
    /// (falling back to the number when the focused pane has not said where it is or what
    /// it is called).
    pub(crate) fn label(&self, names: mokkaterm_config::TabNames, cx: &App) -> String {
        use mokkaterm_config::TabNames;
        if let Some(name) = &self.name {
            return name.clone();
        }
        let view = self.panes.get(&self.focused).map(|view| view.read(cx));
        let automatic = match names {
            TabNames::Number => None,
            TabNames::Directory => view.and_then(|view| view.directory_name()),
            TabNames::Title => view.and_then(|view| view.title.clone()),
        };
        automatic.unwrap_or_else(|| tr("tab.default_name", &[("number", &self.number.to_string())]))
    }
    pub(crate) fn assign_pane_number(&mut self, pane: PaneId) {
        self.pane_numbers.insert(pane, self.next_pane_number);
        self.next_pane_number += 1;
    }
    pub(crate) fn pane_label(&self, pane: PaneId) -> String {
        self.pane_names.get(&pane).cloned().unwrap_or_else(|| {
            tr(
                "pane.default_name",
                &[(
                    "number",
                    &self
                        .pane_numbers
                        .get(&pane)
                        .copied()
                        .unwrap_or(1)
                        .to_string(),
                )],
            )
        })
    }
    /// Take over every pane of `other`, whose layout was already joined into
    /// `layout`. The pane that was focused in `other` stays focused.
    pub(crate) fn absorb(&mut self, other: Tab, layout: Layout) {
        for pane in other.pane_order() {
            self.assign_pane_number(pane);
        }
        self.layout = layout;
        self.focused = other.focused;
        self.maximized = false;
        self.panes.extend(other.panes);
        self.pane_names.extend(other.pane_names);
    }
    pub(crate) fn pane_order(&self) -> Vec<PaneId> {
        fn visit(layout: &Layout, out: &mut Vec<PaneId>) {
            match layout {
                Layout::Pane { pane_id, .. } => out.push(*pane_id),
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
    /// `id` is the unique internal id, `number` the user-visible tab counter.
    pub(crate) fn new(id: u64, number: u64, view: Entity<View>) -> Self {
        let pane = PaneId(id);
        Self {
            id,
            name: None,
            number,
            layout: Layout::Pane {
                pane_id: pane,
                session_id: SessionId(id),
                session: SessionDescriptor::default(),
            },
            focused: pane,
            maximized: false,
            panes: [(pane, view)].into(),
            pane_names: Default::default(),
            next_pane_number: 2,
            pane_numbers: [(pane, 1)].into(),
        }
    }
    pub(crate) fn placements(
        &self,
        window: &Window,
        header_height: f32,
    ) -> Vec<(PaneId, PaneBounds)> {
        let size = window.viewport_size();
        if self.maximized {
            return vec![(
                self.focused,
                PaneBounds {
                    x: 0.,
                    y: header_height,
                    width: f32::from(size.width).max(1.),
                    height: (f32::from(size.height) - header_height - STATUS_BAR_HEIGHT).max(1.),
                },
            )];
        }
        self.tiled_placements(window, header_height)
    }
    /// Size in pixels of the region the panes share.
    pub(crate) fn area(window: &Window, header_height: f32) -> (u16, u16) {
        let size = window.viewport_size();
        (
            f32::from(size.width).clamp(1., u16::MAX as f32) as u16,
            (f32::from(size.height) - header_height - STATUS_BAR_HEIGHT).clamp(1., u16::MAX as f32)
                as u16,
        )
    }
    pub(crate) fn tiled_placements(
        &self,
        window: &Window,
        header_height: f32,
    ) -> Vec<(PaneId, PaneBounds)> {
        let (width, height) = Self::area(window, header_height);
        self.layout
            .placements(width, height, 1, 1)
            .unwrap_or_default()
            .into_iter()
            .map(|p| {
                let gap = if self.panes.len() > 1 { PANE_GAP } else { 0. };
                (
                    p.pane,
                    PaneBounds {
                        x: p.rect.x as f32 + gap,
                        y: header_height + p.rect.y as f32 + gap,
                        width: (p.rect.columns as f32 - gap * 2.).max(1.),
                        height: (p.rect.lines as f32 - gap * 2.).max(1.),
                    },
                )
            })
            .collect()
    }
}
pub(crate) fn active_index_after_removing_tab(
    active: usize,
    removed: usize,
    remaining: usize,
) -> Option<usize> {
    if remaining == 0 {
        None
    } else if removed < active {
        Some(active - 1)
    } else {
        Some(active.min(remaining - 1))
    }
}
