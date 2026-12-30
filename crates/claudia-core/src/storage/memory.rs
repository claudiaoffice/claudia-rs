//! The store in memory: for tests, and for a replica that keeps nothing.

use std::collections::BTreeMap;
use std::convert::Infallible;

use super::{
    BlobAddress, CoverLine, DROPPED_LIMIT, DroppedForGood, DroppedKeySlot, KeptPeople, SealedEpochKeys, SealedKeySlot,
    SealedLock, SealedOpening, SealedPeopleRecord, SealedStep, Store, TakeBack, ToForget,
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
    /// What was dropped for good, as it was dropped together, the oldest first.
    dropped: Vec<Vec<DroppedForGood>>,
    cover: Option<CoverLine>,
    /// Whose session is saved and read; none before anyone signed in.
    session_of: Option<AuthorId>,
    sessions: BTreeMap<Option<AuthorId>, Vec<u8>>,
}

impl MemoryStore {
    /// Whether `what` was dropped for good, as far as is remembered.
    fn is_dropped(&self, what: DroppedForGood) -> bool {
        self.dropped.iter().any(|together| together.contains(&what))
    }

    /// Says anew where each step is, once some are gone.
    fn number_the_steps(&mut self) {
        self.places = self.steps.iter().enumerate().map(|(at, kept)| (kept.id, at)).collect();
    }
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

    fn opening(&self, id: OpeningId) -> Result<Option<SealedOpening>, Infallible> {
        Ok(self.openings.iter().find(|kept| kept.id == id).cloned())
    }

    fn openings(&self) -> Result<Vec<SealedOpening>, Infallible> {
        Ok(self.openings.clone())
    }

    fn take_back(&mut self, back: &TakeBack) -> Result<(), Infallible> {
        self.openings.retain(|kept| !back.names_record(kept.id));
        let (mut stays, mut lock_stays) = (back.stays_of_steps(), back.stays_of_locks());
        self.steps.retain(|kept| stays(kept.id));
        self.locks.retain(|kept| lock_stays(kept.id));
        self.number_the_steps();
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

    fn add_epoch_keys(&mut self, keys: SealedEpochKeys) -> Result<bool, Infallible> {
        let is_new = self.people.epoch_keys.iter().all(|kept| kept.hash != keys.hash);
        if is_new {
            self.people.epoch_keys.push(keys);
        }
        Ok(is_new)
    }

    fn forget_people(&mut self, forgotten: &ToForget) -> Result<(), Infallible> {
        let people = &mut self.people;
        people
            .epoch_keys
            .retain(|kept| !forgotten.epoch_keys.contains(&kept.hash));
        people.records.retain(|kept| !forgotten.records.contains(&kept.hash));
        people
            .key_slots
            .retain(|kept| !forgotten.key_slots.contains(&kept.hash));
        Ok(())
    }

    fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, Infallible> {
        let is_new = self.people.records.iter().all(|kept| kept.hash != record.hash)
            && !self.is_dropped(DroppedForGood::PeopleRecord(record.hash));
        if is_new {
            self.people.records.push(record);
        }
        Ok(is_new)
    }

    fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, Infallible> {
        if self.people.dropped_key_slots.contains_key(&slot.hash) {
            return Ok(false);
        }
        let slots = &mut self.people.key_slots;
        let place = slots.binary_search_by_key(&slot.hash, |kept| kept.hash);
        if let Err(place) = place {
            slots.insert(place, slot);
        }
        Ok(place.is_err())
    }

    fn drop_key_slots(&mut self, dropped: &[DroppedKeySlot]) -> Result<(), Infallible> {
        for slot in dropped {
            self.people.key_slots.retain(|kept| kept.hash != slot.hash);
            self.people.dropped_key_slots.entry(slot.hash).or_insert(slot.code);
        }
        Ok(())
    }

    fn drop_for_good(&mut self, dropped: &[DroppedForGood]) -> Result<(), Infallible> {
        let mut together = Vec::new();
        for &what in dropped {
            if self.is_dropped(what) || together.contains(&what) {
                continue;
            }
            match what {
                DroppedForGood::Opening(opening) => {
                    self.openings.retain(|kept| kept.id != opening);
                    self.steps.retain(|kept| kept.id.opening != opening);
                    self.locks.retain(|kept| kept.id.opening != opening);
                }
                DroppedForGood::PeopleRecord(hash) => self.people.records.retain(|kept| kept.hash != hash),
            }
            together.push(what);
        }
        if !together.is_empty() {
            self.dropped.push(together);
        }
        self.number_the_steps();
        while self.dropped.len() > 1 && self.dropped.iter().map(Vec::len).sum::<usize>() > DROPPED_LIMIT {
            self.dropped.remove(0);
        }
        Ok(())
    }

    fn dropped(&self) -> Result<Vec<DroppedForGood>, Infallible> {
        Ok(self.dropped.concat())
    }

    fn set_cover(&mut self, cover: &CoverLine) -> Result<(), Infallible> {
        self.cover = Some(cover.clone());
        Ok(())
    }

    fn cover(&self) -> Result<Option<CoverLine>, Infallible> {
        Ok(self.cover.clone())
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
