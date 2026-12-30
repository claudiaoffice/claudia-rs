//! A store in memory that fails when told to, for the tests of typing over a failing store (D3050).

use std::cell::Cell;

use claudia_core::replication::{AuthorId, Dot, OpeningId, VersionVector};
use claudia_core::storage::{
    BlobAddress, CoverLine, DroppedForGood, DroppedKeySlot, EpochKeysHash, KeptPeople, MemoryStore, SealedEpochKeys,
    SealedKeySlot, SealedLock, SealedOpening, SealedPeopleRecord, SealedStep, Store, TakeBack,
};

/// A store failure, injected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failed;

impl std::fmt::Display for Failed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the disk is full")
    }
}

impl std::error::Error for Failed {}

/// A store in memory whose writes fail once `succeeding` more have worked; `None` never fails.
#[derive(Debug, Default, Clone)]
pub(crate) struct Failing {
    inner: MemoryStore,
    /// How many more writes work; `None` never fails.
    pub(crate) succeeding: Cell<Option<u32>>,
    /// How many more writes work before one fails, once; the writes after it work again.
    pub(crate) one_failure_after: Cell<Option<u32>>,
}

impl Failing {
    fn write(&mut self, keep: impl FnOnce(&mut MemoryStore)) -> Result<(), Failed> {
        match self.one_failure_after.get() {
            Some(0) => {
                self.one_failure_after.set(None);
                return Err(Failed);
            }
            Some(left) => self.one_failure_after.set(Some(left - 1)),
            None => {}
        }
        match self.succeeding.get() {
            Some(0) => return Err(Failed),
            Some(left) => self.succeeding.set(Some(left - 1)),
            None => {}
        }
        keep(&mut self.inner);
        Ok(())
    }
}

impl Store for Failing {
    type Error = Failed;

    fn append(&mut self, step: SealedStep) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.append(step);
        })
    }

    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Failed> {
        let Ok(step) = self.inner.step(id);
        Ok(step)
    }

    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Failed> {
        let Ok(steps) = self.inner.missing_from(version_vector);
        Ok(steps)
    }

    fn add_opening(&mut self, record: SealedOpening) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.add_opening(record);
        })
    }
    fn opening(&self, id: OpeningId) -> Result<Option<SealedOpening>, Failed> {
        let Ok(record) = self.inner.opening(id);
        Ok(record)
    }
    fn openings(&self) -> Result<Vec<SealedOpening>, Failed> {
        let Ok(openings) = self.inner.openings();
        Ok(openings)
    }
    fn take_back(&mut self, back: &TakeBack) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.take_back(back);
        })
    }
    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.put_blob(address, bytes);
        })
    }

    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Failed> {
        let Ok(blob) = self.inner.blob(address);
        Ok(blob)
    }

    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.append_lock(entry);
        })
    }

    fn locks(&self) -> Result<Vec<SealedLock>, Failed> {
        let Ok(locks) = self.inner.locks();
        Ok(locks)
    }

    fn lock(&self, id: Dot) -> Result<Option<SealedLock>, Failed> {
        let Ok(entry) = self.inner.lock(id);
        Ok(entry)
    }

    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.prune_locks(pruned, floor);
        })
    }

    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Failed> {
        let Ok(floor) = self.inner.lock_floor();
        Ok(floor)
    }

    fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, Failed> {
        let Ok(is_new) = self.inner.add_people_record(record);
        Ok(is_new)
    }

    fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, Failed> {
        let Ok(is_new) = self.inner.add_key_slot(slot);
        Ok(is_new)
    }

    fn drop_key_slots(&mut self, dropped: &[DroppedKeySlot]) -> Result<(), Failed> {
        let Ok(()) = self.inner.drop_key_slots(dropped);
        Ok(())
    }

    fn add_epoch_keys(&mut self, keys: SealedEpochKeys) -> Result<bool, Failed> {
        let Ok(done) = self.inner.add_epoch_keys(keys);
        Ok(done)
    }

    fn forget_epoch_keys(&mut self, forgotten: &[EpochKeysHash]) -> Result<(), Failed> {
        let Ok(()) = self.inner.forget_epoch_keys(forgotten);
        Ok(())
    }

    fn drop_for_good(&mut self, dropped: &[DroppedForGood]) -> Result<(), Failed> {
        let Ok(()) = self.inner.drop_for_good(dropped);
        Ok(())
    }

    fn dropped(&self) -> Result<Vec<DroppedForGood>, Failed> {
        let Ok(done) = self.inner.dropped();
        Ok(done)
    }

    fn set_cover(&mut self, cover: &CoverLine) -> Result<(), Failed> {
        let Ok(()) = self.inner.set_cover(cover);
        Ok(())
    }

    fn cover(&self) -> Result<Option<CoverLine>, Failed> {
        let Ok(done) = self.inner.cover();
        Ok(done)
    }

    fn people(&self) -> Result<KeptPeople, Failed> {
        let Ok(people) = self.inner.people();
        Ok(people)
    }

    fn use_session_of(&mut self, author: AuthorId) -> Result<(), Failed> {
        let Ok(()) = self.inner.use_session_of(author);
        Ok(())
    }

    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.save_session(sealed);
        })
    }

    fn session(&self) -> Result<Option<Vec<u8>>, Failed> {
        let Ok(sealed) = self.inner.session();
        Ok(sealed)
    }

    fn clear_session(&mut self) -> Result<(), Failed> {
        self.write(|inner| {
            let Ok(()) = inner.clear_session();
        })
    }
}
