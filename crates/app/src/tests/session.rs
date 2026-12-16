use super::*;
use std::collections::HashMap;

fn tab(number: u64, pane: u64) -> ClosedTab {
    ClosedTab {
        name: None,
        number,
        index: 0,
        layout: Layout::Pane {
            pane_id: PaneId(pane),
            session_id: SessionId(pane),
            session: SessionDescriptor {
                directory: Some("/a".into()),
                ..Default::default()
            },
        },
        focused: PaneId(pane),
        maximized: false,
        pane_names: HashMap::new(),
        pane_numbers: HashMap::from([(PaneId(pane), 1)]),
        next_pane_number: 2,
    }
}

fn split_tab() -> ClosedTab {
    let mut split = tab(3, 4);
    split
        .layout
        .split(
            PaneId(4),
            Axis::Vertical,
            0.3,
            PaneId(9),
            SessionId(9),
            SessionDescriptor::default(),
        )
        .unwrap();
    split.name = Some("server".into());
    split.focused = PaneId(9);
    split.maximized = true;
    split.pane_names = HashMap::from([(PaneId(9), "logs".into())]);
    split.pane_numbers = HashMap::from([(PaneId(4), 1), (PaneId(9), 3)]);
    split.next_pane_number = 4;
    split
}

#[test]
fn saved_tabs_come_back_as_they_were() {
    let state = saved_state(vec![tab(1, 1), split_tab()], 1).unwrap();
    state.validate().unwrap();
    let (tabs, active) = saved_tabs(state);
    assert_eq!((tabs.len(), active), (2, 1));
    let (restored, expected) = (&tabs[1], split_tab());
    assert_eq!(restored.index, 1);
    assert_eq!(
        (restored.name.as_deref(), restored.number),
        (Some("server"), 3)
    );
    assert!(restored.layout == expected.layout);
    assert_eq!(restored.focused, expected.focused);
    assert!(restored.maximized);
    assert_eq!(restored.pane_names, expected.pane_names);
    assert_eq!(restored.pane_numbers, expected.pane_numbers);
    assert_eq!(restored.next_pane_number, 4);
    assert!(saved_state(Vec::new(), 0).is_none());
}

#[test]
fn the_session_file_is_written_only_when_it_changes() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let preferences = directory.path().join("config.toml");
    let file = directory.path().join("workspaces.toml");
    let mut store = SessionStore::new(&preferences);
    assert_eq!(store.load(), (None, None));
    assert!(store.write(None).is_none());

    let state = saved_state(vec![tab(1, 1)], 0);
    store.write(state.clone()).expect("a change")()?;
    assert!(store.write(state.clone()).is_none());
    assert_eq!(SessionStore::new(&preferences).load(), (state, None));

    store.write(None).expect("a change")()?;
    assert!(!file.exists());
    Ok(())
}

#[test]
fn a_late_write_does_not_undo_a_newer_one() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    let mut store = SessionStore::new(&directory.path().join("config.toml"));
    let older = store.write(saved_state(vec![tab(1, 1)], 0)).unwrap();
    store.write(None).unwrap()()?;
    older()?;
    assert!(!directory.path().join("workspaces.toml").exists());
    Ok(())
}

#[test]
fn an_unreadable_session_file_is_kept_aside() -> anyhow::Result<()> {
    let directory = tempfile::tempdir()?;
    std::fs::write(directory.path().join("workspaces.toml"), "not = [ valid")?;
    let mut store = SessionStore::new(&directory.path().join("config.toml"));
    let (state, problem) = store.load();
    assert!(state.is_none());
    assert!(problem.is_some_and(|text| text.contains("workspaces.toml.broken")));
    assert_eq!(
        std::fs::read_to_string(directory.path().join("workspaces.toml.broken"))?,
        "not = [ valid"
    );
    Ok(())
}
