//! The store in memory: for tests, and for a replica that keeps nothing.

use std::collections::BTreeMap;
use std::convert::Infallible;

use super::{
    BlobAddress, KeptPeople, KeySlotHash, SealedKeySlot, SealedLock, SealedOpening, SealedPeopleRecord, SealedStep,
    Store,
};
use crate::replication::{AuthorId, Dot, OpeningId, VersionVector};

/// A store that keeps everything in memory and never fails. What it holds is gone when it is dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryStore {
    openings: Vec<SealedOpening>,
    steps: Vec<SealedStep>,
    places: BTreeMap<Dot, usize>,
    blobs: BTreeMap<BlobAddress, Vec<u8>>,
    locks: Vec<SealedLock>,
    lock_floor: Option<Vec<u8>>,
    people: KeptPeople,
    /// Whose session is saved and read; none before anyone signed in.
    session_of: Option<AuthorId>,
    sessions: BTreeMap<Option<AuthorId>, Vec<u8>>,
}

impl Store for MemoryStore {
    type Error = Infallible;

    fn append(&mut self, step: SealedStep) -> Result<(), Infallible> {
        self.places.insert(step.id, self.steps.len());
        self.steps.push(step);
        Ok(())
    }

    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Infallible> {
        Ok(self.places.get(&id).map(|&place| self.steps[place].clone()))
    }

    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Infallible> {
        Ok(self
            .steps
            .iter()
            .filter(|step| !version_vector.contains(step.id))
            .cloned()
            .collect())
    }

    fn add_opening(&mut self, record: SealedOpening) -> Result<(), Infallible> {
        self.openings.push(record);
        Ok(())
    }

    fn openings(&self) -> Result<Vec<SealedOpening>, Infallible> {
        Ok(self.openings.clone())
    }

    fn take_back(&mut self, opening: OpeningId, step: Option<u64>, lock: Option<u64>) -> Result<(), Infallible> {
        let is_from =
            |id: Dot, first: Option<u64>| id.opening == opening && first.is_some_and(|first| id.counter >= first);
        self.steps.retain(|kept| !is_from(kept.id, step));
        self.locks.retain(|kept| !is_from(kept.id, lock));
        self.places = self.steps.iter().enumerate().map(|(at, kept)| (kept.id, at)).collect();
        Ok(())
    }

    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Infallible> {
        self.blobs.entry(address).or_insert_with(|| bytes.to_vec());
        Ok(())
    }

    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Infallible> {
        Ok(self.blobs.get(address).cloned())
    }

    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Infallible> {
        self.locks.push(entry);
        Ok(())
    }

    fn locks(&self) -> Result<Vec<SealedLock>, Infallible> {
        Ok(self.locks.clone())
    }

    fn lock(&self, id: Dot) -> Result<Option<SealedLock>, Infallible> {
        Ok(self.locks.iter().rev().find(|entry| entry.id == id).cloned())
    }

    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Infallible> {
        self.locks.retain(|entry| !pruned.contains(&entry.id));
        self.lock_floor = Some(floor.to_vec());
        Ok(())
    }

    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Infallible> {
        Ok(self.lock_floor.clone())
    }

    fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, Infallible> {
        let is_new = self.people.records.iter().all(|kept| kept.id != record.id);
        if is_new {
            self.people.records.push(record);
        }
        Ok(is_new)
    }

    fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, Infallible> {
        if self.people.dropped_key_slots.contains(&slot.hash) {
            return Ok(false);
        }
        let slots = &mut self.people.key_slots;
        let place = slots.binary_search_by_key(&slot.hash, |kept| kept.hash);
        if let Err(place) = place {
            slots.insert(place, slot);
        }
        Ok(place.is_err())
    }

    fn drop_key_slots(&mut self, dropped: &[KeySlotHash]) -> Result<(), Infallible> {
        self.people.key_slots.retain(|slot| !dropped.contains(&slot.hash));
        self.people.dropped_key_slots.extend(dropped);
        Ok(())
    }

    fn people(&self) -> Result<KeptPeople, Infallible> {
        Ok(self.people.clone())
    }

    fn use_session_of(&mut self, author: AuthorId) -> Result<(), Infallible> {
        self.session_of = Some(author);
        Ok(())
    }

    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Infallible> {
        self.sessions.insert(self.session_of, sealed.to_vec());
        Ok(())
    }

    fn session(&self) -> Result<Option<Vec<u8>>, Infallible> {
        Ok(self.sessions.get(&self.session_of).cloned())
    }

    fn clear_session(&mut self) -> Result<(), Infallible> {
        self.sessions.remove(&self.session_of);
        Ok(())
    }
}
