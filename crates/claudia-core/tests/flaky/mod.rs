//! A store in memory that fails when told to, and the helpers of the tests that use it.

use std::cell::Cell;

use claudia_core::replication::{AllowAll, AuthorId, Dot, Key, OpeningId, Primitive, Primitives, Replica, Sequence};
use claudia_core::storage::{
    BlobAddress, CoverLine, DroppedForGood, DroppedKeySlot, KeptPeople, MemoryStore, SealedEpochKeys, SealedKeySlot,
    SealedLock, SealedOpening, SealedPeopleRecord, SealedStep, Store, TakeBack, ToForget,
};

use super::document;

/// A store failure, injected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Failed;

impl std::fmt::Display for Failed {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "the disk is full")
    }
}

impl std::error::Error for Failed {}

/// A store in memory whose appends fail once `succeeding` more have worked; `None` never fails. When `lands` is set,
/// the first write that fails is kept all the same, as the disk may keep a write whose flush failed; then the store
/// refuses every write after it, as `JsonLinesStore` does after a failed flush, until it is opened again. When `once` is
/// set, the store works again after the first write that fails.
#[derive(Debug, Default)]
pub(crate) struct Flaky {
    pub(crate) inner: MemoryStore,
    pub(crate) succeeding: Cell<Option<u32>>,
    pub(crate) lands: Cell<bool>,
    pub(crate) refusing: Cell<bool>,
    pub(crate) once: Cell<bool>,
}

impl Flaky {
    pub(crate) fn fail_after(&self, appends: u32) {
        self.succeeding.set(Some(appends));
    }

    pub(crate) fn work(&self) {
        self.succeeding.set(None);
    }

    fn is_failing(&self) -> bool {
        self.succeeding.get() == Some(0)
    }
}

impl Store for Flaky {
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

    fn missing_from(
        &self,
        version_vector: &claudia_core::replication::VersionVector,
    ) -> Result<Vec<SealedStep>, Failed> {
        if self.is_failing() {
            return Err(Failed);
        }
        let Ok(steps) = self.inner.missing_from(version_vector);
        Ok(steps)
    }

    fn add_opening(&mut self, record: SealedOpening) -> Result<(), Failed> {
        let Ok(()) = self.inner.add_opening(record);
        Ok(())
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
        let Ok(()) = self.inner.take_back(back);
        Ok(())
    }

    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Failed> {
        let Ok(()) = self.inner.put_blob(address, bytes);
        Ok(())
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

    fn forget_people(&mut self, forgotten: &ToForget) -> Result<(), Failed> {
        let Ok(()) = self.inner.forget_people(forgotten);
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

impl Flaky {
    /// Counts a write and makes it with `keep`: fails once the writes that succeed are used up, keeping the first
    /// that fails if it lands, and every write after that one.
    fn write(&mut self, keep: impl FnOnce(&mut MemoryStore)) -> Result<(), Failed> {
        if self.refusing.get() {
            return Err(Failed);
        }
        match self.succeeding.get() {
            Some(0) => {
                if self.once.get() {
                    self.work();
                }
                if self.lands.get() {
                    keep(&mut self.inner);
                    self.refusing.set(true);
                }
                return Err(Failed);
            }
            Some(left) => self.succeeding.set(Some(left - 1)),
            None => {}
        }
        keep(&mut self.inner);
        Ok(())
    }
}

pub(crate) fn text() -> Key {
    Key::of_document("text")
}

pub(crate) fn typing(after: Option<Dot>, text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: self::text(),
        after,
        text: text.to_owned(),
    }])
}

pub(crate) fn words(replica: &Replica<impl Store>) -> String {
    replica.content().text(&text()).map_or_else(String::new, Sequence::text)
}

pub(crate) fn dot(opening: OpeningId, counter: u64) -> Dot {
    Dot { opening, counter }
}

/// An empty replica opened as `opening` over a store that fails when told to, with the creating step received.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests, where an empty store that does not open is the failure wanted"
)]
pub(crate) fn flaky(opening: OpeningId) -> Replica<Flaky> {
    let mut replica = Replica::open(opening, Flaky::default(), &AllowAll).unwrap();
    document::receive_document(&mut replica, &AllowAll);
    replica
}
