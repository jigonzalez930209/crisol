//! Layout and workspace tests.

use super::*;

fn layout() -> Layout {
    Layout::with_tabs(vec![LayoutTab::new("a", "A"), LayoutTab::new("b", "B")])
}

#[test]
fn split_creates_a_second_group_and_focuses_it() {
    let mut layout = layout();
    let right = layout
        .split(EditorGroupId(0), SplitDirection::Horizontal)
        .expect("split");
    assert_eq!(layout.groups(), vec![EditorGroupId(0), right]);
    assert_eq!(layout.active, right);
    assert_eq!(layout.group(EditorGroupId(0)).map(|group| group.tabs.len()), Some(2));
    assert!(layout.group(right).is_some_and(|group| group.tabs.is_empty()));
}

#[test]
fn tabs_move_between_groups_and_reopen() {
    let mut layout = layout();
    let right = layout.split(EditorGroupId(0), SplitDirection::Vertical).expect("split");
    assert!(layout.move_tab(EditorGroupId(0), 0, right, 0));
    assert_eq!(layout.group(right).map(|group| group.tabs[0].title.as_str()), Some("A"));
    let closed = layout.close_tab(right, 0).expect("close");
    assert_eq!(closed.title, "A");
    assert_eq!(layout.reopen_closed().map(|tab| tab.title), Some("A".to_owned()));
}

#[test]
fn closing_a_group_promotes_its_sibling() {
    let mut layout = layout();
    let right = layout
        .split(EditorGroupId(0), SplitDirection::Horizontal)
        .expect("split");
    assert!(layout.close_group(right));
    assert_eq!(layout.groups(), vec![EditorGroupId(0)]);
    assert!(!layout.close_group(EditorGroupId(0)));
}

#[test]
fn keyboard_actions_drive_every_operation() {
    let mut layout = layout();
    assert!(layout.apply(LayoutAction::SplitRight));
    assert_eq!(layout.groups().len(), 2);
    assert!(layout.apply(LayoutAction::FocusNext));
    assert!(layout.apply(LayoutAction::MoveTabToNextGroup));
    assert!(layout.apply(LayoutAction::ToggleMaximize));
    assert!(layout.maximized.is_some());
    assert!(layout.apply(LayoutAction::ToggleZen));
    assert!(layout.zen);
    assert!(layout.apply(LayoutAction::CloseGroup));
    assert_eq!(layout.groups().len(), 1);
}

#[test]
#[cfg(feature = "serde")]
fn layouts_round_trip_and_normalize() {
    let mut layout = layout();
    let right = layout
        .split(EditorGroupId(0), SplitDirection::Horizontal)
        .expect("split");
    layout.maximize(Some(right));
    layout.set_zen(true);
    let json = layout.to_json().expect("serialize");
    let mut back = Layout::from_json(&json).expect("parse");
    assert_eq!(back, layout);
    back.active = EditorGroupId(99);
    back.normalize();
    assert!(back.group(back.active).is_some());
    assert!(back.maximized.is_some());
}

#[test]
#[cfg(feature = "serde")]
fn a_newer_layout_version_is_rejected() {
    let json = r#"{"version": 9, "root": {"kind": "group", "id": 0, "tabs": [], "active": 0}}"#;
    assert!(matches!(
        Layout::from_json(json),
        Err(LayoutError::UnsupportedVersion(9))
    ));
}

#[test]
fn floating_panels_open_raise_and_close() {
    let mut layout = Layout::single();
    layout.float(super::FloatingPanel::new("inspector", [10.0, 20.0, 300.0, 200.0]));
    assert!(layout.floating_panel("inspector").is_some());
    layout.float(super::FloatingPanel::new("inspector", [30.0, 40.0, 320.0, 220.0]));
    assert_eq!(layout.floating.len(), 1);
    assert_eq!(
        layout.floating_panel("inspector").map(|panel| panel.rect[0]),
        Some(30.0)
    );
    assert!(layout.close_floating("inspector"));
    assert!(!layout.close_floating("inspector"));
}

#[test]
fn duplicate_group_ids_are_reassigned_on_normalize() {
    let mut layout = Layout {
        root: LayoutNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 0.5,
            first: Box::new(LayoutNode::Group(EditorGroup::new(EditorGroupId(0)))),
            second: Box::new(LayoutNode::Group(EditorGroup::new(EditorGroupId(0)))),
        },
        ..Layout::default()
    };
    layout.normalize();
    let ids = layout.groups();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    assert!(layout.group(ids[0]).is_some());
    assert!(layout.group(ids[1]).is_some());
}

#[test]
fn removing_a_tab_left_of_the_active_one_keeps_it_active() {
    let tabs = || {
        vec![
            LayoutTab::new("a", "a"),
            LayoutTab::new("b", "b"),
            LayoutTab::new("c", "c"),
        ]
    };
    let mut layout = Layout::with_tabs(tabs());
    let group = layout.groups()[0];
    layout.group_mut(group).expect("group").active = 1;
    layout.close_tab(group, 0);
    let active = |layout: &Layout| {
        layout
            .group(group)
            .and_then(|group| group.active_tab())
            .map(|tab| tab.id.clone())
    };
    assert_eq!(active(&layout).as_deref(), Some("b"));

    let mut layout = Layout::with_tabs(tabs());
    layout.group_mut(group).expect("group").active = 2;
    let other = layout.split(group, SplitDirection::Horizontal).expect("split");
    assert!(layout.move_tab(group, 0, other, 0));
    assert_eq!(active(&layout).as_deref(), Some("c"));
}
