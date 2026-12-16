use mokkaterm_workspace::{
    Axis, Layout, PaneId, PaneLabel, SessionDescriptor, SessionId, Tab, TabId, VERSION, Workspace,
    WorkspaceId, WorkspaceState, set_aside,
};

fn pane(n: u64) -> Layout {
    Layout::Pane {
        pane_id: PaneId(n),
        session_id: SessionId(n),
        session: SessionDescriptor::default(),
    }
}
fn state() -> WorkspaceState {
    WorkspaceState {
        version: VERSION,
        active_workspace: WorkspaceId(1),
        workspaces: vec![Workspace {
            id: WorkspaceId(1),
            name: "Development".into(),
            active_tab: TabId(1),
            tabs: vec![Tab {
                id: TabId(1),
                name: Some("Shell".into()),
                number: 1,
                focused: PaneId(1),
                maximized: false,
                next_pane_number: 2,
                layout: pane(1),
                panes: Vec::new(),
            }],
        }],
    }
}
#[test]
fn nested_split_and_removal_collapse_tree() -> anyhow::Result<()> {
    let mut layout = pane(1);
    layout.split(
        PaneId(1),
        Axis::Horizontal,
        0.4,
        PaneId(2),
        SessionId(2),
        SessionDescriptor::default(),
    )?;
    layout.split(
        PaneId(2),
        Axis::Vertical,
        0.5,
        PaneId(3),
        SessionId(3),
        SessionDescriptor::default(),
    )?;
    assert!(layout.contains_pane(PaneId(3)));
    layout.remove(PaneId(2))?;
    assert!(!layout.contains_pane(PaneId(2)));
    assert!(layout.contains_pane(PaneId(3)));
    layout.remove(PaneId(3))?;
    assert_eq!(layout, pane(1));
    assert!(layout.remove(PaneId(1)).is_err());
    Ok(())
}
#[test]
fn invalid_edits_leave_layout_unchanged() {
    let mut layout = pane(1);
    let original = layout.clone();
    for ratio in [0.0, 1.0, f32::NAN, f32::INFINITY] {
        assert!(
            layout
                .split(
                    PaneId(1),
                    Axis::Horizontal,
                    ratio,
                    PaneId(2),
                    SessionId(2),
                    SessionDescriptor::default()
                )
                .is_err()
        );
        assert_eq!(layout, original);
    }
    assert!(
        layout
            .split(
                PaneId(1),
                Axis::Vertical,
                0.5,
                PaneId(1),
                SessionId(2),
                SessionDescriptor::default()
            )
            .is_err()
    );
    assert!(
        layout
            .split(
                PaneId(9),
                Axis::Vertical,
                0.5,
                PaneId(2),
                SessionId(2),
                SessionDescriptor::default()
            )
            .is_err()
    );
    assert_eq!(layout, original);
}
#[test]
fn state_round_trips_and_rejects_corruption_and_invalid_references() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("state/workspaces.toml");
    assert!(WorkspaceState::load(&path)?.is_none());
    let mut expected = state();
    expected.workspaces[0].tabs[0].layout.split(
        PaneId(1),
        Axis::Vertical,
        0.5,
        PaneId(2),
        SessionId(2),
        SessionDescriptor::default(),
    )?;
    expected.save(&path)?;
    assert_eq!(WorkspaceState::load(&path)?, Some(expected.clone()));
    expected.workspaces[0].tabs[0].focused = PaneId(99);
    assert!(expected.save(&path).is_err());
    assert!(WorkspaceState::load(&path)?.is_some());
    std::fs::write(&path, "not = [ valid")?;
    assert!(WorkspaceState::load(&path).is_err());
    Ok(())
}
#[test]
fn state_rejects_duplicate_sessions_and_invalid_active_workspace() {
    let mut s = state();
    let mut duplicate = s.workspaces[0].tabs[0].clone();
    duplicate.id = TabId(2);
    s.workspaces[0].tabs.push(duplicate);
    assert!(s.validate().is_err());
    s.workspaces[0].tabs.pop();
    s.active_workspace = WorkspaceId(99);
    assert!(s.validate().is_err());
}

#[test]
fn workspace_and_tab_operations_preserve_invariants() -> anyhow::Result<()> {
    let mut s = state();
    let other = Workspace {
        id: WorkspaceId(2),
        name: "Personal".into(),
        active_tab: TabId(2),
        tabs: vec![Tab {
            id: TabId(2),
            name: Some("Second".into()),
            number: 1,
            focused: PaneId(2),
            maximized: false,
            next_pane_number: 2,
            layout: pane(2),
            panes: Vec::new(),
        }],
    };
    s.create_workspace(other)?;
    assert_eq!(s.active_workspace, WorkspaceId(2));
    s.switch_workspace(WorkspaceId(1))?;
    let new_tab = Tab {
        id: TabId(3),
        name: Some("logs".into()),
        number: 1,
        focused: PaneId(3),
        maximized: false,
        next_pane_number: 2,
        layout: pane(3),
        panes: Vec::new(),
    };
    s.create_tab(WorkspaceId(1), new_tab)?;
    s.rename_tab(WorkspaceId(1), TabId(3), "Logs".into())?;
    s.reorder_tab(WorkspaceId(1), TabId(3), 0)?;
    assert_eq!(s.workspaces[0].tabs[0].id, TabId(3));
    s.select_tab(WorkspaceId(1), TabId(1))?;
    s.close_tab(WorkspaceId(1), TabId(1))?;
    assert_eq!(s.workspaces[0].active_tab, TabId(3));
    let previous = s.clone();
    assert!(s.rename_workspace(WorkspaceId(1), " ".into()).is_err());
    assert_eq!(s, previous);
    s.delete_workspace(WorkspaceId(1))?;
    assert_eq!(s.active_workspace, WorkspaceId(2));
    assert!(s.delete_workspace(WorkspaceId(2)).is_err());
    Ok(())
}

#[test]
fn layout_placements_obey_axis_minimum_and_cover_viewport() -> anyhow::Result<()> {
    let mut layout = pane(1);
    layout.split(
        PaneId(1),
        Axis::Horizontal,
        0.99,
        PaneId(2),
        SessionId(2),
        SessionDescriptor::default(),
    )?;
    layout.split(
        PaneId(2),
        Axis::Vertical,
        0.5,
        PaneId(3),
        SessionId(3),
        SessionDescriptor::default(),
    )?;
    let positions = layout.placements(80, 24, 10, 4)?;
    assert_eq!(positions.len(), 3);
    assert_eq!(positions[0].rect.columns, 70);
    assert_eq!(positions[1].rect.columns, 10);
    assert_eq!(positions[1].rect.lines + positions[2].rect.lines, 24);
    assert_eq!(positions[1].rect.x, 70);
    assert_eq!(positions[2].rect.y, positions[1].rect.lines);
    assert!(layout.placements(19, 24, 10, 4).is_err());
    assert!(layout.placements(80, 7, 10, 4).is_err());
    Ok(())
}

#[test]
fn state_load_rejects_oversized_files() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("huge.toml");
    std::fs::write(&path, vec![b'x'; 4 * 1024 * 1024 + 1])?;
    assert!(WorkspaceState::load(&path).is_err());
    Ok(())
}

#[test]
fn state_split_focus_resize_and_removal_are_transactional() -> anyhow::Result<()> {
    let mut s = state();
    s.split_pane(
        WorkspaceId(1),
        TabId(1),
        PaneId(1),
        Axis::Horizontal,
        0.5,
        (PaneId(2), SessionId(2), SessionDescriptor::default()),
    )?;
    assert_eq!(s.workspaces[0].tabs[0].focused, PaneId(2));
    s.resize_split(WorkspaceId(1), TabId(1), &[], 0.25)?;
    let before = s.clone();
    assert!(
        s.resize_split(WorkspaceId(1), TabId(1), &[false], 0.4)
            .is_err()
    );
    assert!(s.focus_pane(WorkspaceId(1), TabId(1), PaneId(99)).is_err());
    assert_eq!(s, before);
    s.remove_pane(WorkspaceId(1), TabId(1), PaneId(2))?;
    assert_eq!(s.workspaces[0].tabs[0].focused, PaneId(1));
    assert_eq!(s.workspaces[0].tabs[0].layout, pane(1));
    Ok(())
}

#[test]
fn resizing_and_swapping_panes_preserve_sessions() -> anyhow::Result<()> {
    let mut layout = pane(1);
    layout.split(
        PaneId(1),
        Axis::Horizontal,
        0.5,
        PaneId(2),
        SessionId(2),
        SessionDescriptor::default(),
    )?;
    let before = layout.placements(100, 30, 1, 1)?;
    layout.resize_pane(PaneId(1), 0.1)?;
    let grown = layout.placements(100, 30, 1, 1)?;
    assert!(grown[0].rect.columns > before[0].rect.columns);
    layout.swap_panes(PaneId(1), PaneId(2))?;
    let moved = layout.placements(100, 30, 1, 1)?;
    assert_eq!((moved[0].pane, moved[0].session), (PaneId(2), SessionId(2)));
    assert_eq!((moved[1].pane, moved[1].session), (PaneId(1), SessionId(1)));
    let original = layout.clone();
    assert!(layout.swap_panes(PaneId(1), PaneId(9)).is_err());
    assert!(layout.resize_pane(PaneId(9), 0.1).is_err());
    assert_eq!(layout, original);
    Ok(())
}

#[test]
fn directional_resize_uses_the_requested_edge() -> anyhow::Result<()> {
    use mokkaterm_workspace::Direction;
    let mut layout = pane(1);
    layout.split(
        PaneId(1),
        Axis::Horizontal,
        0.5,
        PaneId(2),
        SessionId(2),
        SessionDescriptor::default(),
    )?;
    layout.split(
        PaneId(2),
        Axis::Vertical,
        0.5,
        PaneId(3),
        SessionId(3),
        SessionDescriptor::default(),
    )?;
    let original = layout.placements(100, 100, 1, 1)?;
    assert!(!layout.resize_edge(PaneId(1), Direction::Left, true, 0.1)?);
    assert!(layout.resize_edge(PaneId(3), Direction::Up, true, 0.1)?);
    let grown = layout.placements(100, 100, 1, 1)?;
    assert!(grown[2].rect.lines > original[2].rect.lines);
    assert!(layout.resize_edge(PaneId(3), Direction::Up, false, 0.1)?);
    assert_eq!(layout.placements(100, 100, 1, 1)?, original);
    assert!(layout.resize_edge(PaneId(3), Direction::Left, true, 0.1)?);
    let widened = layout.placements(100, 100, 1, 1)?;
    assert!(widened[2].rect.columns > original[2].rect.columns);
    assert!(
        layout
            .resize_edge(PaneId(3), Direction::Down, true, 0.1)
            .is_ok_and(|v| !v)
    );
    assert!(
        layout
            .resize_edge(PaneId(9), Direction::Up, true, 0.1)
            .is_err()
    );
    Ok(())
}

#[test]
fn reorienting_panes_preserves_descriptors_and_rejects_invalid_targets() -> anyhow::Result<()> {
    use mokkaterm_workspace::Direction;
    let mut layout = Layout::Pane {
        pane_id: PaneId(1),
        session_id: SessionId(1),
        session: SessionDescriptor {
            profile: Some("work".into()),
            ..Default::default()
        },
    };
    layout.split(
        PaneId(1),
        Axis::Vertical,
        0.5,
        PaneId(2),
        SessionId(2),
        SessionDescriptor {
            profile: Some("other".into()),
            ..Default::default()
        },
    )?;
    layout.place_pane_next_to(PaneId(2), PaneId(1), Direction::Left)?;
    let placements = layout.placements(100, 80, 1, 1)?;
    assert_eq!(
        (placements[0].pane, placements[0].session),
        (PaneId(2), SessionId(2))
    );
    assert_eq!(
        (placements[1].pane, placements[1].session),
        (PaneId(1), SessionId(1))
    );
    assert_eq!(placements[0].rect.y, placements[1].rect.y);
    let serialized = toml::to_string(&layout)?;
    assert!(serialized.contains("work"));
    assert!(serialized.contains("other"));
    let before = layout.clone();
    assert!(
        layout
            .place_pane_next_to(PaneId(2), PaneId(99), Direction::Up)
            .is_err()
    );
    assert!(
        layout
            .place_pane_next_to(PaneId(1), PaneId(1), Direction::Right)
            .is_err()
    );
    assert_eq!(layout, before);
    Ok(())
}
#[test]
fn joining_layouts_keeps_every_pane_and_rejects_collisions() -> anyhow::Result<()> {
    let mut target = pane(1);
    target.split(
        PaneId(1),
        Axis::Vertical,
        0.5,
        PaneId(2),
        SessionId(2),
        SessionDescriptor::default(),
    )?;
    assert_eq!(target.pane_count(), 2);

    // The joined layout lands on the requested side, with its internal split intact.
    let mut other = pane(3);
    other.split(
        PaneId(3),
        Axis::Horizontal,
        0.3,
        PaneId(4),
        SessionId(4),
        SessionDescriptor::default(),
    )?;
    let mut after = target.clone();
    after.join(other.clone(), Axis::Horizontal, 0.5, false)?;
    assert_eq!(after.pane_count(), 4);
    let order: Vec<_> = after
        .placements(200, 100, 1, 1)?
        .iter()
        .map(|p| p.pane)
        .collect();
    assert_eq!(order, [PaneId(1), PaneId(2), PaneId(3), PaneId(4)]);
    assert_eq!(after.first_pane(), PaneId(1));

    let mut before = target.clone();
    before.join(other, Axis::Horizontal, 0.5, true)?;
    assert_eq!(before.first_pane(), PaneId(3));
    assert_eq!(before.pane_count(), 4);

    // Colliding ids or an invalid ratio leave the layout untouched.
    let snapshot = target.clone();
    assert!(target.join(pane(2), Axis::Horizontal, 0.5, false).is_err());
    assert!(
        target
            .join(
                Layout::Pane {
                    pane_id: PaneId(9),
                    session_id: SessionId(1),
                    session: SessionDescriptor::default(),
                },
                Axis::Horizontal,
                0.5,
                false
            )
            .is_err()
    );
    assert!(target.join(pane(9), Axis::Horizontal, 1.0, false).is_err());
    assert_eq!(target, snapshot);
    Ok(())
}

#[test]
fn renumbering_keeps_the_shape_and_asks_once_for_each_pane() {
    let mut layout = pane(1);
    layout
        .split(
            PaneId(1),
            Axis::Vertical,
            0.3,
            PaneId(2),
            SessionId(2),
            SessionDescriptor::default(),
        )
        .unwrap();
    let mut asked = Vec::new();
    layout.renumber(&mut |old| {
        asked.push(old);
        (PaneId(old.0 + 10), SessionId(old.0 + 20))
    });
    assert_eq!(asked, [PaneId(1), PaneId(2)]);
    assert!(layout.contains_pane(PaneId(11)) && layout.contains_pane(PaneId(12)));
    let Layout::Split { ratio, axis, .. } = &layout else {
        panic!("{layout:?}");
    };
    assert_eq!((*ratio, *axis), (0.3, Axis::Vertical));
}

/// Pane 1 beside a stack of panes 2 and 3.
fn beside_a_stack() -> Layout {
    let mut layout = pane(1);
    for (target, axis, new) in [(1, Axis::Horizontal, 2), (2, Axis::Vertical, 3)] {
        layout
            .split(
                PaneId(target),
                axis,
                0.5,
                PaneId(new),
                SessionId(new),
                SessionDescriptor::default(),
            )
            .unwrap();
    }
    layout
}

fn rect_of(layout: &Layout, pane: u64) -> (u16, u16, u16, u16) {
    let rect = layout
        .placements(1000, 600, 1, 1)
        .unwrap()
        .into_iter()
        .find(|placement| placement.pane == PaneId(pane))
        .unwrap()
        .rect;
    (rect.x, rect.y, rect.columns, rect.lines)
}

#[test]
fn every_split_has_a_divider_where_its_second_side_starts() {
    let dividers = beside_a_stack().dividers(1000, 600);
    assert_eq!(dividers.len(), 2);
    let (outer, inner) = (&dividers[0], &dividers[1]);
    assert_eq!(
        (outer.path.clone(), outer.axis, outer.at),
        (vec![], Axis::Horizontal, 500)
    );
    assert_eq!(
        (inner.path.clone(), inner.axis, inner.at),
        (vec![true], Axis::Vertical, 300)
    );
    // The inner one only spans the side it divides.
    assert_eq!((inner.area.x, inner.area.columns), (500, 500));
    assert!(pane(1).dividers(1000, 600).is_empty());
}

#[test]
fn dragging_a_divider_moves_only_its_split() {
    let mut layout = beside_a_stack();
    assert!(layout.move_divider(&[true], 420., (1000, 600), (80, 60)));
    assert_eq!(rect_of(&layout, 1), (0, 0, 500, 600));
    assert_eq!(rect_of(&layout, 2), (500, 0, 500, 420));
    assert_eq!(rect_of(&layout, 3), (500, 420, 500, 180));
    assert!(layout.move_divider(&[], 333., (1000, 600), (80, 60)));
    assert_eq!(rect_of(&layout, 1), (0, 0, 333, 600));
    assert_eq!(rect_of(&layout, 2), (333, 0, 667, 420));
    // Nothing changes when the pointer stays put.
    assert!(!layout.move_divider(&[], 333., (1000, 600), (80, 60)));
}

#[test]
fn a_dragged_divider_leaves_room_on_both_sides() {
    let mut layout = beside_a_stack();
    // A tenth of the area, or what the panes of that side need if that is more.
    layout.move_divider(&[], -50., (1000, 600), (80, 60));
    assert_eq!(rect_of(&layout, 1).2, 100);
    layout.move_divider(&[], 5000., (1000, 600), (150, 60));
    assert_eq!(rect_of(&layout, 1).2, 850);
    layout.move_divider(&[true], 0., (1000, 600), (80, 200));
    assert_eq!(rect_of(&layout, 2).3, 200);
    let before = layout.clone();
    // No room to move in, a path that ends on a pane, or a pointer that is nowhere.
    assert!(!layout.move_divider(&[], 400., (1000, 600), (600, 60)));
    assert!(!layout.move_divider(&[false], 400., (1000, 600), (80, 60)));
    assert!(!layout.move_divider(&[], f32::NAN, (1000, 600), (80, 60)));
    assert_eq!(layout, before);
}

#[test]
fn state_keeps_how_tabs_and_panes_look() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("workspaces.toml");
    let mut expected = state();
    let tab = &mut expected.workspaces[0].tabs[0];
    tab.name = None;
    tab.number = 7;
    tab.maximized = true;
    tab.next_pane_number = 4;
    tab.layout.split(
        PaneId(1),
        Axis::Horizontal,
        0.7,
        PaneId(2),
        SessionId(2),
        SessionDescriptor {
            directory: Some("/tmp/with space".into()),
            ..Default::default()
        },
    )?;
    tab.panes = vec![
        PaneLabel {
            pane: PaneId(1),
            number: 1,
            name: None,
        },
        PaneLabel {
            pane: PaneId(2),
            number: 3,
            name: Some("logs".into()),
        },
    ];
    expected.save(&path)?;
    assert_eq!(WorkspaceState::load(&path)?, Some(expected.clone()));
    expected.workspaces[0].tabs[0].panes[1].name = Some(" ".into());
    assert!(expected.validate().is_err());
    Ok(())
}

#[test]
fn a_file_put_aside_is_never_overwritten() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("workspaces.toml");
    for content in ["first", "second"] {
        std::fs::write(&path, content)?;
        set_aside(&path)?;
        assert!(!path.exists());
    }
    let read = |name: &str| std::fs::read_to_string(directory.path().join(name));
    assert_eq!(read("workspaces.toml.broken")?, "first");
    assert_eq!(read("workspaces.toml.broken-2")?, "second");
    Ok(())
}
