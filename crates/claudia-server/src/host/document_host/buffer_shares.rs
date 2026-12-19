//! Each connection's buffer share (D3163): which connection brought each step that waits in the causal buffer, and how
//! many steps and sealed bytes of each connection wait. The kernel keeps the steps and knows no connection; the
//! document host keeps this record beside it, so that it can drop what one connection brought when its buffer share
//! is full or it closes, and send a step released from the buffer to every connection but the one that brought it
//! (D3162).

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::Dot;

use crate::host::connections::ConnectionKey;

/// The most steps one connection brought that may wait in the causal buffer (D3163): at as many, they are dropped.
pub const BUFFER_SHARE_STEPS: usize = 1000;

/// The most sealed bytes of the steps one connection brought that may wait in the causal buffer (D3163), counted as
/// they came: at as many, they are dropped.
pub const BUFFER_SHARE_BYTES: usize = 16 * 1024 * 1024;

/// The record of who brought each waiting step, and each connection's buffer share.
#[derive(Debug, Default)]
pub(super) struct BufferShares {
    brought: BTreeMap<Dot, Brought>,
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

/// How much of what one connection brought waits.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct BufferShare {
    steps: usize,
    bytes: usize,
}

/// A connection's buffer share, taken out of the record: the steps to drop from the causal buffer, and the other
/// connections to ask anew, as they brought one of them again.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct TakenShare {
    /// The ids of the steps it brought that wait.
    pub(super) steps: Vec<Dot>,
    /// The connections that brought one of them again.
    pub(super) ask_anew: BTreeSet<ConnectionKey>,
}

impl BufferShares {
    /// Keeps that `connection` brought the step `id` of `bytes` sealed bytes, which waits now and was not waiting
    /// before. Returns whether the connection's buffer share is full with it.
    pub(super) fn brought(&mut self, connection: ConnectionKey, id: Dot, bytes: usize) -> bool {
        self.brought.insert(
            id,
            Brought {
                bringer: connection,
                bytes,
                again: BTreeSet::new(),
            },
        );
        let share = self.shares.entry(connection).or_default();
        share.steps += 1;
        share.bytes += bytes;
        share.steps >= BUFFER_SHARE_STEPS || share.bytes >= BUFFER_SHARE_BYTES
    }

    /// Keeps that `connection` brought again the step `id`, which waits as brought before. Its own copy, again, or a
    /// step not in the record, as one no connection brought, is passed over.
    pub(super) fn brought_again(&mut self, connection: ConnectionKey, id: Dot) {
        if let Some(brought) = self.brought.get_mut(&id)
            && brought.bringer != connection
        {
            brought.again.insert(connection);
        }
    }

    /// The connections that brought the waiting step `id`, the first and those that brought it again; none if no
    /// connection did.
    pub(super) fn bringers(&self, id: Dot) -> Vec<ConnectionKey> {
        self.brought.get(&id).map_or_else(Vec::new, |brought| {
            std::iter::once(brought.bringer)
                .chain(brought.again.iter().copied())
                .collect()
        })
    }

    /// Forgets the steps `ids`, delivered: they wait no more.
    pub(super) fn delivered(&mut self, ids: &[Dot]) {
        for id in ids {
            if let Some(brought) = self.brought.remove(id) {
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
            taken.steps.push(id);
            taken.ask_anew.append(&mut brought.again);
            false
        });
        self.shares.remove(&connection);
        taken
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
