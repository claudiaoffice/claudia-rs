//! Cost guards that count work, not time (core.md, "Cost"): making or receiving a step costs the same however long
//! the history is, and opening reads each step once. They count what a replica asks of its store and of its rights
//! check, the work the Python kernel's guards caught growing with the history.

use std::cell::Cell;
use std::convert::Infallible;

use claudia_core::replication::{
    AllowAll, AuthorId, Dot, Key, OpeningId, Primitive, Primitives, Replica, Rights, Sequence, Step, Value,
    VersionVector,
};
use claudia_core::storage::{
    BlobAddress, CoverLine, DroppedForGood, DroppedKeySlot, EpochKeysHash, KeptPeople, MemoryStore, SealedEpochKeys,
    SealedKeySlot, SealedLock, SealedOpening, SealedPeopleRecord, SealedStep, Store, TakeBack,
};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
const AUTHOR: AuthorId = AuthorId(7);

/// What a replica asked of its store and its rights check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Work {
    appends: usize,
    reads: usize,
    steps_read: usize,
    checks: usize,
}

/// A store in memory that counts what it is asked.
#[derive(Debug, Default)]
struct Counting {
    inner: MemoryStore,
    appends: Cell<usize>,
    reads: Cell<usize>,
    steps_read: Cell<usize>,
}

impl Store for Counting {
    type Error = Infallible;

    fn append(&mut self, step: SealedStep) -> Result<(), Infallible> {
        self.appends.set(self.appends.get() + 1);
        self.inner.append(step)
    }

    fn step(&self, id: Dot) -> Result<Option<SealedStep>, Infallible> {
        self.reads.set(self.reads.get() + 1);
        self.inner.step(id)
    }

    fn missing_from(&self, version_vector: &VersionVector) -> Result<Vec<SealedStep>, Infallible> {
        self.reads.set(self.reads.get() + 1);
        let steps = self.inner.missing_from(version_vector)?;
        self.steps_read.set(self.steps_read.get() + steps.len());
        Ok(steps)
    }

    fn add_opening(&mut self, record: SealedOpening) -> Result<(), Infallible> {
        self.inner.add_opening(record)
    }

    fn opening(&self, id: OpeningId) -> Result<Option<SealedOpening>, Infallible> {
        self.inner.opening(id)
    }
    fn openings(&self) -> Result<Vec<SealedOpening>, Infallible> {
        self.inner.openings()
    }

    fn take_back(&mut self, back: &TakeBack) -> Result<(), Infallible> {
        self.inner.take_back(back)
    }

    fn put_blob(&mut self, address: BlobAddress, bytes: &[u8]) -> Result<(), Infallible> {
        self.inner.put_blob(address, bytes)
    }

    fn blob(&self, address: &BlobAddress) -> Result<Option<Vec<u8>>, Infallible> {
        self.reads.set(self.reads.get() + 1);
        self.inner.blob(address)
    }

    fn append_lock(&mut self, entry: SealedLock) -> Result<(), Infallible> {
        self.appends.set(self.appends.get() + 1);
        self.inner.append_lock(entry)
    }

    fn locks(&self) -> Result<Vec<SealedLock>, Infallible> {
        self.reads.set(self.reads.get() + 1);
        self.inner.locks()
    }

    fn lock(&self, id: Dot) -> Result<Option<SealedLock>, Infallible> {
        self.reads.set(self.reads.get() + 1);
        self.inner.lock(id)
    }

    fn prune_locks(&mut self, pruned: &[Dot], floor: &[u8]) -> Result<(), Infallible> {
        self.inner.prune_locks(pruned, floor)
    }

    fn lock_floor(&self) -> Result<Option<Vec<u8>>, Infallible> {
        self.reads.set(self.reads.get() + 1);
        self.inner.lock_floor()
    }

    fn add_people_record(&mut self, record: SealedPeopleRecord) -> Result<bool, Infallible> {
        self.inner.add_people_record(record)
    }

    fn add_key_slot(&mut self, slot: SealedKeySlot) -> Result<bool, Infallible> {
        self.inner.add_key_slot(slot)
    }

    fn drop_key_slots(&mut self, dropped: &[DroppedKeySlot]) -> Result<(), Infallible> {
        self.inner.drop_key_slots(dropped)
    }

    fn add_epoch_keys(&mut self, keys: SealedEpochKeys) -> Result<bool, Infallible> {
        self.inner.add_epoch_keys(keys)
    }

    fn forget_epoch_keys(&mut self, forgotten: &[EpochKeysHash]) -> Result<(), Infallible> {
        self.inner.forget_epoch_keys(forgotten)
    }

    fn drop_for_good(&mut self, dropped: &[DroppedForGood]) -> Result<(), Infallible> {
        self.inner.drop_for_good(dropped)
    }

    fn dropped(&self) -> Result<Vec<DroppedForGood>, Infallible> {
        self.inner.dropped()
    }

    fn set_cover(&mut self, cover: &CoverLine) -> Result<(), Infallible> {
        self.inner.set_cover(cover)
    }

    fn cover(&self) -> Result<Option<CoverLine>, Infallible> {
        self.inner.cover()
    }

    fn people(&self) -> Result<KeptPeople, Infallible> {
        self.inner.people()
    }

    fn use_session_of(&mut self, author: AuthorId) -> Result<(), Infallible> {
        self.inner.use_session_of(author)
    }

    fn save_session(&mut self, sealed: &[u8]) -> Result<(), Infallible> {
        self.inner.save_session(sealed)
    }

    fn session(&self) -> Result<Option<Vec<u8>>, Infallible> {
        self.inner.session()
    }

    fn clear_session(&mut self) -> Result<(), Infallible> {
        self.inner.clear_session()
    }
}

/// A rights check that allows everything and counts how often it is asked.
#[derive(Default)]
struct CountingRights(Cell<usize>);

impl Rights<Primitives> for CountingRights {
    fn allows(&self, _step: &Step<Primitives>) -> bool {
        self.0.set(self.0.get() + 1);
        true
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

/// The work counted so far, which is then counted from zero again.
fn work(replica: &Replica<Counting>, rights: &CountingRights) -> Work {
    let store = replica.store();
    Work {
        appends: store.appends.take(),
        reads: store.reads.take(),
        steps_read: store.steps_read.take(),
        checks: rights.0.take(),
    }
}

/// A step that types at the end of the text and sets a register: the kinds of work every edit does.
fn edit(replica: &Replica<Counting>) -> Primitives {
    let text = Key::of_document("text");
    let after = replica
        .content()
        .text(&text)
        .and_then(|words| words.id_at(words.len() - 1));
    let insert = Primitive::Insert {
        sequence: text,
        after,
        text: "ab".to_owned(),
    };
    let set = replica
        .content()
        .registers()
        .setting(Key::of_document("size"), Some(Value::Integer(12)));
    Primitives(vec![insert, set])
}

/// A replica on Ana's device that created the document and made `steps` steps of her own after the creating step, its
/// work counted from zero.
#[expect(
    clippy::unwrap_used,
    reason = "a helper of the tests: an empty store that does not open is the failure wanted"
)]
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn ana_with(steps: usize, rights: &CountingRights) -> Replica<Counting> {
    let mut ana = Replica::open(ANA, Counting::default(), rights).unwrap();
    ana.create(AUTHOR, 0, Primitives::default(), rights)
        .expect("an empty replica creates a document");
    for _ in 0..steps {
        let primitives = edit(&ana);
        ana.make(AUTHOR, 0, primitives, rights)
            .expect("nothing holds what it touches");
    }
    work(&ana, rights);
    ana
}

#[test]
fn making_a_step_asks_the_same_however_long_the_history() {
    let costs: Vec<Work> = [10, 100]
        .into_iter()
        .map(|steps| {
            let rights = CountingRights::default();
            let mut ana = ana_with(steps, &rights);
            let primitives = edit(&ana);
            ana.make(AUTHOR, 0, primitives, &rights)
                .expect("nothing holds what it touches");
            work(&ana, &rights)
        })
        .collect();
    let one_append_one_check = Work {
        appends: 1,
        checks: 1,
        ..Work::default()
    };
    assert_eq!(costs, [one_append_one_check; 2]);
}

#[test]
fn receiving_a_step_asks_the_same_however_long_the_history_and_a_duplicate_asks_nothing() {
    for steps in [10, 100] {
        let rights = CountingRights::default();
        let mut ana = ana_with(steps, &CountingRights::default());
        let mut ben = Replica::open(BEN, Counting::default(), &rights).unwrap();
        for step in ana.history().steps().to_vec() {
            let Ok(_) = ben.receive(step, &rights);
        }
        work(&ben, &rights);
        let primitives = edit(&ana);
        let step = ana
            .make(AUTHOR, 0, primitives, &AllowAll)
            .expect("nothing holds what it touches");
        let step = step.clone();
        let Ok(_) = ben.receive(step.clone(), &rights);
        assert_eq!(
            work(&ben, &rights),
            Work {
                appends: 1,
                checks: 1,
                ..Work::default()
            }
        );
        let Ok(_) = ben.receive(step, &rights);
        assert_eq!(work(&ben, &rights), Work::default());
        assert_eq!(ben.history().buffered(), 0);
    }
}

#[test]
fn opening_reads_the_store_once_to_keep_it_and_once_to_read_it_and_checks_each_step_once() {
    for steps in [10, 100] {
        let rights = CountingRights::default();
        let ana = ana_with(steps, &rights);
        let mut copy = Counting::default();
        for step in ana.store().inner.missing_from(&VersionVector::default()).unwrap() {
            let Ok(()) = copy.append(step);
        }
        copy.appends.take();
        let opened = Replica::open(ANA, copy, &rights).unwrap();
        assert_eq!(
            work(&opened, &rights),
            Work {
                // The steps, the floor of the lock stream and its entries, each read by the keeper, which a locked document
                // has alone, and again as the document is read; the creating step too.
                reads: 2 * 3,
                steps_read: 2 * (steps + 1),
                checks: steps + 1,
                ..Work::default()
            }
        );
        assert_eq!(
            opened.content().text(&Key::of_document("text")).map(Sequence::len),
            Some(2 * steps)
        );
    }
}
