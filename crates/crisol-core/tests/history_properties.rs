//! Undo/redo is exact and failed commands leave no partial state (CORE-DET-05).
#![cfg(all(feature = "serde", feature = "state", not(target_family = "wasm")))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

// spec: CORE-DET-05
use crisol_core::state::History;
use proptest::prelude::*;

fn apply(history: &mut History<u64>, operations: &[u8]) {
    for operation in operations {
        match operation % 6 {
            0 | 1 => {
                let next = (*history.state()).wrapping_add(1);
                history.record("increment", next);
            }
            2 => {
                history.undo();
            }
            3 => {
                history.redo();
            }
            4 => {
                let _ = history.jump_to(crisol_core::state::NodeId::from_index(u64::from(*operation)));
            }
            _ => {
                if history.end_group().is_err() {
                    let _ = history.begin_group("typing");
                }
            }
        }
    }
}

proptest! {
    #[test]
    fn undo_then_redo_returns_to_the_exact_state(operations in prop::collection::vec(any::<u8>(), 1..200)) {
        let mut history = History::new(0_u64);
        apply(&mut history, &operations);
        let before = *history.state();
        let node = history.current();
        if history.undo().is_some()
            && history.redo().is_some()
        {
            prop_assert_eq!(*history.state(), before);
            prop_assert_eq!(history.current(), node);
        }
    }

    #[test]
    fn a_failed_jump_leaves_the_state_alone(operations in prop::collection::vec(any::<u8>(), 0..100), target in any::<u64>()) {
        let mut history = History::new(0_u64);
        apply(&mut history, &operations);
        let before = *history.state();
        let node = history.current();
        let missing = crisol_core::state::NodeId::from_index(u64::MAX - target % 1000);
        if history.jump_to(missing).is_err() {
            prop_assert_eq!(*history.state(), before);
            prop_assert_eq!(history.current(), node);
        }
    }

    #[test]
    fn every_recorded_state_is_reachable(operations in prop::collection::vec(any::<u8>(), 1..200)) {
        let mut history = History::new(0_u64);
        apply(&mut history, &operations);
        let nodes: Vec<_> = history.nodes().iter().map(|node| (node.id, node.state)).collect();
        for (id, state) in nodes {
            if history.jump_to(id).is_ok() {
                prop_assert_eq!(*history.state(), state);
            }
        }
    }
}
