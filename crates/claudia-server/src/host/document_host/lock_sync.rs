//! Lock entries and acknowledgements between devices (Taiga #1060, D3162, D3167): the lock entries another device
//! sent, taken in through the kernel and passed on once kept; the ones this device makes, sent
//! to every connection; catch-up's lock entries and acknowledgements; and this device's own acknowledgement, sent
//! after taking in another's catch-up and after a release, at most every five seconds. Nothing is pruned (Q9).

use std::collections::BTreeSet;

use claudia_core::people::Writers;
use claudia_core::replication::{Dot, LockEntry, LockKind, Replica};
use claudia_core::storage::{Envelope, SealedLock, Store};

use super::buffer_shares::Waiting;
use super::connections::only_kept;
use super::document::Document;
use super::{DocumentHost, HostNow, HostOutput, ShownTextChange};
use crate::host::connections::{
    Acknowledgement, ConnectionEvent, ConnectionKey, Have, LockEntries, PART_BYTES, StepRefusal,
};

impl<S: Store> DocumentHost<S>
where
    S::Error: Send + Sync + 'static,
{
    /// Takes in lock entries from another device, or from no connection when `from` is `None`, unsealed here, as a
    /// connection never unseals (D3160), at `now`. What is kept now goes on to every
    /// connection subscribed but `from`, as it came; a release delivered makes this device's acknowledgement due. It settles as
    /// receiving a step does: a live session whose claim lost to one delivered ends (D3062, D3102). A floor is not
    /// taken in: the cut prunes nothing between devices (Taiga #1060, Q9), so no device sends one.
    ///
    /// # Errors
    ///
    /// When an entry's bytes are not a lock entry this build reads, also while the document is locked, as one kept could not be
    /// opened again: nothing is taken in. One with more parents than the limit is delivered nowhere, as a step is.
    pub fn receive_locks(
        &mut self,
        from: Option<ConnectionKey>,
        locks: &LockEntries,
        now: HostNow,
    ) -> Result<HostOutput, StepRefusal> {
        if self.sealing.is_none() && locks.entries.iter().any(|sealed| sealed.unseal().is_err()) {
            // Untrusted input (coding standards §6): said without its bytes.
            tracing::warn!("a lock entry from another device could not be unsealed and is refused");
            return Err(StepRefusal::Malformed);
        }
        if locks.floor.is_some() {
            tracing::warn!("a lock floor from another device is passed over: no device prunes in this version");
        }
        // What stands on each entry, its sealed bytes as they came, and whether it was waiting already: before this frame, or as
        // an earlier copy in it.
        let mut seen = BTreeSet::new();
        let read = |sealed: &SealedLock| {
            let envelope = self.keeper().read_lock(sealed).ok()?;
            let waited = self.keeper().lock_waits(&envelope) || !seen.insert((envelope.id, envelope.hash));
            Some((envelope, sealed.bytes.len(), waited))
        };
        let came: Vec<(Envelope, usize, bool)> = locks.entries.iter().filter_map(read).collect();
        let (kept, delivered, dropped) = self.receive_lock_entries(from, &locks.entries);
        let new = self.undelivered_locks().iter().any(|id| kept.contains(id));
        self.ask_for_what_waits(new, now);
        for bringer in kept
            .iter()
            .flat_map(|&id| self.buffer_shares.bringers(Waiting::Lock(id)))
            .chain(from)
            .collect::<BTreeSet<_>>()
        {
            if !kept.is_empty() {
                self.connections.brought_something(bringer);
            }
        }
        self.buffer_shares
            .kept(kept.iter().chain(&dropped).copied().map(Waiting::Lock));
        let asked_anew = self.keep_locks_waiting(from, &came, now);
        let (brought, had_waited): (Vec<Dot>, Vec<Dot>) = kept
            .iter()
            .partition(|id| came.iter().any(|(came, ..)| came.id == **id));
        let mut connections = self.locks_to_subscribed(from, &brought);
        connections.extend(self.locks_to_subscribed(None, &had_waited));
        connections.extend(asked_anew);
        if self.delivered_a_release(&delivered) && self.acknowledgements.release_taken_in(now) {
            connections.extend(self.send_own_acknowledgement(now));
        }
        let mut output = HostOutput {
            connections,
            ..HostOutput::default()
        };
        if !delivered.is_empty() {
            self.release_dead_claims(&mut output, now);
            self.settle_what_waited(&mut output, now);
        }
        Ok(self.finish(output, now, ShownTextChange::Any { cause: None }))
    }

    /// Keeps, in `from`'s buffer share, each lock entry that `came` (what stands on it, its sealed bytes and whether it was
    /// waiting already) and waits from `now`; says which connections are asked anew when the share is full. A
    /// connection detached, or none, has no share.
    fn keep_locks_waiting(
        &mut self,
        from: Option<ConnectionKey>,
        came: &[(Envelope, usize, bool)],
        now: HostNow,
    ) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let Some(from) = from.filter(|&from| self.is_attached(from)) else {
            return Vec::new();
        };
        let mut asked_anew = Vec::new();
        for &(envelope, bytes, waited) in came {
            if self.keeper().lock_waits(&envelope) {
                let id = (Waiting::Lock(envelope.id), envelope.hash);
                asked_anew.extend(self.keep_waiting(from, id, bytes, waited, now));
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

    /// Takes in `entries` in their order, and returns the ids of the entries kept, of those delivered, and of those that
    /// waited and are dropped as they don't fit.
    /// When the store fails, those before still count, the rest are passed over, and the document closes (D3093).
    fn receive_lock_entries(
        &mut self,
        from: Option<ConnectionKey>,
        entries: &[SealedLock],
    ) -> (Vec<Dot>, Vec<Dot>, Vec<Dot>) {
        let (mut kept, mut delivered, mut dropped) = (Vec::new(), Vec::new(), Vec::new());
        for sealed in entries {
            let Ok(envelope) = self.keeper().read_lock(sealed) else {
                // An honest device can have it from a file that somebody changed (D3274).
                tracing::debug!("a lock entry from another device is none, and is passed over");
                continue;
            };
            let is_here = self.keeper().locks().contains(envelope.id) || self.keeper().lock_waits(&envelope);
            if !is_here && !self.takes_of(from, envelope.id.opening, sealed.bytes.len()) {
                continue;
            }
            let result = if let Document::Unlocked(signed_in) = &mut self.document {
                let counts = Writers::new(&signed_in.people, Some(signed_in.user));
                let result = signed_in.replica.receive_sealed_lock(sealed.clone(), &counts);
                result.map_err(|error| error.received)
            } else {
                only_kept(self.keeper_mut().keep_lock(envelope, sealed.clone()))
            };
            let failed = result.is_err();
            let received = result.unwrap_or_else(|received| received);
            kept.extend(received.kept);
            dropped.extend(self.keeper().just_dropped());
            delivered.extend(received.locks_delivered);
            if failed {
                // Neither the error nor the document is logged: the error names the document's file (§6).
                tracing::warn!("a lock entry from another device could not be stored; the document closes");
                self.write_failed = true;
                break;
            }
        }
        (kept, delivered, dropped)
    }

    /// Whether one of the entries `delivered` is a release.
    pub(super) fn delivered_a_release(&self, delivered: &[Dot]) -> bool {
        self.replica()
            .map_or_default(Replica::lock_entries)
            .into_iter()
            .any(|entry| delivered.contains(&entry.id) && matches!(entry.kind, LockKind::Release { .. }))
    }

    /// The lock entries `ids`, as the store keeps them, in the order given; one it cannot give is left out.
    pub(super) fn sealed_locks(&self, ids: &[Dot]) -> Vec<SealedLock> {
        let store = self.store();
        ids.iter().filter_map(|&id| store.lock(id).ok().flatten()).collect()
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

    /// This device's acknowledgement now, kept, for every connection subscribed (D3162). None while the document is locked, in
    /// which nothing is made: it is sent once somebody signs in.
    pub(super) fn send_own_acknowledgement(&mut self, now: HostNow) -> Vec<(ConnectionKey, ConnectionEvent)> {
        let Some(replica) = self.replica() else {
            return Vec::new();
        };
        let acknowledged = replica.acknowledged();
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
    /// in the order the store keeps them, in parts of at most [`PART_BYTES`] sealed bytes, or one entry, with no floor
    /// as nothing is pruned (Q9); and every acknowledgement known. Asked for after the last part of
    /// steps, once the connection is subscribed, so that an entry delivered meanwhile goes out live or here, maybe
    /// both, which the other passes over.
    ///
    /// # Errors
    ///
    /// When the store cannot be read.
    pub fn lock_catch_up(&self, theirs: &Have) -> Result<(Vec<LockEntries>, Vec<Acknowledgement>), S::Error> {
        let store = self.store();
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
        Ok((parts, self.acknowledgements.all()))
    }
}

#[cfg(test)]
mod tests;
