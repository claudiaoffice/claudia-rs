//! The caps on the connections other devices open on the listener for devices (D3186, Taiga #1131): how many may be
//! open at once, and how many of them may still be in their hello. A connection over either cap is refused.

use std::sync::Arc;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How many connections the listener for devices holds at once: open, and of those still in their hello (D3186).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListenerCaps {
    open: usize,
    in_hello: usize,
}

impl Default for ListenerCaps {
    /// 64 open, 8 in their hello (D3186).
    fn default() -> Self {
        Self { open: 64, in_hello: 8 }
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
    in_hello: Arc<Semaphore>,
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
pub(super) struct InHello(
    #[expect(dead_code, reason = "held for its drop, which gives the room back")] OwnedSemaphorePermit,
);

/// Which cap a refused connection would have gone over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CapReached {
    /// As many connections as the cap allows are open.
    Open,
    /// As many connections as the cap allows are in their hello.
    InHello,
}

impl Admissions {
    /// Room for as many connections as `caps` allows.
    pub(super) fn new(caps: ListenerCaps) -> Self {
        Self {
            open: Arc::new(Semaphore::new(caps.open)),
            in_hello: Arc::new(Semaphore::new(caps.in_hello)),
        }
    }

    /// Admits one more connection, or says which cap it would go over.
    pub(super) fn admit(&self) -> Result<Admitted, CapReached> {
        let open = take(&self.open).ok_or(CapReached::Open)?;
        let in_hello = take(&self.in_hello).ok_or(CapReached::InHello)?;
        Ok(Admitted {
            open,
            in_hello: InHello(in_hello),
        })
    }
}

/// One unit of `room`, or `None` when none is left; the semaphores are never closed.
fn take(room: &Arc<Semaphore>) -> Option<OwnedSemaphorePermit> {
    Arc::clone(room).try_acquire_owned().ok()
}

#[cfg(test)]
mod tests;
