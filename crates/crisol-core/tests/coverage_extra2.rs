//! More edge coverage, part two.
#![cfg(all(
    feature = "serde",
    feature = "spec",
    feature = "protocol",
    feature = "extensions",
    feature = "agent",
    feature = "state",
    feature = "jobs"
))]
#![allow(clippy::all, clippy::indexing_slicing, clippy::unwrap_used, clippy::expect_used)]

use crisol_core::data::Dataset;
use crisol_core::jobs::{JobStatus, Progress};
use crisol_core::protocol::Message;
use crisol_core::spec::Patch;
use crisol_core::state::{EditorGroupId, Layout};
#[test]
fn jobs_report_progress_cancel_and_drain() {
    use crisol_core::jobs::{Job, JobContext, JobError, JobQueue};
    struct Add(u64);
    impl Job for Add {
        type Output = u64;
        fn run(&self, context: &JobContext) -> Result<u64, JobError> {
            context.check()?;
            context.progress().set_total(1);
            context.progress().step();
            Ok(self.0 + 1)
        }
    }
    let mut queue = JobQueue::new();
    let first = queue.spawn(Add(1));
    let second = queue.spawn(Add(2));
    assert_eq!(first.id().index(), 1);
    assert_eq!(second.id().index(), 2);
    assert!(!first.is_cancelled());
    #[cfg(all(feature = "threads", not(target_family = "wasm")))]
    let results = queue.wait();
    #[cfg(not(all(feature = "threads", not(target_family = "wasm"))))]
    let results = {
        queue.run_next();
        queue.run_next();
        queue.drain()
    };
    assert_eq!(results.len(), 2);
    assert!(results.iter().all(|(_, result)| result.is_ok()));
    assert_eq!(first.status(), JobStatus::Finished);
    assert!(JobError::failed("x").to_string().contains('x'));
    let progress = Progress::new();
    progress.set_total(2);
    progress.step();
    assert_eq!(progress.fraction(), Some(0.5));
    progress.set_label("done");
    assert_eq!(progress.label(), "done");
    queue.cancel_all();
    let _ = queue.drain();
}

#[test]
fn patch_pointer_escapes_array_indices_and_errors() {
    let mut json = serde_json::json!({"a/b": {"~key": [1, 2, 3]}, "obj": {"field": null}});
    Patch::Set {
        path: "/a~1b/~0key/1".to_owned(),
        value: serde_json::json!(9),
    }
    .apply(&mut json)
    .expect("escaped");
    assert_eq!(json["a/b"]["~key"][1], 9);
    Patch::Remove {
        path: "/a~1b/~0key/0".to_owned(),
    }
    .apply(&mut json)
    .expect("remove");
    assert_eq!(json["a/b"]["~key"].as_array().expect("array").len(), 2);
    assert!(
        Patch::Set {
            path: "/obj/field".to_owned(),
            value: serde_json::json!(1),
        }
        .apply(&mut json)
        .is_ok()
    );
    assert!(
        Patch::Append {
            path: "/obj".to_owned(),
            values: vec![serde_json::json!(1)],
        }
        .apply(&mut json)
        .is_err()
    );
    assert!(
        Patch::Set {
            path: "/a~1b/~0key/99".to_owned(),
            value: serde_json::json!(1),
        }
        .apply(&mut json)
        .is_err()
    );
    assert!(
        Patch::Batch {
            patches: vec![Patch::Remove {
                path: "/missing".to_owned()
            }],
        }
        .apply(&mut json)
        .is_err()
    );
}

#[test]
fn link_views_publish_predicates_and_revision() {
    use crisol_core::data::{Column, Dataset, LinkHub, LinkMode};
    let data = Dataset::from_columns([Column::ints("n", vec![1, 2, 3])]);
    let mut hub = LinkHub::new("d");
    let before = hub.revision();
    hub.set_rows([0, 2], "table");
    assert!(hub.revision() > before);
    assert_eq!(hub.selection().rows.len(), 2);
    hub.set_predicate("n > 1", [1, 2], "plot");
    assert_eq!(hub.mode(), LinkMode::Highlight);
    assert_eq!(hub.rows_for(&data, "n > 1"), Some(vec![1, 2]));
    assert!(hub.selection().predicate.is_some());
    hub.set_mode(LinkMode::Highlight);
    assert!(hub.rows_for(&data, "bad query").is_none());
    hub.clear();
    assert!(hub.selection().is_empty());
}

#[test]
fn layout_tabs_nodes_and_groups_expose_their_state() {
    use crisol_core::state::layout::{EditorGroup, LayoutNode, LayoutTab};
    let tab = LayoutTab::new("id", "Title").pinned();
    assert!(tab.pinned);
    let preview = tab.clone().preview();
    assert!(preview.preview);
    assert!(!preview.pinned, "preview clears the pin");
    let group = EditorGroup::with_tabs(EditorGroupId(1), vec![LayoutTab::new("a", "A")]);
    assert_eq!(group.active_tab().map(|tab| tab.id.as_str()), Some("a"));
    let node = LayoutNode::Group(group.clone());
    assert_eq!(node.first_id(), Some(EditorGroupId(1)));
    assert_eq!(node.ids(), vec![EditorGroupId(1)]);
    assert!(node.group(EditorGroupId(1)).is_some());
    assert!(node.group(EditorGroupId(9)).is_none());
    let mut group = group;
    group.active = 99;
    group.normalize();
    assert_eq!(group.active, 0);
    let mut layout = Layout::single();
    assert!(layout.group_mut(EditorGroupId(0)).is_some());
    assert!(layout.group_mut(EditorGroupId(9)).is_none());
}

#[test]
fn protocol_error_display_and_frame_limits() {
    use crisol_core::protocol::{FrameError, ProtocolError, read_frame, write_frame};
    assert!(ProtocolError::Json("x".to_owned()).to_string().contains('x'));
    assert!(ProtocolError::UnsupportedVersion(9).to_string().contains('9'));
    assert!(FrameError::Io("x".to_owned()).to_string().contains('x'));
    assert!(FrameError::Closed.to_string().contains("closed"));
    assert!(
        FrameError::Protocol(ProtocolError::Json("x".to_owned()))
            .to_string()
            .contains('x')
    );
    let mut bytes = Vec::new();
    write_frame(
        &mut bytes,
        &Message::Error {
            message: "x".to_owned(),
        },
    )
    .expect("write");
    bytes.truncate(2);
    assert!(read_frame(std::io::Cursor::new(bytes)).is_err());
    assert!(matches!(
        read_frame(std::io::Cursor::new(Vec::new())).expect_err("closed"),
        FrameError::Closed
    ));
}

#[test]
fn jobs_handle_states_and_drain_before_completion() {
    use crisol_core::jobs::{Job, JobContext, JobError, JobQueue, JobStatus};
    struct Idle;
    impl Job for Idle {
        type Output = ();
        fn run(&self, _context: &JobContext) -> Result<(), JobError> {
            Ok(())
        }
    }
    let mut queue = JobQueue::new();
    let handle = queue.spawn(Idle);
    let status = handle.status();
    assert!(matches!(
        status,
        JobStatus::Queued | JobStatus::Running | JobStatus::Finished
    ));
    handle.cancel();
    assert!(handle.is_cancelled());
    let _ = queue.drain();
    #[cfg(all(feature = "threads", not(target_family = "wasm")))]
    let _ = queue.wait();
    #[cfg(not(all(feature = "threads", not(target_family = "wasm"))))]
    {
        queue.run_next();
        let _ = queue.drain();
    }
    assert_eq!(queue.drain().len(), 0);
    let progress = Progress::new();
    progress.set_total(0);
    assert_eq!(progress.total(), None);
    progress.set_total(1);
    progress.set_current(5);
    assert_eq!(progress.fraction(), Some(1.0));
}

#[test]
fn every_message_variant_encodes() {
    use crisol_core::protocol::{BufferColumn, DataBuffer, Message, Request, Response};
    use crisol_core::spec::Patch;
    let messages = [
        Message::Patch {
            patch: Patch::Remove { path: "/x".to_owned() },
        },
        Message::Data {
            name: "d".to_owned(),
            columns: vec![BufferColumn::Bool {
                name: "b".to_owned(),
                values: vec![true],
                validity: None,
            }],
        },
        Message::Event {
            event: crisol_core::protocol::HostEvent::Closed,
        },
        Message::Hello {
            version: 1,
            capabilities: Vec::new(),
        },
        Message::Response {
            id: 0,
            response: Response::Error {
                message: "x".to_owned(),
            },
        },
        Message::Request {
            id: 0,
            request: Request::ApplyPatch {
                patch: Patch::Remove { path: "/x".to_owned() },
            },
        },
    ];
    for message in messages {
        assert!(message.encode().is_ok());
    }
    let _ = DataBuffer::new("x", Dataset::new());
}

#[test]
fn patch_append_set_root_and_invalid_pointers() {
    let mut root = serde_json::json!({"a": [1, 2], "b": {"c": 1}});
    Patch::Append {
        path: "/a".to_owned(),
        values: vec![serde_json::json!(3)],
    }
    .apply(&mut root)
    .expect("append");
    assert_eq!(root["a"], serde_json::json!([1, 2, 3]));
    Patch::Set {
        path: "".to_owned(),
        value: serde_json::json!(7),
    }
    .apply(&mut root)
    .expect("root");
    assert_eq!(root, serde_json::json!(7));
    let mut value = serde_json::json!({"a": 1});
    assert!(
        Patch::Set {
            path: "a".to_owned(),
            value: serde_json::json!(2),
        }
        .apply(&mut value)
        .is_err()
    );
    assert!(
        Patch::Remove {
            path: "/a/b".to_owned(),
        }
        .apply(&mut value)
        .is_err()
    );
}

#[test]
fn link_selection_helpers_and_empty_publishes() {
    use crisol_core::data::{Column, Dataset, LinkHub, LinkMode, LinkSelection};
    let data = Dataset::from_columns([Column::ints("n", vec![1, 2, 3])]);
    let mut selection = LinkSelection::default();
    assert!(!selection.contains(0));
    selection.rows.insert(1);
    assert!(selection.contains(1));
    assert!(!selection.is_empty());
    let mut hub = LinkHub::new("d");
    assert_eq!(hub.mode(), LinkMode::Highlight);
    hub.set_rows(Vec::<usize>::new(), "table");
    assert!(hub.selection().is_empty());
    hub.set_mode(LinkMode::Isolate);
    assert_eq!(hub.rows_for(&data, "n >= 2"), Some(vec![1, 2]));
    assert_eq!(hub.rows_for(&data, "missing == 1"), Some(Vec::new()));
    assert_eq!(hub.rows_for(&data, "("), None);
    assert!(hub.revision() >= 2);
}

#[test]
fn when_context_keys_and_command_id_conversions() {
    use crisol_core::commands::{CommandId, When, WhenContext};
    let mut context = WhenContext::new();
    context.insert("a");
    context.insert("b");
    assert!(context.contains("a"));
    assert_eq!(context.keys().count(), 2);
    context.remove("a");
    assert!(!context.contains("a"));
    context.clear();
    assert_eq!(context.keys().count(), 0);
    assert!(When::always().evaluate(&context));
    assert_eq!(When::parse("a && b").expect("when").source(), "a && b");
    let id: CommandId = "x.y".into();
    assert_eq!(CommandId::new("x.y"), id);
    assert_eq!(id.as_str(), "x.y");
}
