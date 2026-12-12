//! Events, queued actions, and the thread-safe action queue.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::patch::Patch;
use crisol_core::spec::ToastSpec;

pub use crisol_core::protocol::HostEvent;

/// An action queued by an event handler and applied on the next frame.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum HostAction {
    /// Apply a patch to the spec.
    Patch(Patch),
    /// Show a toast.
    Toast(ToastSpec),
    /// Change the window title.
    SetTitle(String),
    /// Register or replace a named dataset.
    SetDataset {
        /// Dataset name.
        name: String,
        /// The rows.
        dataset: crisol_core::data::Dataset,
    },
    /// Request another frame.
    Repaint,
    /// Close the window.
    Close,
}

type Waker = Arc<dyn Fn() + Send + Sync>;

/// A cloneable handle to the action queue, safe from any thread.
///
/// The queue holds a wake callback, so a push from a worker thread wakes the surface
/// instead of waiting for the next input event. The callback is generic so the headless
/// host never names an egui type.
#[derive(Clone, Default)]
pub struct ActionQueue {
    actions: Arc<Mutex<VecDeque<HostAction>>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl ActionQueue {
    /// Queue an action and wake the surface, when one is attached.
    pub fn push(&self, action: HostAction) {
        {
            let mut actions = self.actions.lock().unwrap_or_else(|error| error.into_inner());
            if actions.len() >= 1024 {
                actions.pop_front();
            }
            actions.push_back(action);
        }
        if let Some(waker) = self.waker.lock().unwrap_or_else(|error| error.into_inner()).as_ref() {
            waker();
        }
    }

    /// Install a wake callback for a surface that is not egui.
    pub fn set_waker_fn(&self, waker: impl Fn() + Send + Sync + 'static) {
        *self.waker.lock().unwrap_or_else(|error| error.into_inner()) = Some(Arc::new(waker));
    }

    /// Remember the egui context used to wake the window.
    #[cfg(feature = "ui")]
    pub fn set_waker(&self, ctx: &egui::Context) {
        let ctx = ctx.clone();
        self.set_waker_fn(move || ctx.request_repaint());
    }

    pub(super) fn drain(&self) -> Vec<HostAction> {
        let mut actions = self.actions.lock().unwrap_or_else(|error| error.into_inner());
        actions.drain(..).collect()
    }
}
