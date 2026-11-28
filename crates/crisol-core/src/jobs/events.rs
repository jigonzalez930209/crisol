//! The event queue and its injectable waker.
//!
//! ```
//! use crisol_core::jobs::events;
//! ```

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Mutex};

/// A wakeup callback for an [`EventQueue`].
/// # Example
///
/// ```
/// use crisol_core::jobs::Waker;
/// ```
pub trait Waker: Send + Sync + 'static {
    /// Wake the consumer.
    fn wake(&self);
}

/// A waker that does nothing, for tests and polling consumers.
#[derive(Clone, Copy, Debug, Default)]
/// # Example
///
/// ```
/// use crisol_core::jobs::NoopWaker;
/// ```
pub struct NoopWaker;

impl Waker for NoopWaker {
    fn wake(&self) {}
}

/// A waker backed by any `Fn()`.
#[derive(Clone)]
/// # Example
///
/// ```
/// use crisol_core::jobs::CallbackWaker;
/// ```
pub struct CallbackWaker(Arc<dyn Fn() + Send + Sync>);

impl CallbackWaker {
    /// A waker from a closure.
    pub fn new(callback: impl Fn() + Send + Sync + 'static) -> Self {
        Self(Arc::new(callback))
    }
}

impl fmt::Debug for CallbackWaker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("CallbackWaker")
    }
}

impl Waker for CallbackWaker {
    fn wake(&self) {
        (self.0)();
    }
}

/// A thread-safe event queue with an injected waker.
/// # Example
///
/// ```
/// use crisol_core::jobs::EventQueue;
/// ```
pub struct EventQueue<E> {
    events: Arc<Mutex<VecDeque<E>>>,
    waker: Arc<dyn Waker>,
}

impl<E> fmt::Debug for EventQueue<E> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EventQueue")
            .field("pending", &self.len())
            .finish_non_exhaustive()
    }
}

impl<E> EventQueue<E> {
    /// A queue with an explicit waker.
    pub fn with_waker(waker: impl Waker) -> Self {
        Self {
            events: Arc::new(Mutex::new(VecDeque::new())),
            waker: Arc::new(waker),
        }
    }

    /// A queue with a no-op waker.
    pub fn new() -> Self {
        Self::with_waker(NoopWaker)
    }

    /// Push an event and wake the consumer.
    pub fn push(&self, event: E) {
        if let Ok(mut events) = self.events.lock() {
            events.push_back(event);
        }
        self.waker.wake();
    }

    /// Take every queued event.
    pub fn drain(&self) -> Vec<E> {
        self.events
            .lock()
            .map(|mut events| events.drain(..).collect())
            .unwrap_or_default()
    }

    /// Number of queued events.
    pub fn len(&self) -> usize {
        self.events.lock().map(|events| events.len()).unwrap_or(0)
    }

    /// Whether the queue is empty.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<E> Default for EventQueue<E> {
    fn default() -> Self {
        Self::new()
    }
}
