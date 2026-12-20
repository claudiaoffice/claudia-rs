//! Each connection's buffer share (D3163): which connection brought each step that waits in the causal buffer, and how
//! many steps and sealed bytes of each connection wait. The kernel keeps the steps and knows no connection; the
//! document host keeps this record beside it, so that it can drop what one connection brought when its buffer share
//! is full or it closes, and send a step released from the buffer to every connection but the one that brought it
//! (D3162). A connection whose steps wait is also asked anew a while after they began to wait, and again while they
//! wait, so that a step lost on a connection that stays up is sent again (Taiga #1201).

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::Dot;

use crate::host::connections::ConnectionKey;

/// The most steps one connection brought that may wait in the causal buffer (D3163): at as many, they are dropped.
pub const BUFFER_SHARE_STEPS: usize = 1000;

/// The most sealed bytes of the steps one connection brought that may wait in the causal buffer (D3163), counted as
/// they came: at as many, they are dropped.
pub const BUFFER_SHARE_BYTES: usize = 16 * 1024 * 1024;

/// How long what a connection brought may wait before it is asked anew, and again after each ask while it still waits
/// (Taiga #1201): longer than a round trip of catch-up, so that a step whose parent is on its way is not asked for.
pub(super) const ASK_ANEW_AFTER: u64 = 2;

/// What waits and was brought by a connection: a step in the causal buffer, or a lock entry in the lock stream's (Taiga
/// #1060). Steps and lock entries are numbered apart, so one of each may have the same dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Waiting {
    /// A step, by its id.
    Step(Dot),
    /// A lock entry, by its id.
    Lock(Dot),
}

/// The record of who brought each waiting step and lock entry, and each connection's buffer share, which counts both.
#[derive(Debug, Default)]
pub(super) struct BufferShares {
    brought: BTreeMap<Waiting, Brought>,
    shares: BTreeMap<ConnectionKey, BufferShare>,
}

/// Who brought one waiting step.
#[derive(Debug)]
struct Brought {
    /// The connection that brought it first: its buffer share counts it.
    bringer: ConnectionKey,
    /// Its sealed bytes, as they came.
    bytes: usize,
    /// The other connections that brought it again while it waited, whose copy the kernel ignored: asked anew when the
    /// step is dropped with the bringer's buffer share, so that they offer it again.
    again: BTreeSet<ConnectionKey>,
}

/// How much of what one connection brought waits, and when it is asked anew.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct BufferShare {
    steps: usize,
    bytes: usize,
    /// The wall second at which the connection is asked anew, if something of its share still waits then.
    ask_at: u64,
}

/// A connection's buffer share, taken out of the record: the steps to drop from the causal buffer, and the other
/// connections to ask anew, as they brought one of them again.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct TakenShare {
    /// The ids of the steps it brought that wait.
    pub(super) steps: Vec<Dot>,
    /// The ids of the lock entries it brought that wait.
    pub(super) locks: Vec<Dot>,
    /// The connections that brought one of them again.
    pub(super) ask_anew: BTreeSet<ConnectionKey>,
}

impl BufferShares {
    /// Keeps that `connection` brought `id`, of `bytes` sealed bytes, which waits now, at the wall second `now`, and
    /// was not waiting before. The first of a share to wait sets when the connection is asked anew. Returns whether the
    /// connection's buffer share is full with it.
    pub(super) fn brought(&mut self, connection: ConnectionKey, id: Waiting, bytes: usize, now: u64) -> bool {
        self.brought.insert(
            id,
            Brought {
                bringer: connection,
                bytes,
                again: BTreeSet::new(),
            },
        );
        let share = self.shares.entry(connection).or_insert_with(|| BufferShare {
            ask_at: now.saturating_add(ASK_ANEW_AFTER),
            ..BufferShare::default()
        });
        share.steps += 1;
        share.bytes += bytes;
        share.steps >= BUFFER_SHARE_STEPS || share.bytes >= BUFFER_SHARE_BYTES
    }

    /// Keeps that `connection` brought again `id`, which waits as brought before. Its own copy, again, or a
    /// step not in the record, as one no connection brought, is passed over.
    pub(super) fn brought_again(&mut self, connection: ConnectionKey, id: Waiting) {
        if let Some(brought) = self.brought.get_mut(&id)
            && brought.bringer != connection
        {
            brought.again.insert(connection);
        }
    }

    /// The connections that brought `id`, waiting, the first and those that brought it again; none if no
    /// connection did.
    pub(super) fn bringers(&self, id: Waiting) -> Vec<ConnectionKey> {
        self.brought.get(&id).map_or_else(Vec::new, |brought| {
            std::iter::once(brought.bringer)
                .chain(brought.again.iter().copied())
                .collect()
        })
    }

    /// Forgets `ids`, delivered: they wait no more.
    pub(super) fn delivered(&mut self, ids: impl IntoIterator<Item = Waiting>) {
        for id in ids {
            if let Some(brought) = self.brought.remove(&id) {
                self.lessen(brought.bringer, brought.bytes);
            }
        }
    }

    /// Takes `connection`'s buffer share out of the record: what it brought that waits, to be dropped.
    pub(super) fn take(&mut self, connection: ConnectionKey) -> TakenShare {
        let mut taken = TakenShare::default();
        self.brought.retain(|&id, brought| {
            if brought.bringer != connection {
                return true;
            }
            match id {
                Waiting::Step(step) => taken.steps.push(step),
                Waiting::Lock(lock) => taken.locks.push(lock),
            }
            taken.ask_anew.append(&mut brought.again);
            false
        });
        self.shares.remove(&connection);
        taken
    }

    /// The connections whose share has waited until the wall second `now` since it began to wait or they were last
    /// asked: each is asked anew now, and again [`ASK_ANEW_AFTER`] later while its share still waits (Taiga #1201).
    /// After the clock was set back, a share waits no longer than that from `now`.
    pub(super) fn ask_anew_due(&mut self, now: u64) -> Vec<ConnectionKey> {
        let next = now.saturating_add(ASK_ANEW_AFTER);
        self.shares
            .iter_mut()
            .filter(|(_, share)| share.ask_at <= now || share.ask_at > next)
            .map(|(&connection, share)| {
                share.ask_at = next;
                connection
            })
            .collect()
    }

    /// The wall second at which a connection is asked anew next, if something waits.
    pub(super) fn deadline(&self) -> Option<u64> {
        self.shares.values().map(|share| share.ask_at).min()
    }

    /// How many steps `connection` brought wait, and their sealed bytes.
    #[cfg(test)]
    pub(super) fn share_of(&self, connection: ConnectionKey) -> (usize, usize) {
        self.shares
            .get(&connection)
            .map_or((0, 0), |share| (share.steps, share.bytes))
    }

    /// Counts one step of `bytes` less in `connection`'s buffer share, and forgets the share once nothing of it waits.
    fn lessen(&mut self, connection: ConnectionKey, bytes: usize) {
        if let Some(share) = self.shares.get_mut(&connection) {
            share.steps -= 1;
            share.bytes -= bytes;
            if share.steps == 0 {
                self.shares.remove(&connection);
            }
        }
    }
}

#[cfg(test)]
mod tests;
