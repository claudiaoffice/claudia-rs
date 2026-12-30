//! Crash recovery whose store fails (D3074, D3095): the document closes (D3093), every opening not recovered
//! stays on the list, and the next opening goes on from there, so that two crashes in a row, the second while
//! recovering, are both recovered.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use claudia_core::replication::{AuthorId, Dot, LockKind, OpeningId, VersionVector};
use claudia_core::storage::{
    BlobAddress, CoverLine, DroppedForGood, DroppedKeySlot, EpochKeysHash, KeptPeople, MemoryStore, SealedEpochKeys,
    SealedKeySlot, SealedLock, SealedOpening, SealedPeopleRecord, SealedStep, Store, TakeBack,
};
use claudia_server::host::{DocumentHost, HostNow, HostOutput, MadeHere, TextEdit};
use claudia_server::program::Settings;

use super::device::token;
use super::failing::{carl, character};
use crate::common::Scratch;
use crate::failing_store::{Failed, kept};

/// One store in memory that every opening of a test opens again, as a document's file is: what one opening wrote,
/// the next reads. Its lock entries fail while `fail_locks` is set.
#[derive(Debug, Clone, Default)]
struct SharedStore(Arc<Mutex<(MemoryStore, bool)>>);

impl SharedStore {
    fn inner(&self) -> MutexGuard<'_, (MemoryStore, bool)> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn fail_locks(&self, fail: bool) {
        self.inner().1 = fail;
    }
}

impl Store for SharedStore {
    type Error = Failed;

    fn append(&mut self, step: SealedStep) -> Result<(), Failed> {
        kept(self.inner().0.append(step));
        Ok(())
    }
    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Failed> {
        Ok(kept(self.inner().0.step(id)))
    }
    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Failed> {
        Ok(kept(self.inner().0.missing_from(version_vector)))
    }
    fn add_opening(&mut self, record: SealedOpening) -> Result<(), Failed> {
        kept(self.inner().0.add_opening(record));
        Ok(())
    }
    fn opening(&self, id: OpeningId) -> Result<Option<SealedOpening>, Failed> {
        Ok(kept(self.inner().0.opening(id)))
    }
    fn openings(&self) -> Result<Vec<SealedOpening>, Failed> {
        Ok(kept(self.inner().0.openings()))
    }
    fn take_back(&mut self, back: &TakeBack) -> Result<(), Failed> {
        kept(self.inner().0.take_back(back));
        Ok(())
    }
    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Failed> {
        kept(self.inner().0.put_blob(address, bytes));
        Ok(())
    }
    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Failed> {
        Ok(kept(self.inner().0.blob(address)))
    }
    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Failed> {
        let mut inner = self.inner();
        if inner.1 {
            return Err(Failed);
        }
        kept(inner.0.append_lock(entry));
        Ok(())
    }
    fn locks(&self) -> Result<Vec<SealedLock>, Failed> {
        Ok(kept(self.inner().0.locks()))
    }

    fn lock(&self, id: Dot) -> Result<Option<SealedLock>, Failed> {
        Ok(kept(self.inner().0.lock(id)))
    }
    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Failed> {
        kept(self.inner().0.prune_locks(pruned, floor));
        Ok(())
    }
    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Failed> {
        Ok(kept(self.inner().0.lock_floor()))
    }
    fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, Failed> {
        Ok(kept(self.inner().0.add_people_record(record)))
    }
    fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, Failed> {
        Ok(kept(self.inner().0.add_key_slot(slot)))
    }
    fn drop_key_slots(&mut self, dropped: &[DroppedKeySlot]) -> Result<(), Failed> {
        kept(self.inner().0.drop_key_slots(dropped));
        Ok(())
    }
    fn add_epoch_keys(&mut self, keys: SealedEpochKeys) -> Result<bool, Failed> {
        Ok(kept(self.inner().0.add_epoch_keys(keys)))
    }

    fn forget_epoch_keys(&mut self, forgotten: &[EpochKeysHash]) -> Result<(), Failed> {
        kept(self.inner().0.forget_epoch_keys(forgotten));
        Ok(())
    }

    fn drop_for_good(&mut self, dropped: &[DroppedForGood]) -> Result<(), Failed> {
        kept(self.inner().0.drop_for_good(dropped));
        Ok(())
    }

    fn dropped(&self) -> Result<Vec<DroppedForGood>, Failed> {
        Ok(kept(self.inner().0.dropped()))
    }

    fn set_cover(&mut self, cover: &CoverLine) -> Result<(), Failed> {
        kept(self.inner().0.set_cover(cover));
        Ok(())
    }

    fn cover(&self) -> Result<Option<CoverLine>, Failed> {
        Ok(kept(self.inner().0.cover()))
    }

    fn people(&self) -> Result<KeptPeople, Failed> {
        Ok(kept(self.inner().0.people()))
    }
    fn use_session_of(&mut self, author: AuthorId) -> Result<(), Failed> {
        kept(self.inner().0.use_session_of(author));
        Ok(())
    }
    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Failed> {
        kept(self.inner().0.save_session(sealed));
        Ok(())
    }
    fn session(&self) -> Result<Option<Vec<u8>>, Failed> {
        Ok(kept(self.inner().0.session()))
    }
    fn clear_session(&mut self) -> Result<(), Failed> {
        kept(self.inner().0.clear_session());
        Ok(())
    }
}

const NOW: HostNow = HostNow { wall_seconds: 0 };

/// Opens Ana's document host over `store` in the scratch folder: what recovering made, and the host.
fn open(scratch: &Scratch, store: &SharedStore) -> (DocumentHost<SharedStore>, HostOutput) {
    let folder = super::device::document_folder(scratch.path()).unwrap();
    let store = store.clone();
    crate::signed_in::open_host("Ana", folder, &Settings::default(), NOW, |_| Ok(store)).unwrap()
}

fn listed(scratch: &Scratch) -> Vec<OpeningId> {
    super::device::document_folder(scratch.path())
        .unwrap()
        .not_closed_cleanly()
}

/// Ana's device, killed in a lock session on Carl's "brown fox", after typing " red" after "brown": the number of
/// steps the document then holds.
fn killed_in_a_session(scratch: &Scratch, store: &SharedStore) -> usize {
    let (mut first, _) = open(scratch, store);
    let (carl, text) = carl();
    for step in carl.history().steps() {
        let _ = first.receive(None, &SealedStep::seal(step), NOW);
    }
    let window = first.attach(NOW).unwrap().0.window;
    let typed = TextEdit {
        after: Some(character(text, 4)),
        remove: None,
        text: " red".to_owned(),
    };
    assert!(first.replace_text(window, token(), typed, NOW).0.is_ok());
    drop(first);
    carl.history().steps().len()
}

/// Two crashes in a row, the second before recovery finished, are both recovered (D3095): Ana's device is killed in a
/// lock session; the next opening makes the session's result, but its release cannot be written, so the document
/// closes, not cleanly. The third opening recovers both: the result is not made again, the claim is released, and
/// both crashed openings come off the list.
#[test]
fn two_crashes_in_a_row_the_second_while_recovering_are_both_recovered() {
    let scratch = Scratch::new("recovery-twice");
    let store = SharedStore::default();
    let before = killed_in_a_session(&scratch, &store);

    store.fail_locks(true);
    let (second, recovered) = open(&scratch, &store);
    assert!(
        second.store_failed(),
        "the release could not be written, so the document closes"
    );
    assert_eq!(
        recovered,
        HostOutput::default(),
        "nothing is handed out from a recovery that failed"
    );
    let closed = second.close(NOW);
    assert!(closed.store_failed, "closing says the store failed");
    assert_eq!(
        listed(&scratch).len(),
        2,
        "the crashed opening and this one stay listed"
    );

    store.fail_locks(false);
    let (third, recovered) = open(&scratch, &store);
    assert!(!third.store_failed());
    let steps = store.inner().0.missing_from(&VersionVector::default());
    assert_eq!(kept(steps).len(), before + 1, "the result is made once");
    assert!(
        matches!(recovered.made.as_slice(), [MadeHere::Step(_), MadeHere::Lock(release)]
            if matches!(release.kind, LockKind::Release { .. })),
        "the result made before, then the claim's release: {recovered:?}"
    );
    assert_eq!(listed(&scratch).len(), 1, "only the running opening is listed");
    assert!(!third.close(NOW).store_failed, "it closes cleanly");
    assert_eq!(listed(&scratch), [], "and comes off the list");
}
