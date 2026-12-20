//! Lock entries and acknowledgements between devices (Taiga #1060, D3162, D3167): the lock entries another device
//! sent, taken in through the kernel's `receive_lock` and passed on once delivered; the ones this device makes, sent
//! to every connection; catch-up's lock entries and acknowledgements; and this device's own acknowledgement, sent
//! after taking in another's catch-up and after a release, at most every five seconds. Nothing is pruned (Q9).

use std::collections::BTreeSet;

use claudia_core::replication::{Dot, LockEntry, LockKind, VersionVector};
use claudia_core::storage::{OverLimit, SealedLock, Store};

use super::buffer_shares::Waiting;
use super::{DocumentHost, HostNow, HostOutput, ShownTextChange};
use crate::host::connections::{
    Acknowledgement, ConnectionEvent, ConnectionKey, Have, LockEntries, PART_BYTES, StepRefusal,
};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Takes in lock entries from another device, or from no connection when `from` is `None`, unsealed here, as a
    /// connection never unseals (D3160), at `now`. What the kernel delivered, and so stored, goes on to every
    /// connection subscribed but `from`; a release delivered makes this device's acknowledgement due. It settles as
    /// receiving a step does: a live session whose claim lost to one delivered ends (D3062, D3102). A floor is not
    /// taken in: the cut prunes nothing between devices (Taiga #1060, Q9), so no device sends one.
    ///
    /// # Errors
    ///
    /// When an entry's bytes are not a lock entry this build reads, or an entry has more parents than the limit
    /// (D3163): nothing is taken in.
    pub fn receive_locks(
        &mut self,
        from: Option<ConnectionKey>,
        locks: &LockEntries,
        now: HostNow,
    ) -> Result<HostOutput, StepRefusal> {
        let Ok(entries) = locks
            .entries
            .iter()
            .map(SealedLock::unseal)
            .collect::<Result<Vec<LockEntry>, _>>()
        else {
            // Untrusted input (coding standards §6): said without its bytes.
            tracing::warn!("a lock entry from another device could not be unsealed and is refused");
            return Err(StepRefusal::Malformed);
        };
        if locks.floor.is_some() {
            tracing::warn!("a lock floor from another device is passed over: no device prunes in this version");
        }
        if entries
            .iter()
            .any(|entry| OverLimit::check_parents(entry.parents.len()).is_err())
        {
            tracing::warn!("a lock entry from another device has more parents than the limit and is refused");
            return Err(StepRefusal::Limit);
        }
        // Each entry's id, its sealed bytes as they came, and whether it was waiting already: before this frame, or as
        // an earlier copy in it.
        let mut seen = BTreeSet::new();
        let came: Vec<(Dot, usize, bool)> = entries
            .iter()
            .zip(&locks.entries)
            .map(|(entry, sealed)| {
                let waited = self.replica.is_lock_waiting(entry.id) || !seen.insert(entry.id);
                (entry.id, sealed.bytes.len(), waited)
            })
            .collect();
        let delivered = self.receive_lock_entries(entries);
        self.buffer_shares
            .delivered(delivered.iter().copied().map(Waiting::Lock));
        let asked_anew = self.keep_locks_waiting(from, &came);
        let (brought, had_waited): (Vec<Dot>, Vec<Dot>) = delivered
            .iter()
            .partition(|id| came.iter().any(|(came, ..)| came == *id));
        let mut connections = self.locks_to_subscribed(from, &brought);
        connections.extend(self.locks_to_subscribed(None, &had_waited));
        connections.extend(asked_anew);
        if self.delivered_a_release(&delivered) && self.acknowledgements.release_taken_in(now) {
            connections.extend(self.send_own_acknowledgement(now));
        }
        let output = HostOutput {
            connections,
            ..HostOutput::default()
        };
        Ok(self.finish(output, now, ShownTextChange::Any { cause: None }))
    }

    /// Keeps, in `from`'s buffer share, each lock entry that `came` (its id, its sealed bytes and whether it was
    /// waiting already) and waits now; says which connections are asked anew when the share is full. A connection
    /// detached, or none, has no share.
    fn keep_locks_waiting(
        &mut self,
        from: Option<ConnectionKey>,
        came: &[(Dot, usize, bool)],
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let Some(from) = from.filter(|&from| self.is_attached(from)) else {
            return Vec::new();
        };
        let mut asked_anew = Vec::new();
        for &(id, bytes, waited) in came {
            if self.replica.is_lock_waiting(id) {
                asked_anew.extend(self.keep_waiting(from, Waiting::Lock(id), bytes, waited));
            }
        }
        asked_anew
    }

    /// Takes in a claim or release from no connection, as one that came from a device not connected now would be:
    /// [`DocumentHost::receive_locks`] for one entry this build made.
    pub fn receive_lock(&mut self, entry: &LockEntry, now: HostNow) -> HostOutput {
        let locks = LockEntries {
            entries: vec![SealedLock::seal(entry)],
            floor: None,
        };
        // An entry sealed here always unseals.
        self.receive_locks(None, &locks, now).unwrap_or_default()
    }

    /// The lock entries `ids`, sealed as stored, for every connection subscribed but `from`. An entry that waited for
    /// what it follows goes to every connection, as which brought it is not kept: one that has it passes it over.
    pub(super) fn locks_to_subscribed(
        &self,
        from: Option<ConnectionKey>,
        ids: &[Dot],
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let entries = self.sealed_locks(ids);
        if entries.is_empty() {
            return Vec::new();
        }
        self.to_subscribed(from, &ConnectionEvent::Locks(LockEntries { entries, floor: None }))
    }

    /// The lock entries delivered since the lock version vector was `before`, in the order kept: those a step
    /// delivered, as they waited for it.
    pub(super) fn locks_delivered_since(&self, before: &VersionVector) -> Vec<Dot> {
        self.replica
            .lock_entries()
            .into_iter()
            .map(|entry| entry.id)
            .filter(|&id| !before.contains(id))
            .collect()
    }

    /// Takes in `entries` in their order, and returns the ids of the entries delivered. When the store fails, those
    /// delivered before still count, the rest are passed over, and the document closes (D3093).
    fn receive_lock_entries(&mut self, entries: Vec<LockEntry>) -> Vec<Dot> {
        let mut delivered = Vec::new();
        for entry in entries {
            match self.replica.receive_lock(entry) {
                Ok(ids) => delivered.extend(ids),
                Err(error) => {
                    delivered.extend(error.delivered);
                    // Neither the error nor the document is logged: the error names the document's file (§6).
                    tracing::warn!("a lock entry from another device could not be stored; the document closes");
                    self.write_failed = true;
                    break;
                }
            }
        }
        delivered
    }

    /// Whether one of the entries `delivered` is a release.
    pub(super) fn delivered_a_release(&self, delivered: &[Dot]) -> bool {
        self.replica
            .lock_entries()
            .into_iter()
            .any(|entry| delivered.contains(&entry.id) && matches!(entry.kind, LockKind::Release { .. }))
    }

    /// The lock entries `ids`, sealed as stored, in the order given; one pruned meanwhile is left out.
    pub(super) fn sealed_locks(&self, ids: &[Dot]) -> Vec<SealedLock> {
        let entries = self.replica.lock_entries();
        ids.iter()
            .filter_map(|id| entries.iter().find(|entry| entry.id == *id))
            .map(|entry| SealedLock::seal(entry))
            .collect()
    }

    /// `event` for every connection subscribed but `from`, in the order they attached.
    pub(super) fn to_subscribed(
        &self,
        from: Option<ConnectionKey>,
        event: &ConnectionEvent,
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        self.subscribed()
            .filter(|&key| Some(key) != from)
            .map(|key| (key, event.clone()))
            .collect()
    }

    /// Takes in an acknowledgement another device sent on `from`: kept if it says more than those kept of its replica,
    /// and then passed on, as it came, to every connection subscribed but `from` (D3162, D3167).
    pub fn receive_acknowledgement(
        &mut self,
        from: ConnectionKey,
        acknowledgement: Acknowledgement,
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        if !self.acknowledgements.keep(acknowledgement.clone()) {
            return Vec::new();
        }
        self.to_subscribed(Some(from), &ConnectionEvent::Acknowledgement(acknowledgement))
    }

    /// This device's acknowledgement now, kept, for every connection subscribed (D3162).
    pub(super) fn send_own_acknowledgement(&mut self, now: HostNow) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let acknowledged = self.replica.acknowledged();
        let own = Acknowledgement {
            replica: self.folder.replica(),
            steps: acknowledged.steps,
            locks: acknowledged.locks,
        };
        self.acknowledgements.keep(own.clone());
        self.acknowledgements.own_sent(now);
        self.to_subscribed(None, &ConnectionEvent::Acknowledgement(own))
    }

    /// This device's acknowledgement, if a release taken in made it due by `now`.
    pub(super) fn own_acknowledgement_if_due(&mut self, now: HostNow) -> Vec<(ConnectionKey, ConnectionEvent)> {
        if !self.acknowledgements.is_own_due(now) {
            return Vec::new();
        }
        self.send_own_acknowledgement(now)
    }

    /// Catch-up's lock entries and acknowledgements for the other end (D3162, D3167): the lock entries `theirs` lacks,
    /// in the order the store keeps them, in parts of at most [`PART_BYTES`] sealed bytes, or one entry, with the floor
    /// in the last if the other lacks what it counts; and every acknowledgement known. Asked for after the last part of
    /// steps, once the connection is subscribed, so that an entry delivered meanwhile goes out live or here, maybe
    /// both, which the other passes over.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub fn lock_catch_up(&self, theirs: &Have) -> Result<(Vec<LockEntries>, Vec<Acknowledgement>), S::Error> {
        let store = self.replica.store();
        let mut parts: Vec<LockEntries> = Vec::new();
        let mut bytes = 0;
        for entry in store.locks()? {
            if theirs.locks.contains(entry.id) {
                continue;
            }
            match parts.last_mut() {
                Some(part) if bytes + entry.bytes.len() <= PART_BYTES => {
                    bytes += entry.bytes.len();
                    part.entries.push(entry);
                }
                _ => {
                    bytes = entry.bytes.len();
                    parts.push(LockEntries {
                        entries: vec![entry],
                        floor: None,
                    });
                }
            }
        }
        if !theirs.locks.includes(&self.have().locks)
            && let Some(floor) = store.lock_floor()?
        {
            match parts.last_mut() {
                Some(part) => part.floor = Some(floor),
                None => parts.push(LockEntries {
                    entries: Vec::new(),
                    floor: Some(floor),
                }),
            }
        }
        Ok((parts, self.acknowledgements.all()))
    }
}

#[cfg(test)]
mod tests;
