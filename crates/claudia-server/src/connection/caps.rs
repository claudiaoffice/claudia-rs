//! The caps on the connections other devices open on the listener for devices (D3186, D3213): how many may be open at
//! once, and how many of them may still be in their hello. A connection too many is refused; one too many in their hello
//! takes the place of the one that is longest in its own: a device says its hello within moments, so whoever is still there
//! never meant to, and can't keep the others out.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::{OwnedSemaphorePermit, Semaphore, oneshot};

/// How many connections the listener for devices holds at once: open, and of those still in their hello (D3186).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListenerCaps {
    open: usize,
    in_hello: usize,
}

impl Default for ListenerCaps {
    /// 512 open, as each document two devices both have takes one, and 8 in their hello (D3213).
    fn default() -> Self {
        Self { open: 512, in_hello: 8 }
    }
}

impl ListenerCaps {
    /// At most `open` connections open and `in_hello` of them in their hello; `None` unless both are above zero and
    /// `in_hello` is no larger than `open`, which is at most [`Semaphore::MAX_PERMITS`].
    #[must_use]
    pub fn new(open: usize, in_hello: usize) -> Option<Self> {
        (in_hello > 0 && in_hello <= open && open <= Semaphore::MAX_PERMITS).then_some(Self { open, in_hello })
    }

    /// How many connections may be open at once.
    #[must_use]
    pub fn open(self) -> usize {
        self.open
    }

    /// How many connections may be in their hello at once.
    #[must_use]
    pub fn in_hello(self) -> usize {
        self.in_hello
    }
}

/// The room left under the caps of one listener.
#[derive(Debug)]
pub(super) struct Admissions {
    open: Arc<Semaphore>,
    in_hello: Arc<Hellos>,
}

/// The connections in their hello, the one that is longest in it first.
#[derive(Debug)]
struct Hellos {
    cap: usize,
    waiting: Mutex<VecDeque<Waiting>>,
}

/// A connection in its hello, as the others see it.
#[derive(Debug)]
struct Waiting {
    /// Dropped, it tells the connection to make room; closed, the connection has left its hello.
    stays: oneshot::Sender<()>,
}

/// A connection admitted under the caps: it counts as open until `open` is dropped, and as in its hello until
/// `in_hello` is.
#[derive(Debug)]
pub(super) struct Admitted {
    pub(super) open: OwnedSemaphorePermit,
    pub(super) in_hello: InHello,
}

/// A connection's room among those in their hello, given back when it is dropped, as the hellos end.
#[derive(Debug)]
pub(super) struct InHello {
    hellos: Arc<Hellos>,
    stays: oneshot::Receiver<()>,
}

impl Admissions {
    /// Room for as many connections as `caps` allows.
    pub(super) fn new(caps: ListenerCaps) -> Self {
        Self {
            open: Arc::new(Semaphore::new(caps.open)),
            in_hello: Arc::new(Hellos {
                cap: caps.in_hello,
                waiting: Mutex::default(),
            }),
        }
    }

    /// Admits one more connection, for which the one longest in its hello may have to make room; `None` when as many as
    /// the cap allows are open.
    pub(super) fn admit(&self) -> Option<Admitted> {
        let open = Arc::clone(&self.open).try_acquire_owned().ok()?;
        let (told, stays) = oneshot::channel();
        let mut waiting = self.in_hello.waiting();
        while waiting.len() >= self.in_hello.cap {
            waiting.pop_front();
        }
        waiting.push_back(Waiting { stays: told });
        drop(waiting);
        Some(Admitted {
            open,
            in_hello: InHello {
                hellos: Arc::clone(&self.in_hello),
                stays,
            },
        })
    }
}

impl Hellos {
    fn waiting(&self) -> MutexGuard<'_, VecDeque<Waiting>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl InHello {
    /// Completes once the connection has to make room for another. Safe to cancel.
    pub(super) async fn has_to_go(&mut self) {
        // Nothing is ever sent: the other half is dropped.
        let _ = (&mut self.stays).await;
    }
}

impl Drop for InHello {
    fn drop(&mut self) {
        self.stays.close();
        self.hellos.waiting().retain(|waiting| !waiting.stays.is_closed());
    }
}

#[cfg(test)]
mod tests;
