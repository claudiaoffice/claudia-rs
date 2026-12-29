//! Each connection's buffer share (D3163): which connection brought each step that waits for the one before it in its opening,
//! and how many steps and sealed bytes of each connection wait. The kernel's keeper holds the steps and knows no connection; the
//! document host keeps this record beside it, so that it can drop what one connection brought when its buffer share
//! is full or it closes, and send a step released from the buffer to every connection but the one that brought it
//! (D3162). The connections that brought what waits are also asked anew once it has waited a while, and again while
//! it waits, so that a step lost on a connection that stays up is sent again (D3162, Taiga #1201).

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::Dot;
use claudia_core::storage::EntryHash;

use crate::host::connections::ConnectionKey;

/// The most steps one connection brought that may wait for the ones before them (D3163): at as many, they are dropped.
pub const BUFFER_SHARE_STEPS: usize = 1000;

/// The most sealed bytes of the steps one connection brought that may wait for the ones before them (D3163), counted as
/// they came: at as many, they are dropped.
pub const BUFFER_SHARE_BYTES: usize = 16 * 1024 * 1024;

/// The seconds what a connection brought waits at least before it is asked anew, and again after each ask while it
/// still waits (D3162, Taiga #1201): longer than a round trip of catch-up, so that a step whose parent is on its way is
/// not asked for.
pub(super) const ASK_ANEW_AFTER: u64 = 2;

/// The wall second by which a wait begun within the wall second `now` has lasted [`ASK_ANEW_AFTER`] at least: the
/// clock counts whole seconds, so one more.
fn asked_after_waiting_from(now: u64) -> u64 {
    now.saturating_add(ASK_ANEW_AFTER + 1)
}

/// What waits and was brought by a connection: a step or a lock entry, for the one before it in its opening (Taiga
/// #1060). Steps and lock entries are numbered apart, so one of each may have the same dot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Waiting {
    /// A step, by its id.
    Step(Dot),
    /// A lock entry, by its id.
    Lock(Dot),
}

/// Before and after every hash.
const FIRST: EntryHash = [0; 32];
const LAST: EntryHash = [u8::MAX; 32];

/// The record of who brought each waiting step and lock entry, and each connection's buffer share, which counts both.
#[derive(Debug, Default)]
pub(super) struct BufferShares {
    /// By what waits and its hash: several different ones can wait under one id, as when an opening made two (D3274), and each counts.
    brought: BTreeMap<(Waiting, EntryHash), Brought>,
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BufferShare {
    steps: usize,
    bytes: usize,
    /// The wall second at which the connection is asked anew, if something of its share still waits then: set when
    /// the first of the share began to wait, and again at each ask.
    ask_at: u64,
}

/// A connection's buffer share, taken out of the record: the steps to drop, and the other
/// connections to ask anew, as they brought one of them again.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct TakenShare {
    /// The steps it brought that wait, each by its id and hash.
    pub(super) steps: Vec<(Dot, EntryHash)>,
    /// The lock entries it brought that wait.
    pub(super) locks: Vec<(Dot, EntryHash)>,
    /// The connections that brought one of them again.
    pub(super) ask_anew: BTreeSet<ConnectionKey>,
}

impl BufferShares {
    /// Keeps that `connection` brought `id`, of `bytes` sealed bytes, which waits now, at the wall second `now`, and
    /// was not waiting before. The first of a share to wait sets when the connection is asked anew. Returns whether
    /// the connection's buffer share is full with it.
    pub(super) fn brought(
        &mut self,
        connection: ConnectionKey,
        id: (Waiting, EntryHash),
        bytes: usize,
        now: u64,
    ) -> bool {
        self.brought.insert(
            id,
            Brought {
                bringer: connection,
                bytes,
                again: BTreeSet::new(),
            },
        );
        let share = self.shares.entry(connection).or_insert_with(|| BufferShare {
            steps: 0,
            bytes: 0,
            ask_at: asked_after_waiting_from(now),
        });
        share.steps += 1;
        share.bytes += bytes;
        share.steps >= BUFFER_SHARE_STEPS || share.bytes >= BUFFER_SHARE_BYTES
    }

    /// Keeps that `connection` brought again `id`, which waits as brought before. Its own copy, again, or a
    /// step not in the record, as one no connection brought, is passed over.
    pub(super) fn brought_again(&mut self, connection: ConnectionKey, id: (Waiting, EntryHash)) {
        if let Some(brought) = self.brought.get_mut(&id)
            && brought.bringer != connection
        {
            brought.again.insert(connection);
        }
    }

    /// The connections that brought `id`, waiting, the first and those that brought it again; none if no
    /// connection did.
    pub(super) fn bringers(&self, id: Waiting) -> Vec<ConnectionKey> {
        let brought = self.brought.range((id, FIRST)..=(id, LAST));
        brought
            .flat_map(|(_, brought)| std::iter::once(brought.bringer).chain(brought.again.iter().copied()))
            .collect()
    }

    /// Forgets `ids`, kept, or dropped as they don't fit: nothing waits under them any more.
    pub(super) fn kept(&mut self, ids: impl IntoIterator<Item = Waiting>) {
        for id in ids {
            while let Some((&key, _)) = self.brought.range((id, FIRST)..=(id, LAST)).next() {
                if let Some(brought) = self.brought.remove(&key) {
                    self.lessen(brought.bringer, brought.bytes);
                }
            }
        }
    }

    /// Takes `connection`'s buffer share out of the record: what it brought that waits, to be dropped.
    pub(super) fn take(&mut self, connection: ConnectionKey) -> TakenShare {
        let mut taken = TakenShare::default();
        self.brought.retain(|&(id, hash), brought| {
            if brought.bringer != connection {
                return true;
            }
            match id {
                Waiting::Step(step) => taken.steps.push((step, hash)),
                Waiting::Lock(lock) => taken.locks.push((lock, hash)),
            }
            taken.ask_anew.append(&mut brought.again);
            false
        });
        self.shares.remove(&connection);
        taken
    }

    /// The connections to ask anew at the wall second `now` (D3162, Taiga #1201): each whose share has waited
    /// [`ASK_ANEW_AFTER`] since its first began to wait or it was last asked, and each that brought again one of such a
    /// share. A share due is asked again as long later while it still waits. After the clock was set back, a share
    /// is asked no later than as long from `now`, and no sooner.
    pub(super) fn ask_anew_due(&mut self, now: u64) -> BTreeSet<ConnectionKey> {
        let next = asked_after_waiting_from(now);
        let mut due = BTreeSet::new();
        for (&connection, share) in &mut self.shares {
            if share.ask_at <= now {
                due.insert(connection);
                share.ask_at = next;
            } else if share.ask_at > next {
                share.ask_at = next;
            }
        }
        let again = self
            .brought
            .values()
            .filter(|brought| due.contains(&brought.bringer))
            .flat_map(|brought| brought.again.iter().copied())
            .collect::<Vec<_>>();
        due.extend(again);
        due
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
