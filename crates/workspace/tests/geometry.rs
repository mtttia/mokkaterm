use mokkaterm_workspace::{Axis, Direction, Layout, PaneId, SessionDescriptor, SessionId};
use mokkaterm_workspace::geometry::{PaneBounds, move_pane_in_direction, pane_in_direction};

#[test]
fn directional_focus_prefers_aligned_neighbours() {
    let panes = [
        (
            PaneId(1),
            PaneBounds {
                x: 0.,
                y: 0.,
                width: 100.,
                height: 100.,
            },
        ),
        (
            PaneId(2),
            PaneBounds {
                x: 102.,
                y: 0.,
                width: 100.,
                height: 48.,
            },
        ),
        (
            PaneId(3),
            PaneBounds {
                x: 102.,
                y: 52.,
                width: 100.,
                height: 48.,
            },
        ),
    ];
    assert_eq!(
        pane_in_direction(&panes, PaneId(2), Direction::Down),
        Some(PaneId(3))
    );
    assert_eq!(
        pane_in_direction(&panes, PaneId(3), Direction::Up),
        Some(PaneId(2))
    );
    assert_eq!(
        pane_in_direction(&panes, PaneId(3), Direction::Left),
        Some(PaneId(1))
    );
    assert_eq!(pane_in_direction(&panes, PaneId(1), Direction::Left), None);
    let diagonal = [
        (
            PaneId(1),
            PaneBounds {
                x: 0.,
                y: 0.,
                width: 200.,
                height: 50.,
            },
        ),
        (
            PaneId(2),
            PaneBounds {
                x: 100.,
                y: 50.,
                width: 100.,
                height: 50.,
            },
        ),
    ];
    assert_eq!(
        pane_in_direction(&diagonal, PaneId(2), Direction::Left),
        None
    );
    assert_eq!(
        pane_in_direction(&diagonal, PaneId(2), Direction::Up),
        Some(PaneId(1))
    );
}
#[test]
fn moving_a_pane_swaps_positions_without_swapping_sessions() -> anyhow::Result<()> {
    let mut layout = Layout::Pane {
        pane_id: PaneId(1),
        session_id: SessionId(1),
        session: SessionDescriptor::default(),
    };
    layout.split(
        PaneId(1),
        Axis::Horizontal,
        0.5,
        PaneId(2),
        SessionId(2),
        SessionDescriptor::default(),
    )?;
    let before = layout.placements(100, 50, 1, 1)?;
    let bounds: Vec<_> = before
        .iter()
        .map(|p| {
            (
                p.pane,
                PaneBounds {
                    x: p.rect.x as f32,
                    y: p.rect.y as f32,
                    width: p.rect.columns as f32,
                    height: p.rect.lines as f32,
                },
            )
        })
        .collect();
    let target =
        pane_in_direction(&bounds, PaneId(1), Direction::Right).expect("pane to the right");
    layout.swap_panes(PaneId(1), target)?;
    let after = layout.placements(100, 50, 1, 1)?;
    assert_eq!((after[0].pane, after[0].session), (PaneId(2), SessionId(2)));
    assert_eq!((after[1].pane, after[1].session), (PaneId(1), SessionId(1)));
    assert!(after[1].rect.x > before[0].rect.x);
    Ok(())
}
#[test]
fn moving_stacked_panes_reorients_layout_in_all_directions() -> anyhow::Result<()> {
    let mut layout = Layout::Pane {
        pane_id: PaneId(1),
        session_id: SessionId(1),
        session: SessionDescriptor::default(),
    };
    layout.split(
        PaneId(1),
        Axis::Vertical,
        0.5,
        PaneId(2),
        SessionId(2),
        SessionDescriptor::default(),
    )?;
    for (direction, expected_first) in [
        (Direction::Left, PaneId(2)),
        (Direction::Down, PaneId(1)),
        (Direction::Up, PaneId(2)),
        (Direction::Right, PaneId(1)),
    ] {
        let positions: Vec<_> = layout
            .placements(100, 100, 1, 1)?
            .iter()
            .map(|p| {
                (
                    p.pane,
                    PaneBounds {
                        x: p.rect.x as f32,
                        y: p.rect.y as f32,
                        width: p.rect.columns as f32,
                        height: p.rect.lines as f32,
                    },
                )
            })
            .collect();
        assert!(move_pane_in_direction(
            &mut layout,
            &positions,
            PaneId(2),
            direction
        )?);
        let moved = layout.placements(100, 100, 1, 1)?;
        assert_eq!(moved[0].pane, expected_first, "{direction:?}");
        for p in moved {
            assert_eq!(p.pane.0, p.session.0, "session moved away from pane");
        }
    }
    Ok(())
}
