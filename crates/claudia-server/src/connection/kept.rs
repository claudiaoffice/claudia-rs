//! Two connections between the same two programs for one document (D3161): both ends keep the same one, by the same
//! rule, and the other closes with the reason "twice". If the same end dialled both, the newer is kept, since that end
//! gave the older up and dialled again; otherwise the one dialled by the end with the smaller program run id. A
//! dialler whose connection closed "twice" dials again only once a kept connection ended (D3164).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use claudia_core::replication::Dot;
use tokio::sync::watch;

/// The connections a program keeps: one per document and other program run.
#[derive(Debug)]
pub(super) struct KeptConnections {
    kept: Mutex<Kept>,
    /// What changed: how many connections met in all, how many are kept now.
    counts: watch::Sender<KeptCounts>,
}

/// How many connections a program met, and how many it keeps now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct KeptCounts {
    /// Connections that got past the hellos, in all.
    pub met: u64,
    /// Connections kept now.
    pub kept: usize,
    /// Connections kept that ended, in all.
    pub ended: u64,
}

#[derive(Debug, Default)]
struct Kept {
    next: u64,
    live: HashMap<(Dot, [u8; 8]), Live>,
}

/// A connection kept.
#[derive(Debug)]
struct Live {
    /// Its number among those met: a larger one is newer.
    number: u64,
    /// Whether this end dialled it.
    dialled_here: bool,
    /// Set when another is kept in its place: it closes "twice".
    twice: watch::Sender<bool>,
}

/// A connection kept, until it is dropped; told when another is kept in its place.
#[derive(Debug)]
pub(super) struct Keeping {
    kept: Arc<KeptConnections>,
    key: (Dot, [u8; 8]),
    number: u64,
    /// Whether it is kept in place of an earlier one.
    replaces_one: bool,
    twice: watch::Receiver<bool>,
}

impl KeptConnections {
    /// None kept yet.
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            kept: Mutex::new(Kept::default()),
            counts: watch::Sender::new(KeptCounts::default()),
        })
    }

    /// Keeps a connection for `document` to the program run `theirs`, this end's being `ours`, which this end
    /// `dialled_here` or not: `None` when one kept already wins, and this one closes "twice". When this one wins, the
    /// one kept before is told to close "twice".
    pub(super) fn keep(
        self: &Arc<Self>,
        document: Dot,
        ours: [u8; 8],
        theirs: [u8; 8],
        dialled_here: bool,
    ) -> Option<Keeping> {
        let mut kept = self.lock();
        let key = (document, theirs);
        let live = kept.live.get(&key);
        let replaces_one = live.is_some();
        if let Some(live) = live {
            if !new_one_kept(live.dialled_here, dialled_here, ours, theirs) {
                drop(kept);
                self.counts.send_modify(|counts| counts.met += 1);
                return None;
            }
            live.twice.send_replace(true);
        }
        let number = kept.next;
        kept.next += 1;
        let (twice, told) = watch::channel(false);
        kept.live.insert(
            key,
            Live {
                number,
                dialled_here,
                twice,
            },
        );
        let now = kept.live.len();
        drop(kept);
        self.counts.send_modify(|counts| {
            counts.met += 1;
            counts.kept = now;
        });
        Some(Keeping {
            kept: Arc::clone(self),
            key,
            number,
            replaces_one,
            twice: told,
        })
    }

    /// What changed, from now on.
    pub(super) fn counts(&self) -> watch::Receiver<KeptCounts> {
        self.counts.subscribe()
    }

    /// Completes once a connection kept now, or kept from now on, ends: a dialler whose connection closed "twice"
    /// dials again only then (D3164).
    pub(super) async fn one_ended(&self) {
        let mut counts = self.counts.subscribe();
        let before = counts.borrow_and_update().ended;
        // The sender lives with `self`, so the wait ends only by a change.
        let _ = counts.wait_for(|counts| counts.ended > before).await;
    }

    fn lock(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Keeping {
    /// Whether this connection is kept in place of an earlier one, which closes "twice" (D3161).
    pub(super) fn replaces_one(&self) -> bool {
        self.replaces_one
    }

    /// Completes once another connection is kept in this one's place. Safe to cancel. Its sender goes only with this
    /// connection's entry, which is replaced only after it was set, so the wait ends only once it was.
    pub(super) async fn replaced(&mut self) {
        let _ = self.twice.wait_for(|&twice| twice).await;
    }
}

impl Drop for Keeping {
    fn drop(&mut self) {
        let mut kept = self.kept.lock();
        if kept.live.get(&self.key).is_some_and(|live| live.number == self.number) {
            kept.live.remove(&self.key);
        }
        let now = kept.live.len();
        drop(kept);
        self.kept.counts.send_modify(|counts| {
            counts.kept = now;
            counts.ended += 1;
        });
    }
}

/// Whether a new connection is kept in place of the one kept (D3161): if the same end dialled both, the newer is;
/// otherwise the one dialled by the end with the smaller program run id, `ours` or `theirs`, as 8 bytes, the most
/// significant first, compare as the numbers do.
fn new_one_kept(live_dialled_here: bool, new_dialled_here: bool, ours: [u8; 8], theirs: [u8; 8]) -> bool {
    if live_dialled_here == new_dialled_here {
        return true;
    }
    new_dialled_here == (ours < theirs)
}

#[cfg(test)]
mod tests;
