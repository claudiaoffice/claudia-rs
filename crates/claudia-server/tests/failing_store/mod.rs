//! A store in memory for the tests, which fails or panics where a test wants it to.

use claudia_core::replication::{AuthorId, Dot, OpeningId, VersionVector};
use claudia_core::storage::{
    BlobAddress, CoverLine, DroppedForGood, DroppedKeySlot, KeptPeople, MemoryStore, SealedEpochKeys, SealedKeySlot,
    SealedLock, SealedOpening, SealedPeopleRecord, SealedStep, Store, TakeBack, ToForget,
};

/// A store in memory whose appends fail, or panic, from a given one on; and whose lock entries and saved sessions
/// fail from a given one on, if a test says so.
#[derive(Debug, Default)]
pub(crate) struct FailingStore {
    store: MemoryStore,
    appended: usize,
    /// How many appends succeed, and what the next ones do.
    from: Option<(usize, Then)>,
    locked: usize,
    /// How many lock entries are written before the next ones fail; `None`: none fails.
    pub(crate) locks_from: Option<usize>,
    saved: usize,
    /// How many sessions are saved before the next saves fail; `None`: none fails.
    pub(crate) saves_from: Option<usize>,
    recorded: usize,
    /// How many people records are written, and what the next ones do; `None`: none fails.
    pub(crate) people_from: Option<(usize, Then)>,
    /// Whether no record of an opening can be written.
    pub(crate) keeps_no_opening: bool,
}

/// Each test file that shares this uses a part of it: the rest is named here, so that it doesn't count as dead.
const _: () = {
    let _ = (FailingStore::holding, FailingStore::fails_after);
};

/// What the appends of a [`FailingStore`] do once it fails.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Then {
    /// They fail.
    Fail,
    /// They panic.
    Panic,
}

/// The failure of a [`FailingStore`].
#[derive(Debug)]
pub(crate) struct Failed;

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the store failed")
    }
}

impl std::error::Error for Failed {}

impl FailingStore {
    /// A store that never fails, and holds what is in `store`, which counts for nothing.
    pub(crate) fn holding(store: MemoryStore) -> Self {
        Self {
            store,
            ..Self::default()
        }
    }

    /// Lets the next `succeed` appends succeed, and those after them do `then`.
    pub(crate) fn fails_after(&mut self, succeed: usize, then: Then) {
        self.from = Some((succeed, then));
    }

    /// A store whose first `succeed` appends succeed, and the next ones do `then`.
    pub(crate) fn after(succeed: usize, then: Then) -> Self {
        Self {
            from: Some((succeed, then)),
            ..Self::default()
        }
    }
}

/// Counts one more write in `written`: a failure once more than `from` were written.
fn count(written: &mut usize, from: Option<usize>) -> Result<(), Failed> {
    *written += 1;
    match from {
        Some(succeed) if *written > succeed => Err(Failed),
        _ => Ok(()),
    }
}

/// As [`count`], but what comes after the first writes does what `from` says.
fn count_or(written: &mut usize, from: Option<(usize, Then)>) -> Result<(), Failed> {
    let counted = count(written, from.map(|(succeed, _)| succeed));
    let panics = counted.is_err() && matches!(from, Some((_, Then::Panic)));
    assert!(!panics, "the store panics, as the test wants");
    counted
}

/// What a store that cannot fail returns.
pub(crate) fn kept<T>(result: Result<T, std::convert::Infallible>) -> T {
    match result {
        Ok(value) => value,
    }
}

impl Store for FailingStore {
    type Error = Failed;

    fn append(&mut self, step: SealedStep) -> Result<(), Failed> {
        count_or(&mut self.appended, self.from)?;
        kept(self.store.append(step));
        Ok(())
    }
    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Failed> {
        Ok(kept(self.store.step(id)))
    }
    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Failed> {
        Ok(kept(self.store.missing_from(version_vector)))
    }
    fn add_opening(&mut self, record: SealedOpening) -> Result<(), Failed> {
        if self.keeps_no_opening {
            return Err(Failed);
        }
        kept(self.store.add_opening(record));
        Ok(())
    }
    fn opening(&self, id: OpeningId) -> Result<Option<SealedOpening>, Failed> {
        Ok(kept(self.store.opening(id)))
    }
    fn openings(&self) -> Result<Vec<SealedOpening>, Failed> {
        Ok(kept(self.store.openings()))
    }
    fn take_back(&mut self, back: &TakeBack) -> Result<(), Failed> {
        kept(self.store.take_back(back));
        Ok(())
    }
    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Failed> {
        kept(self.store.put_blob(address, bytes));
        Ok(())
    }
    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Failed> {
        Ok(kept(self.store.blob(address)))
    }
    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Failed> {
        count(&mut self.locked, self.locks_from)?;
        kept(self.store.append_lock(entry));
        Ok(())
    }
    fn locks(&self) -> Result<Vec<SealedLock>, Failed> {
        Ok(kept(self.store.locks()))
    }

    fn lock(&self, id: Dot) -> Result<Option<SealedLock>, Failed> {
        Ok(kept(self.store.lock(id)))
    }
    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Failed> {
        kept(self.store.prune_locks(pruned, floor));
        Ok(())
    }
    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Failed> {
        Ok(kept(self.store.lock_floor()))
    }
    fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, Failed> {
        count_or(&mut self.recorded, self.people_from)?;
        Ok(kept(self.store.add_people_record(record)))
    }
    fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, Failed> {
        Ok(kept(self.store.add_key_slot(slot)))
    }
    fn drop_key_slots(&mut self, dropped: &[DroppedKeySlot]) -> Result<(), Failed> {
        kept(self.store.drop_key_slots(dropped));
        Ok(())
    }
    fn add_epoch_keys(&mut self, keys: SealedEpochKeys) -> Result<bool, Failed> {
        Ok(kept(self.store.add_epoch_keys(keys)))
    }

    fn forget_people(&mut self, forgotten: &ToForget) -> Result<(), Failed> {
        kept(self.store.forget_people(forgotten));
        Ok(())
    }

    fn drop_for_good(&mut self, dropped: &[DroppedForGood]) -> Result<(), Failed> {
        kept(self.store.drop_for_good(dropped));
        Ok(())
    }

    fn dropped(&self) -> Result<Vec<DroppedForGood>, Failed> {
        Ok(kept(self.store.dropped()))
    }

    fn set_cover(&mut self, cover: &CoverLine) -> Result<(), Failed> {
        kept(self.store.set_cover(cover));
        Ok(())
    }

    fn cover(&self) -> Result<Option<CoverLine>, Failed> {
        Ok(kept(self.store.cover()))
    }

    fn people(&self) -> Result<KeptPeople, Failed> {
        Ok(kept(self.store.people()))
    }
    fn use_session_of(&mut self, author: AuthorId) -> Result<(), Failed> {
        kept(self.store.use_session_of(author));
        Ok(())
    }
    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Failed> {
        count(&mut self.saved, self.saves_from)?;
        kept(self.store.save_session(sealed));
        Ok(())
    }
    fn session(&self) -> Result<Option<Vec<u8>>, Failed> {
        Ok(kept(self.store.session()))
    }
    fn clear_session(&mut self) -> Result<(), Failed> {
        kept(self.store.clear_session());
        Ok(())
    }
}
