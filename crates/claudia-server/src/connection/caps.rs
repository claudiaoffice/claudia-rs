//! The caps on the connections other devices open on the listener for devices (D3186, D3213): how many may be open at
//! once, and how many of them may still be in their hello. A connection too many is refused; one too many in their hello
//! takes the place of the one longest in its hello among those of the address that has the most: a device says its hello within
//! moments, so whoever is still there never meant to, and whoever floods the listener pushes out their own.

use std::collections::VecDeque;
use std::net::IpAddr;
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

    /// These caps, with at most `open` connections open, but always one: as when the system allows the program few files.
    #[must_use]
    pub(crate) fn within(self, open: usize) -> Self {
        let open = self.open.min(open.max(1));
        let in_hello = self.in_hello.min(open);
        if open < self.open {
            tracing::warn!(
                open,
                "fewer connections from other devices are taken, as the system allows this program few open files"
            );
        }
        Self { open, in_hello }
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
    /// The address it comes from.
    from: IpAddr,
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

    /// Admits one more connection, which comes `from` that address and for which another in its hello may have to make room;
    /// `None` when as many as the cap allows are open.
    pub(super) fn admit(&self, from: IpAddr) -> Option<Admitted> {
        let open = Arc::clone(&self.open).try_acquire_owned().ok()?;
        let (told, stays) = oneshot::channel();
        let mut waiting = self.in_hello.waiting();
        waiting.push_back(Waiting { from, stays: told });
        while waiting.len() > self.in_hello.cap {
            let of = |from| waiting.iter().filter(|other| other.from == from).count();
            let most = waiting.iter().map(|other| of(other.from)).max();
            // The new one is never the one that goes: it is the last, and another of its address is before it, or every address
            // has one.
            let goes = waiting.iter().position(|other| Some(of(other.from)) == most);
            waiting.remove(goes.unwrap_or_default());
        }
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
