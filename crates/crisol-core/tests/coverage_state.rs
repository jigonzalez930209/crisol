#![allow(clippy::all)]
//! Behavioral coverage for the state, data, and command helpers.
#![cfg(all(feature = "serde", feature = "state", feature = "data"))]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use crisol_core::commands::{Command, CommandId, CommandRegistry, Key, KeyChord, KeySequence, Modifiers, WhenContext};
use crisol_core::data::{
    Column, DataSource, Dataset, LinkHub, LinkMode, LinkSelection, MemorySource, StreamMode, StreamingSeries, Trigger,
};
use crisol_core::state::{
    CommandJournal, Document, Documents, EditorGroupId, History, Layout, LayoutTab, MacroLibrary, NodeId,
    SplitDirection,
};

struct Doc(&'static str, bool);
impl Document for Doc {
    fn title(&self) -> &str {
        self.0
    }
    fn is_dirty(&self) -> bool {
        self.1
    }
}

#[test]
fn documents_manage_order_selection_and_dirty_state() {
    let mut docs = Documents::with_items(vec![Doc("a", false), Doc("b", true), Doc("c", false)]);
    assert_eq!(docs.len(), 3);
    assert_eq!(docs.active_title(), Some("a"));
    assert!(docs.select_next());
    assert_eq!(docs.active_index(), 1);
    assert!(docs.select_previous());
    assert!(docs.set_active(2));
    assert!(!docs.set_active(9));
    assert_eq!(docs.select_by(|doc| doc.title() == "b"), Some(1));
    assert!(docs.any_dirty());
    assert_eq!(docs.insert(1, Doc("x", false)), 1);
    assert_eq!(docs.push(Doc("d", false)), 4);
    assert_eq!(docs.push_active(Doc("e", false)), 5);
    assert_eq!(docs.close_active().map(|doc| doc.0), Some("e"));
    assert_eq!(docs.remove(0).map(|doc| doc.0), Some("a"));
    assert_eq!(docs.items_mut().len(), 4);
    docs.clear();
    assert!(docs.is_empty());
    assert_eq!(docs.active_title(), None);
}

#[test]
fn layouts_split_move_close_reopen_and_serialize() {
    let mut layout = Layout::with_tabs(vec![LayoutTab::new("a", "A"), LayoutTab::new("b", "B")]);
    let second = layout
        .split(EditorGroupId(0), SplitDirection::Horizontal)
        .expect("split");
    assert_eq!(layout.groups().len(), 2);
    assert!(layout.focus(second));
    assert!(layout.move_tab(EditorGroupId(0), 0, second, 0));
    assert!(layout.pin_tab(second, 0, true));
    let closed = layout.close_tab(second, 0).expect("close tab");
    assert_eq!(closed.title, "A");
    assert_eq!(layout.reopen_closed().map(|tab| tab.title), Some("A".to_owned()));
    assert!(layout.maximize(Some(second)));
    assert!(layout.maximize(None));
    assert!(layout.maximize(Some(EditorGroupId(99))) == false);
    layout.set_zen(true);
    assert!(layout.apply(crisol_core::state::layout::LayoutAction::FocusNext));
    assert!(layout.close_group(second));
    layout.normalize();
    let json = layout.to_json().expect("json");
    let back = Layout::from_json(&json).expect("parse");
    assert_eq!(back, layout);
    assert!(Layout::from_json(r#"{"version": 99}"#).is_err());
}

#[test]
fn history_groups_and_jumps_keep_the_tree() {
    let mut history = History::new(0_u64);
    let first = history.record("one", 1);
    let group = history.begin_group("typing").expect("group");
    assert_eq!(group.index(), 1);
    history.record("typing", 2);
    history.end_group().expect("end");
    assert!(history.begin_group("again").is_ok());
    assert!(history.begin_group("double").is_err());
    history.end_group().expect("end");
    assert_eq!(history.jump_to(first).map(|state| *state), Ok(1));
    assert!(history.jump_to(NodeId::from_index(999)).is_err());
    assert!(history.can_undo());
    assert!(history.undo().is_some());
    assert!(history.redo().is_some());
    assert_eq!(history.group(), None);
    assert_eq!(history.path().last().copied(), Some(first));
    assert!(!history.is_empty());
}

#[test]
fn journal_truncation_and_macros_replay() {
    let mut journal = CommandJournal::new();
    journal.append("file.save");
    journal.append_with("file.rename", serde_json::json!({"name": "x"}), "Rename");
    journal.append_at(3.0, "file.close", None, Some("Close".to_owned()));
    assert_eq!(journal.len(), 3);
    assert_eq!(journal.since(1).len(), 2);
    assert!(journal.last().is_some());
    let mut macros = MacroLibrary::new();
    let macro_ = macros.record_from(&journal, 0, "Replay").clone();
    let mut names = Vec::new();
    macro_.replay(|entry| names.push(entry.command().to_string()));
    assert_eq!(names.len(), 3);
    assert!(macros.get("Replay").is_some());
    assert!(macros.by_command(&macro_.command).is_some());
    let mut registry = CommandRegistry::new();
    macros.register(&mut registry);
    assert!(!registry.is_empty());
    journal.clear();
    assert!(journal.is_empty());
}

#[test]
fn ring_stream_link_and_source_helpers() {
    let mut trigger = Trigger::rising(1.5);
    assert!(trigger.update(2.0));
    assert!(!trigger.update(3.0));
    trigger.arm();
    assert!(trigger.update(2.0));
    assert!(!Trigger::falling(0.5).update(1.0));

    let mut series = StreamingSeries::new(2).with_window(1.0);
    series.push([0.0, 1.0]);
    series.push([2.0, 2.0]);
    assert_eq!(series.len(), 1);
    assert_eq!(series.mode(), StreamMode::Live);
    series.set_mode(StreamMode::Frozen);
    assert!(!series.push([3.0, 3.0]));
    series.set_mode(StreamMode::Live);
    assert!(!series.push([4.0, 2.0]));
    assert_eq!(series.fired(), 0);
    assert_eq!(series.last(), Some([4.0, 2.0]));
    assert!(series.revision() >= 2);
    series.clear();
    assert!(series.is_empty());

    let mut hub = LinkHub::new("data");
    assert!(hub.selection().is_empty());
    let mut selection = LinkSelection::default();
    selection.rows.insert(1);
    hub.set_rows(selection.rows.iter().copied(), "table");
    assert_eq!(hub.selection().rows.len(), 1);
    hub.set_mode(LinkMode::Filter);
    assert_eq!(hub.mode(), LinkMode::Filter);
    hub.clear();
    assert!(hub.selection().is_empty());

    let source = MemorySource::new(Dataset::from_columns([Column::ints("n", vec![1, 2, 3])]));
    assert_eq!(source.revision(), 0);
    assert_eq!(source.schema().len(), 1);
    assert_eq!(source.read_range(0..2).expect("page").row_count(), 2);
    assert!(source.read_range(2..9).is_err());
    source.cancel();
}

#[test]
fn a_registry_binds_unbinds_and_feeds_the_palette() {
    let mut registry = CommandRegistry::new();
    let save = CommandId::new("file.save");
    registry.register(Command::new("file.save", "Save").shortcut("Ctrl+S"));
    registry.register(Command::new("edit.undo", "Undo").shortcut("Ctrl+Z"));
    assert_eq!(
        registry.default_binding(&save).map(ToString::to_string),
        Some("Ctrl+S".to_owned())
    );
    registry.unbind(&save);
    assert!(registry.has_override(&save));
    assert!(registry.binding(&save).is_none());
    registry.reset_binding(&save);
    assert!(registry.binding(&save).is_some());
    registry.note_used(save.clone());
    assert_eq!(registry.recent().next(), Some(&save));
    registry.clear_recent();
    assert_eq!(registry.recent().count(), 0);
    assert!(registry.remove(&save).is_some());
    assert!(!registry.set_enabled(&save, false));
    assert!(!registry.set_checked(&save, true));
    let context = WhenContext::new().with("editorFocus");
    let _ = registry.palette_entries(&context);
    let _ = registry.categories();
    registry.set_pending_timeout(0.5);
    assert_eq!(registry.pending_timeout(), 0.5);
    let outcome = registry.handle_key(Key::Z, Modifiers::COMMAND, 0.0, &context);
    assert_eq!(outcome.command.map(|id| id.to_string()), Some("edit.undo".to_owned()));
    let sequence = KeySequence::chord(KeyChord::new(Modifiers::ALT, Key::F2));
    assert_eq!(sequence.chords().len(), 1);
    assert_eq!(registry.owner_of(&sequence, None), None);
}
