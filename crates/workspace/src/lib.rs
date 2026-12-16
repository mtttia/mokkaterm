//! Serializable workspace descriptors and GUI-independent split layout.
//! These values describe sessions; they never contain PTY handles or output.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};

pub mod geometry;

pub const VERSION: u32 = 1;
const MAX_NODES: usize = 1024;
const MAX_DEPTH: usize = 64;
const MAX_STATE_BYTES: usize = 4 * 1024 * 1024;

macro_rules! id_type {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub u64);
    };
}
id_type!(WorkspaceId);
id_type!(TabId);
id_type!(PaneId);
id_type!(SessionId);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Layout {
    Pane {
        pane_id: PaneId,
        session_id: SessionId,
        session: SessionDescriptor,
    },
    Split {
        axis: Axis,
        ratio: f32,
        first: Box<Layout>,
        second: Box<Layout>,
    },
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SessionDescriptor {
    pub profile: Option<String>,
    pub directory: Option<PathBuf>,
    /// Only explicitly configured startup commands; never populate from history.
    pub startup_command: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tab {
    pub id: TabId,
    /// The name the user gave; `None` while the tab shows its default one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The tab's counter, as in the default "Terminal N" name.
    pub number: u64,
    pub focused: PaneId,
    #[serde(default)]
    pub maximized: bool,
    /// The number the next pane created in this tab gets.
    pub next_pane_number: u32,
    pub layout: Layout,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panes: Vec<PaneLabel>,
}
/// What a pane is called.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PaneLabel {
    pub pane: PaneId,
    /// The pane's counter, as in the default "Pane N" name.
    pub number: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    pub active_tab: TabId,
    pub tabs: Vec<Tab>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceState {
    pub version: u32,
    pub active_workspace: WorkspaceId,
    pub workspaces: Vec<Workspace>,
}

/// Rectangle expressed in terminal cells, relative to the parent viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellRect {
    pub x: u16,
    pub y: u16,
    pub columns: u16,
    pub lines: u16,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub pane: PaneId,
    pub session: SessionId,
    pub rect: CellRect,
}
/// The boundary between the two sides of a split, which the pointer can drag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divider {
    /// The turns from the root to the split: `false` takes the first side.
    pub path: Vec<bool>,
    pub axis: Axis,
    /// What the split shares out between its sides.
    pub area: CellRect,
    /// Where the second side starts: a column when the sides are next to each
    /// other, a line when they are stacked.
    pub at: u16,
}

/// The areas of the two sides of a split, neither smaller than what its panes need.
fn split_rect(
    rect: CellRect,
    axis: Axis,
    ratio: f32,
    first: (u32, u32),
    second: (u32, u32),
) -> (CellRect, CellRect) {
    match axis {
        Axis::Horizontal => {
            let split = ((f32::from(rect.columns) * ratio).round() as u16)
                .clamp(first.0 as u16, rect.columns - second.0 as u16);
            (
                CellRect {
                    columns: split,
                    ..rect
                },
                CellRect {
                    x: rect.x + split,
                    columns: rect.columns - split,
                    ..rect
                },
            )
        }
        Axis::Vertical => {
            let split = ((f32::from(rect.lines) * ratio).round() as u16)
                .clamp(first.1 as u16, rect.lines - second.1 as u16);
            (
                CellRect {
                    lines: split,
                    ..rect
                },
                CellRect {
                    y: rect.y + split,
                    lines: rect.lines - split,
                    ..rect
                },
            )
        }
    }
}

impl Layout {
    /// Place a pane beside a target in the requested direction, reorienting the
    /// target split when necessary. The original tree is unchanged on error.
    pub fn place_pane_next_to(
        &mut self,
        pane: PaneId,
        target: PaneId,
        direction: Direction,
    ) -> Result<()> {
        ensure!(pane != target, "panes must be different");
        fn descriptor(layout: &Layout, wanted: PaneId) -> Option<(SessionId, SessionDescriptor)> {
            match layout {
                Layout::Pane {
                    pane_id,
                    session_id,
                    session,
                } if *pane_id == wanted => Some((*session_id, session.clone())),
                Layout::Pane { .. } => None,
                Layout::Split { first, second, .. } => {
                    descriptor(first, wanted).or_else(|| descriptor(second, wanted))
                }
            }
        }
        let (session_id, session) = descriptor(self, pane).context("pane not found")?;
        ensure!(self.contains_pane(target), "target pane not found");
        let mut candidate = self.clone();
        candidate.remove(pane)?;
        let axis = match direction {
            Direction::Left | Direction::Right => Axis::Horizontal,
            Direction::Up | Direction::Down => Axis::Vertical,
        };
        candidate.split(target, axis, 0.5, pane, session_id, session)?;
        if matches!(direction, Direction::Left | Direction::Up) {
            candidate.swap_panes(pane, target)?;
        }
        *self = candidate;
        Ok(())
    }
    /// Adjust the nearest enclosing split that forms the requested pane edge.
    pub fn resize_edge(
        &mut self,
        pane: PaneId,
        direction: Direction,
        grow: bool,
        step: f32,
    ) -> Result<bool> {
        ensure!(step.is_finite() && step > 0., "invalid resize step");
        ensure!(self.contains_pane(pane), "pane not found");
        fn adjust(layout: &mut Layout, pane: PaneId, direction: Direction, amount: f32) -> bool {
            let Layout::Split {
                axis,
                ratio,
                first,
                second,
            } = layout
            else {
                return false;
            };
            let in_first = first.contains_pane(pane);
            let in_second = second.contains_pane(pane);
            let child = if in_first {
                first
            } else if in_second {
                second
            } else {
                return false;
            };
            if adjust(child, pane, direction, amount) {
                return true;
            }
            let valid = matches!(
                (*axis, direction, in_first),
                (Axis::Horizontal, Direction::Right, true)
                    | (Axis::Horizontal, Direction::Left, false)
                    | (Axis::Vertical, Direction::Down, true)
                    | (Axis::Vertical, Direction::Up, false)
            );
            if !valid {
                return false;
            }
            *ratio = (*ratio + if in_first { amount } else { -amount }).clamp(0.1, 0.9);
            true
        }
        Ok(adjust(
            self,
            pane,
            direction,
            if grow { step } else { -step },
        ))
    }
    /// Grow or shrink a pane by adjusting its nearest enclosing split.
    pub fn resize_pane(&mut self, pane: PaneId, amount: f32) -> Result<()> {
        ensure!(amount.is_finite(), "invalid resize amount");
        fn adjust(layout: &mut Layout, pane: PaneId, amount: f32) -> bool {
            match layout {
                Layout::Pane { .. } => false,
                Layout::Split {
                    ratio,
                    first,
                    second,
                    ..
                } => {
                    if first.contains_pane(pane) {
                        if !adjust(first, pane, amount) {
                            *ratio = (*ratio + amount).clamp(0.1, 0.9);
                        }
                        true
                    } else if second.contains_pane(pane) {
                        if !adjust(second, pane, amount) {
                            *ratio = (*ratio - amount).clamp(0.1, 0.9);
                        }
                        true
                    } else {
                        false
                    }
                }
            }
        }
        ensure!(self.contains_pane(pane), "pane not found");
        ensure!(adjust(self, pane, amount), "pane has no enclosing split");
        Ok(())
    }
    /// Swap two panes, keeping each pane attached to its own session.
    pub fn swap_panes(&mut self, a: PaneId, b: PaneId) -> Result<()> {
        ensure!(a != b, "panes must be different");
        fn pane(layout: &Layout, target: PaneId) -> Option<Layout> {
            match layout {
                Layout::Pane { pane_id, .. } if *pane_id == target => Some(layout.clone()),
                Layout::Pane { .. } => None,
                Layout::Split { first, second, .. } => {
                    pane(first, target).or_else(|| pane(second, target))
                }
            }
        }
        let left = pane(self, a).context("first pane not found")?;
        let right = pane(self, b).context("second pane not found")?;
        // Replace in two passes using a clone to avoid matching the just-swapped pane.
        fn swap(layout: &mut Layout, a: PaneId, b: PaneId, left: &Layout, right: &Layout) {
            match layout {
                Layout::Pane { pane_id, .. } if *pane_id == a => *layout = right.clone(),
                Layout::Pane { pane_id, .. } if *pane_id == b => *layout = left.clone(),
                Layout::Pane { .. } => {}
                Layout::Split { first, second, .. } => {
                    swap(first, a, b, left, right);
                    swap(second, a, b, left, right);
                }
            }
        }
        swap(self, a, b, &left, &right);
        Ok(())
    }
    /// Compute non-overlapping pane rectangles; each leaf must fit the supplied minimum.
    pub fn placements(
        &self,
        columns: u16,
        lines: u16,
        min_columns: u16,
        min_lines: u16,
    ) -> Result<Vec<Placement>> {
        ensure!(
            min_columns > 0 && min_lines > 0,
            "pane minimum must be nonzero"
        );
        let mut pane_ids = HashSet::new();
        let mut session_ids = HashSet::new();
        let mut count = 0;
        self.validate_node(0, &mut count, &mut pane_ids, &mut session_ids)?;
        let (required_columns, required_lines) =
            self.minimum(u32::from(min_columns), u32::from(min_lines));
        ensure!(
            u32::from(columns) >= required_columns && u32::from(lines) >= required_lines,
            "viewport too small for layout"
        );
        let mut output = Vec::new();
        self.place(
            CellRect {
                x: 0,
                y: 0,
                columns,
                lines,
            },
            min_columns,
            min_lines,
            &mut output,
        );
        Ok(output)
    }
    fn minimum(&self, min_columns: u32, min_lines: u32) -> (u32, u32) {
        match self {
            Self::Pane { .. } => (min_columns, min_lines),
            Self::Split {
                axis,
                first,
                second,
                ..
            } => {
                let a = first.minimum(min_columns, min_lines);
                let b = second.minimum(min_columns, min_lines);
                match axis {
                    Axis::Horizontal => (a.0.saturating_add(b.0), a.1.max(b.1)),
                    Axis::Vertical => (a.0.max(b.0), a.1.saturating_add(b.1)),
                }
            }
        }
    }
    fn place(&self, rect: CellRect, min_columns: u16, min_lines: u16, output: &mut Vec<Placement>) {
        match self {
            Self::Pane {
                pane_id,
                session_id,
                ..
            } => output.push(Placement {
                pane: *pane_id,
                session: *session_id,
                rect,
            }),
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => {
                let minimum =
                    |side: &Layout| side.minimum(u32::from(min_columns), u32::from(min_lines));
                let (a, b) = split_rect(rect, *axis, *ratio, minimum(first), minimum(second));
                first.place(a, min_columns, min_lines, output);
                second.place(b, min_columns, min_lines, output);
            }
        }
    }
    /// The dividers of a viewport laid out as [`Self::placements`] does with panes
    /// as small as one cell, outer splits before the ones inside them.
    pub fn dividers(&self, columns: u16, lines: u16) -> Vec<Divider> {
        fn walk(layout: &Layout, area: CellRect, path: &mut Vec<bool>, out: &mut Vec<Divider>) {
            let Layout::Split {
                axis,
                ratio,
                first,
                second,
            } = layout
            else {
                return;
            };
            let (a, b) = split_rect(
                area,
                *axis,
                *ratio,
                first.minimum(1, 1),
                second.minimum(1, 1),
            );
            out.push(Divider {
                path: path.clone(),
                axis: *axis,
                area,
                at: match axis {
                    Axis::Horizontal => b.x,
                    Axis::Vertical => b.y,
                },
            });
            for (turn, side, rect) in [(false, first, a), (true, second, b)] {
                path.push(turn);
                walk(side, rect, path, out);
                path.pop();
            }
        }
        let mut out = Vec::new();
        if self.placements(columns, lines, 1, 1).is_ok() {
            let area = CellRect {
                x: 0,
                y: 0,
                columns,
                lines,
            };
            walk(self, area, &mut Vec::new(), &mut out);
        }
        out
    }
    /// Move the divider of the split at `path` to `position`, a column or a line of a
    /// viewport of `size` (columns, lines). Each side keeps a tenth of the area, and
    /// room for its panes at `minimum` (columns, lines) each. `false` when nothing moved.
    pub fn move_divider(
        &mut self,
        path: &[bool],
        position: f32,
        size: (u16, u16),
        minimum: (u16, u16),
    ) -> bool {
        let Some(divider) = self
            .dividers(size.0, size.1)
            .into_iter()
            .find(|divider| divider.path == path)
        else {
            return false;
        };
        let mut node = self;
        for &turn in path {
            let Self::Split { first, second, .. } = node else {
                return false;
            };
            node = if turn { second } else { first };
        }
        let Self::Split {
            ratio,
            first,
            second,
            ..
        } = node
        else {
            return false;
        };
        let need = |side: &Layout| side.minimum(u32::from(minimum.0), u32::from(minimum.1));
        let (start, length, first_need, second_need) = match divider.axis {
            Axis::Horizontal => (
                divider.area.x,
                u32::from(divider.area.columns),
                need(first).0,
                need(second).0,
            ),
            Axis::Vertical => (
                divider.area.y,
                u32::from(divider.area.lines),
                need(first).1,
                need(second).1,
            ),
        };
        let tenth = length.div_ceil(10);
        let lowest = tenth.max(first_need);
        let highest = length.saturating_sub(tenth.max(second_need));
        if lowest > highest || !position.is_finite() {
            return false;
        }
        let at = (position - f32::from(start))
            .round()
            .clamp(lowest as f32, highest as f32);
        let moved = at / length as f32;
        if (*ratio - moved).abs() < f32::EPSILON {
            return false;
        }
        *ratio = moved;
        true
    }
    /// Number of panes (leaves) in the layout.
    pub fn pane_count(&self) -> usize {
        match self {
            Self::Pane { .. } => 1,
            Self::Split { first, second, .. } => first.pane_count() + second.pane_count(),
        }
    }
    /// Join another layout to this one under a new root split, e.g. when a
    /// whole tab becomes part of another tab. `other` takes the first side
    /// when `other_first` is set, otherwise the second. Pane and session ids
    /// must not collide and the result must stay within the layout limits;
    /// the layout is unchanged on error.
    pub fn join(&mut self, other: Layout, axis: Axis, ratio: f32, other_first: bool) -> Result<()> {
        ensure!(
            ratio.is_finite() && ratio > 0.0 && ratio < 1.0,
            "split ratio must be finite and between 0 and 1"
        );
        let (first, second) = if other_first {
            (other, self.clone())
        } else {
            (self.clone(), other)
        };
        let candidate = Layout::Split {
            axis,
            ratio,
            first: Box::new(first),
            second: Box::new(second),
        };
        candidate.validate_node(0, &mut 0, &mut HashSet::new(), &mut HashSet::new())?;
        *self = candidate;
        Ok(())
    }
    /// Give every pane new ids, as when a closed tab is opened again with new sessions.
    /// `id` is asked once for each pane, in layout order.
    pub fn renumber(&mut self, id: &mut impl FnMut(PaneId) -> (PaneId, SessionId)) {
        match self {
            Self::Pane {
                pane_id,
                session_id,
                ..
            } => (*pane_id, *session_id) = id(*pane_id),
            Self::Split { first, second, .. } => {
                first.renumber(id);
                second.renumber(id);
            }
        }
    }
    pub fn first_pane(&self) -> PaneId {
        match self {
            Self::Pane { pane_id, .. } => *pane_id,
            Self::Split { first, .. } => first.first_pane(),
        }
    }
    /// Set the ratio at a path where false selects the first child and true the second.
    pub fn set_ratio(&mut self, path: &[bool], ratio: f32) -> Result<()> {
        ensure!(
            ratio.is_finite() && ratio > 0.0 && ratio < 1.0,
            "invalid split ratio"
        );
        let mut node = self;
        for &second in path {
            node = match node {
                Self::Split {
                    first,
                    second: right,
                    ..
                } => {
                    if second {
                        right
                    } else {
                        first
                    }
                }
                Self::Pane { .. } => anyhow::bail!("split path reaches a pane"),
            };
        }
        match node {
            Self::Split { ratio: current, .. } => {
                *current = ratio;
                Ok(())
            }
            Self::Pane { .. } => anyhow::bail!("split path points to a pane"),
        }
    }
    pub fn contains_pane(&self, id: PaneId) -> bool {
        match self {
            Self::Pane { pane_id, .. } => *pane_id == id,
            Self::Split { first, second, .. } => {
                first.contains_pane(id) || second.contains_pane(id)
            }
        }
    }
    /// Replace one leaf with a split, preserving its session on the first side.
    pub fn split(
        &mut self,
        target: PaneId,
        axis: Axis,
        ratio: f32,
        new_pane: PaneId,
        new_session: SessionId,
        session: SessionDescriptor,
    ) -> Result<()> {
        ensure!(
            ratio.is_finite() && ratio > 0.0 && ratio < 1.0,
            "split ratio must be finite and between 0 and 1"
        );
        ensure!(self.contains_pane(target), "pane not found");
        let mut pane_ids = HashSet::new();
        let mut session_ids = HashSet::new();
        let mut count = 0;
        self.validate_node(0, &mut count, &mut pane_ids, &mut session_ids)?;
        ensure!(
            !pane_ids.contains(&new_pane) && !session_ids.contains(&new_session),
            "duplicate pane or session id"
        );
        ensure!(count + 2 <= MAX_NODES, "layout too large");
        let mut candidate = self.clone();
        candidate.split_inner(
            target,
            axis,
            ratio,
            Layout::Pane {
                pane_id: new_pane,
                session_id: new_session,
                session,
            },
        );
        let mut p = HashSet::new();
        let mut s = HashSet::new();
        let mut n = 0;
        candidate.validate_node(0, &mut n, &mut p, &mut s)?;
        *self = candidate;
        Ok(())
    }
    fn split_inner(&mut self, target: PaneId, axis: Axis, ratio: f32, new: Layout) -> bool {
        if matches!(self, Layout::Pane { pane_id, .. } if *pane_id == target) {
            *self = Layout::Split {
                axis,
                ratio,
                first: Box::new(self.clone()),
                second: Box::new(new),
            };
            true
        } else if let Layout::Split { first, second, .. } = self {
            if first.contains_pane(target) {
                first.split_inner(target, axis, ratio, new)
            } else {
                second.split_inner(target, axis, ratio, new)
            }
        } else {
            false
        }
    }
    /// Remove a leaf and collapse its parent. Removing the final leaf is rejected.
    pub fn remove(&mut self, target: PaneId) -> Result<()> {
        ensure!(self.contains_pane(target), "pane not found");
        ensure!(
            !matches!(self, Layout::Pane { .. }),
            "cannot remove the last pane"
        );
        let replacement = self
            .clone()
            .without(target)
            .context("cannot remove the last pane")?;
        *self = replacement;
        Ok(())
    }
    fn without(self, target: PaneId) -> Option<Self> {
        match self {
            Self::Pane { pane_id, .. } if pane_id == target => None,
            Self::Pane { .. } => Some(self),
            Self::Split {
                axis,
                ratio,
                first,
                second,
            } => match (first.without(target), second.without(target)) {
                (Some(a), Some(b)) => Some(Self::Split {
                    axis,
                    ratio,
                    first: Box::new(a),
                    second: Box::new(b),
                }),
                (Some(a), None) | (None, Some(a)) => Some(a),
                (None, None) => None,
            },
        }
    }
    fn validate_node(
        &self,
        depth: usize,
        count: &mut usize,
        panes: &mut HashSet<PaneId>,
        sessions: &mut HashSet<SessionId>,
    ) -> Result<()> {
        *count += 1;
        ensure!(
            *count <= MAX_NODES && depth <= MAX_DEPTH,
            "layout exceeds limits"
        );
        match self {
            Self::Pane {
                pane_id,
                session_id,
                session,
            } => {
                ensure!(
                    pane_id.0 != 0 && panes.insert(*pane_id),
                    "invalid or duplicate pane id"
                );
                ensure!(
                    session_id.0 != 0 && sessions.insert(*session_id),
                    "invalid or duplicate session id"
                );
                if let Some(profile) = &session.profile {
                    ensure!(!profile.trim().is_empty(), "empty profile");
                }
                if let Some(directory) = &session.directory {
                    ensure!(!directory.as_os_str().is_empty(), "empty directory");
                }
                if let Some(command) = &session.startup_command {
                    ensure!(!command.trim().is_empty(), "empty startup command");
                }
            }
            Self::Split {
                ratio,
                first,
                second,
                ..
            } => {
                ensure!(
                    ratio.is_finite() && *ratio > 0.0 && *ratio < 1.0,
                    "invalid split ratio"
                );
                first.validate_node(depth + 1, count, panes, sessions)?;
                second.validate_node(depth + 1, count, panes, sessions)?;
            }
        }
        Ok(())
    }
}
impl WorkspaceState {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.version == VERSION,
            "unsupported workspace version {}",
            self.version
        );
        ensure!(!self.workspaces.is_empty(), "workspace list is empty");
        let mut workspace_ids = HashSet::new();
        let mut tab_ids = HashSet::new();
        let mut pane_ids = HashSet::new();
        let mut session_ids = HashSet::new();
        let mut nodes = 0;
        for workspace in &self.workspaces {
            ensure!(
                workspace.id.0 != 0 && workspace_ids.insert(workspace.id),
                "invalid or duplicate workspace id"
            );
            ensure!(!workspace.name.trim().is_empty(), "empty workspace name");
            ensure!(
                workspace
                    .tabs
                    .iter()
                    .any(|tab| tab.id == workspace.active_tab),
                "active tab missing"
            );
            for tab in &workspace.tabs {
                ensure!(
                    tab.id.0 != 0 && tab_ids.insert(tab.id),
                    "invalid or duplicate tab id"
                );
                ensure!(
                    tab.name
                        .iter()
                        .chain(tab.panes.iter().filter_map(|pane| pane.name.as_ref()))
                        .all(|name| !name.trim().is_empty()),
                    "empty tab or pane name"
                );
                tab.layout
                    .validate_node(0, &mut nodes, &mut pane_ids, &mut session_ids)?;
                ensure!(
                    tab.layout.contains_pane(tab.focused),
                    "focused pane missing"
                );
            }
        }
        ensure!(
            workspace_ids.contains(&self.active_workspace),
            "active workspace missing"
        );
        Ok(())
    }
    /// Apply an edit only when the resulting state preserves all invariants.
    fn transaction(&mut self, edit: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let mut candidate = self.clone();
        edit(&mut candidate)?;
        candidate.validate()?;
        *self = candidate;
        Ok(())
    }
    pub fn create_workspace(&mut self, workspace: Workspace) -> Result<()> {
        self.transaction(|state| {
            state.active_workspace = workspace.id;
            state.workspaces.push(workspace);
            Ok(())
        })
    }
    pub fn switch_workspace(&mut self, id: WorkspaceId) -> Result<()> {
        self.transaction(|state| {
            state.active_workspace = id;
            Ok(())
        })
    }
    pub fn rename_workspace(&mut self, id: WorkspaceId, name: String) -> Result<()> {
        self.transaction(|state| {
            state
                .workspaces
                .iter_mut()
                .find(|w| w.id == id)
                .context("workspace not found")?
                .name = name;
            Ok(())
        })
    }
    pub fn delete_workspace(&mut self, id: WorkspaceId) -> Result<()> {
        self.transaction(|state| {
            ensure!(
                state.workspaces.len() > 1,
                "cannot delete the last workspace"
            );
            let index = state
                .workspaces
                .iter()
                .position(|w| w.id == id)
                .context("workspace not found")?;
            state.workspaces.remove(index);
            if state.active_workspace == id {
                state.active_workspace = state.workspaces[index.min(state.workspaces.len() - 1)].id;
            }
            Ok(())
        })
    }
    pub fn focus_pane(&mut self, workspace: WorkspaceId, tab: TabId, pane: PaneId) -> Result<()> {
        self.transaction(|state| {
            let tab = state
                .workspaces
                .iter_mut()
                .find(|w| w.id == workspace)
                .context("workspace not found")?
                .tabs
                .iter_mut()
                .find(|t| t.id == tab)
                .context("tab not found")?;
            tab.focused = pane;
            Ok(())
        })
    }
    pub fn split_pane(
        &mut self,
        workspace: WorkspaceId,
        tab: TabId,
        target: PaneId,
        axis: Axis,
        ratio: f32,
        new: (PaneId, SessionId, SessionDescriptor),
    ) -> Result<()> {
        self.transaction(|state| {
            let tab = state
                .workspaces
                .iter_mut()
                .find(|w| w.id == workspace)
                .context("workspace not found")?
                .tabs
                .iter_mut()
                .find(|t| t.id == tab)
                .context("tab not found")?;
            tab.layout.split(target, axis, ratio, new.0, new.1, new.2)?;
            tab.focused = new.0;
            Ok(())
        })
    }
    pub fn remove_pane(
        &mut self,
        workspace: WorkspaceId,
        tab: TabId,
        target: PaneId,
    ) -> Result<()> {
        self.transaction(|state| {
            let tab = state
                .workspaces
                .iter_mut()
                .find(|w| w.id == workspace)
                .context("workspace not found")?
                .tabs
                .iter_mut()
                .find(|t| t.id == tab)
                .context("tab not found")?;
            tab.layout.remove(target)?;
            if tab.focused == target {
                tab.focused = tab.layout.first_pane();
            }
            Ok(())
        })
    }
    pub fn resize_split(
        &mut self,
        workspace: WorkspaceId,
        tab: TabId,
        path: &[bool],
        ratio: f32,
    ) -> Result<()> {
        self.transaction(|state| {
            let tab = state
                .workspaces
                .iter_mut()
                .find(|w| w.id == workspace)
                .context("workspace not found")?
                .tabs
                .iter_mut()
                .find(|t| t.id == tab)
                .context("tab not found")?;
            tab.layout.set_ratio(path, ratio)
        })
    }
    pub fn create_tab(&mut self, workspace: WorkspaceId, tab: Tab) -> Result<()> {
        self.transaction(|state| {
            let w = state
                .workspaces
                .iter_mut()
                .find(|w| w.id == workspace)
                .context("workspace not found")?;
            w.active_tab = tab.id;
            w.tabs.push(tab);
            Ok(())
        })
    }
    pub fn select_tab(&mut self, workspace: WorkspaceId, tab: TabId) -> Result<()> {
        self.transaction(|state| {
            let w = state
                .workspaces
                .iter_mut()
                .find(|w| w.id == workspace)
                .context("workspace not found")?;
            w.active_tab = tab;
            Ok(())
        })
    }
    pub fn rename_tab(&mut self, workspace: WorkspaceId, tab: TabId, name: String) -> Result<()> {
        self.transaction(|state| {
            let w = state
                .workspaces
                .iter_mut()
                .find(|w| w.id == workspace)
                .context("workspace not found")?;
            w.tabs
                .iter_mut()
                .find(|t| t.id == tab)
                .context("tab not found")?
                .name = Some(name);
            Ok(())
        })
    }
    pub fn reorder_tab(&mut self, workspace: WorkspaceId, tab: TabId, index: usize) -> Result<()> {
        self.transaction(|state| {
            let w = state
                .workspaces
                .iter_mut()
                .find(|w| w.id == workspace)
                .context("workspace not found")?;
            ensure!(index < w.tabs.len(), "tab index out of range");
            let old = w
                .tabs
                .iter()
                .position(|t| t.id == tab)
                .context("tab not found")?;
            let tab = w.tabs.remove(old);
            w.tabs.insert(index, tab);
            Ok(())
        })
    }
    pub fn close_tab(&mut self, workspace: WorkspaceId, tab: TabId) -> Result<()> {
        self.transaction(|state| {
            let w = state
                .workspaces
                .iter_mut()
                .find(|w| w.id == workspace)
                .context("workspace not found")?;
            ensure!(w.tabs.len() > 1, "cannot close the last tab");
            let index = w
                .tabs
                .iter()
                .position(|t| t.id == tab)
                .context("tab not found")?;
            w.tabs.remove(index);
            if w.active_tab == tab {
                w.active_tab = w.tabs[index.min(w.tabs.len() - 1)].id;
            }
            Ok(())
        })
    }
    pub fn load(path: &Path) -> Result<Option<Self>> {
        let file = match fs::File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        let mut bytes = Vec::new();
        file.take((MAX_STATE_BYTES + 1) as u64)
            .read_to_end(&mut bytes)
            .context("reading workspace state")?;
        ensure!(
            bytes.len() <= MAX_STATE_BYTES,
            "workspace state exceeds size limit"
        );
        let text = std::str::from_utf8(&bytes).context("workspace state is not UTF-8")?;
        let state: Self = toml::from_str(text).context("parsing workspace state")?;
        state.validate()?;
        Ok(Some(state))
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        self.validate()?;
        let serialized = toml::to_string_pretty(self).context("serializing workspace state")?;
        ensure!(
            serialized.len() <= MAX_STATE_BYTES,
            "workspace state exceeds size limit"
        );
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        fs::create_dir_all(parent).context("creating workspace state directory")?;
        let mut temporary =
            tempfile::NamedTempFile::new_in(parent).context("creating workspace temporary file")?;
        temporary
            .write_all(serialized.as_bytes())
            .context("writing workspace state")?;
        temporary
            .as_file()
            .sync_all()
            .context("syncing workspace state")?;
        temporary
            .persist(path)
            .map_err(|e| e.error)
            .context("replacing workspace state")?;
        Ok(())
    }
}

/// Move a file that cannot be used out of the way, never deleting it: next to it, with a
/// `.broken` suffix (`.broken-2`, `.broken-3`… when that name is taken).
pub fn set_aside(path: &Path) -> Result<PathBuf> {
    let name = path.file_name().context("state path has no file name")?;
    let aside = (1..)
        .map(|number| {
            let mut aside = name.to_os_string();
            aside.push(".broken");
            if number > 1 {
                aside.push(format!("-{number}"));
            }
            path.with_file_name(aside)
        })
        .find(|aside| !aside.exists())
        .context("no free name to move the state file to")?;
    fs::rename(path, &aside)
        .with_context(|| format!("moving {} to {}", path.display(), aside.display()))?;
    Ok(aside)
}
