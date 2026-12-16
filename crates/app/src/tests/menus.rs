use super::*;
use std::collections::HashMap;

fn closed_tab() -> ClosedTab {
    let pane = |id: u64, directory: &str| Layout::Pane {
        pane_id: PaneId(id),
        session_id: SessionId(id),
        session: SessionDescriptor {
            directory: Some(directory.into()),
            ..Default::default()
        },
    };
    ClosedTab {
        name: Some("server".into()),
        number: 3,
        index: 1,
        layout: Layout::Split {
            axis: Axis::Horizontal,
            ratio: 0.7,
            first: Box::new(pane(4, "/a")),
            second: Box::new(pane(9, "/b")),
        },
        focused: PaneId(9),
        maximized: true,
        pane_names: HashMap::from([(PaneId(9), "logs".into())]),
        pane_numbers: HashMap::from([(PaneId(4), 1), (PaneId(9), 3)]),
        next_pane_number: 4,
    }
}

#[test]
fn a_reopened_tab_keeps_its_shape_names_and_directories_with_new_ids() {
    let closed = closed_tab();
    assert_eq!(
        closed.panes(),
        [
            (PaneId(4), Some("/a".into())),
            (PaneId(9), Some("/b".into()))
        ]
    );
    let mut next = 20;
    let (tab, views) = closed.restore(19, |old| {
        let id = PaneId(next);
        next += 1;
        (id, old.0)
    });
    assert_eq!(views, [(PaneId(20), 4), (PaneId(21), 9)]);
    assert_eq!(
        (tab.id, tab.number, tab.name.as_deref()),
        (19, 3, Some("server"))
    );
    assert_eq!(tab.focused, PaneId(21));
    assert!(tab.maximized);
    assert_eq!(tab.pane_names, HashMap::from([(PaneId(21), "logs".into())]));
    assert_eq!(
        tab.pane_numbers,
        HashMap::from([(PaneId(20), 1), (PaneId(21), 3)])
    );
    assert_eq!(tab.next_pane_number, 4);
    let Layout::Split { ratio, .. } = tab.layout else {
        panic!("the split is gone");
    };
    assert_eq!(ratio, 0.7);
}

#[test]
fn only_the_latest_closed_tabs_are_kept() {
    let mut closed = Vec::new();
    for number in 0..25 {
        let mut tab = closed_tab();
        tab.number = number;
        remember(&mut closed, tab);
    }
    assert_eq!(closed.len(), 10);
    assert_eq!(closed.first().map(|tab| tab.number), Some(15));
    assert_eq!(closed.pop().map(|tab| tab.number), Some(24));
}

#[test]
fn the_right_click_menu_skips_separators_and_what_cannot_be_done() {
    let bindings = Bindings::new(&Preferences::default());
    let rows = context_rows(&bindings, false);
    let at = |wanted: Do| {
        rows.iter()
            .position(|row| matches!(row, Row::Item { action, .. } if *action == wanted))
            .unwrap()
    };
    // Nothing is selected, so the first row that can be chosen is Paste.
    assert_eq!(step_row(&rows, None, true), Some(at(Do::Paste)));
    assert_eq!(
        step_row(&rows, Some(at(Do::Paste)), true),
        Some(at(Do::Shortcut(GlobalShortcut::ClearTerminal)))
    );
    let close = at(Do::Shortcut(GlobalShortcut::ClosePane));
    assert_eq!(step_row(&rows, None, false), Some(close));
    assert_eq!(step_row(&rows, Some(close), true), Some(at(Do::Paste)));
    assert_eq!(step_row(&rows, Some(at(Do::Paste)), false), Some(close));
    let selected = context_rows(&bindings, true);
    assert_eq!(step_row(&selected, None, true), Some(at(Do::Copy)));
    assert_eq!(step_row(&[], None, true), None);
}

#[test]
fn the_right_click_menu_stays_inside_the_window() {
    let place = |x, y| menu_origin((x, y), (200., 100.), (800., 600.));
    assert_eq!(place(10., 20.), (10., 20.));
    // Near the right and bottom edges it opens to the other side of the pointer.
    assert_eq!(place(700., 550.), (500., 450.));
    // A window smaller than the menu keeps its top left corner in view.
    assert_eq!(menu_origin((50., 40.), (200., 100.), (120., 90.)), (4., 4.));
}

#[test]
fn every_default_shortcut_can_be_shown_in_the_menu_bar() {
    use mokkaterm_config::shortcuts::ACTIONS;
    for mac in [true, false] {
        for spec in ACTIONS {
            for chord in spec.defaults(mac) {
                let keys = app_menu::gpui_keys(&chord);
                let parsed = gpui::Keystroke::parse(&keys)
                    .unwrap_or_else(|error| panic!("{} {keys}: {error}", spec.id));
                assert_eq!(parsed.key, chord.key, "{keys}");
                assert_eq!(parsed.modifiers.platform, chord.platform, "{keys}");
                assert_eq!(parsed.modifiers.shift, chord.shift, "{keys}");
            }
        }
    }
}

#[test]
fn a_dragged_tab_moves_once_the_pointer_passes_the_middle_of_another() {
    // The tab over the pointer spans 100..200 and sits to the right of the dragged one.
    let right = |pointer| reorder_target(pointer, (100., 100.), 2, 0);
    assert_eq!(right(149.), None);
    assert_eq!(right(151.), Some(2));
    // To the left it is the other half.
    let left = |pointer| reorder_target(pointer, (100., 100.), 0, 2);
    assert_eq!(left(151.), None);
    assert_eq!(left(149.), Some(0));
    // Not over that tab, or over itself: nothing moves.
    assert_eq!(right(250.), None);
    assert_eq!(left(99.), None);
    assert_eq!(reorder_target(160., (100., 100.), 1, 1), None);
}
