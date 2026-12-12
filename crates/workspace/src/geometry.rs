//! Screen geometry of panes: which pane lies in a direction, and moving a pane there.
//! Pure functions over rectangles, independent of any GUI toolkit.
use crate::{Direction, Layout, PaneId};
use anyhow::Result;

/// Position and size of a pane in window pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaneBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}


/// The pane next to `focused` in `direction`, preferring the closest and best aligned one.
pub fn pane_in_direction(
    placements: &[(PaneId, PaneBounds)],
    focused: PaneId,
    direction: Direction,
) -> Option<PaneId> {
    let current = placements.iter().find(|(id, _)| *id == focused)?.1;
    let center_x = current.x + current.width / 2.;
    let center_y = current.y + current.height / 2.;
    placements
        .iter()
        .filter(|(id, _)| *id != focused)
        .filter_map(|(id, candidate)| {
            let x = candidate.x + candidate.width / 2.;
            let y = candidate.y + candidate.height / 2.;
            let overlap_y = candidate.y < current.y + current.height
                && candidate.y + candidate.height > current.y;
            let overlap_x = candidate.x < current.x + current.width
                && candidate.x + candidate.width > current.x;
            let (distance, alignment) = match direction {
                Direction::Left if overlap_y && candidate.x + candidate.width <= current.x => (
                    current.x - candidate.x - candidate.width,
                    (center_y - y).abs(),
                ),
                Direction::Right if overlap_y && candidate.x >= current.x + current.width => (
                    candidate.x - current.x - current.width,
                    (center_y - y).abs(),
                ),
                Direction::Up if overlap_x && candidate.y + candidate.height <= current.y => (
                    current.y - candidate.y - candidate.height,
                    (center_x - x).abs(),
                ),
                Direction::Down if overlap_x && candidate.y >= current.y + current.height => (
                    candidate.y - current.y - current.height,
                    (center_x - x).abs(),
                ),
                _ => return None,
            };
            Some((*id, distance, alignment))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.2.total_cmp(&b.2)))
        .map(|(id, _, _)| id)
}

pub fn move_pane_in_direction(
    layout: &mut Layout,
    placements: &[(PaneId, PaneBounds)],
    pane: PaneId,
    direction: Direction,
) -> Result<bool> {
    if let Some(target) = pane_in_direction(placements, pane, direction) {
        layout.swap_panes(pane, target)?;
        return Ok(true);
    }
    let Some(current) = placements
        .iter()
        .find(|(id, _)| *id == pane)
        .map(|(_, b)| *b)
    else {
        return Ok(false);
    };
    let nearest = placements
        .iter()
        .filter(|(id, _)| *id != pane)
        .min_by(|(_, a), (_, b)| {
            let distance = |candidate: &PaneBounds| {
                let dx = (current.x - (candidate.x + candidate.width))
                    .max(candidate.x - (current.x + current.width))
                    .max(0.);
                let dy = (current.y - (candidate.y + candidate.height))
                    .max(candidate.y - (current.y + current.height))
                    .max(0.);
                let cx = current.x + current.width / 2. - candidate.x - candidate.width / 2.;
                let cy = current.y + current.height / 2. - candidate.y - candidate.height / 2.;
                (dx * dx + dy * dy, cx * cx + cy * cy)
            };
            let a = distance(a);
            let b = distance(b);
            a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1))
        });
    if let Some((target, _)) = nearest {
        layout.place_pane_next_to(pane, *target, direction)?;
        return Ok(true);
    }
    Ok(false)
}

