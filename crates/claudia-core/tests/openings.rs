//! What a keeper takes and what it passes over, with nothing read (D3196, D3274): a record of the opening, its signature, and that each
//! names the one before it. Hash and signature are toys here; the real ones are the program's.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod sealed_toys;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, EndError, Key, MakeError, OpeningId, Primitive, Primitives, Received,
    RecoverError, Replica, SaveError, VersionVector,
};
use claudia_core::storage::{
    DroppedForGood, EntryHash, Gone, Keeper, MemoryStore, NotSealed, SEALED_SESSION_FORMAT, SESSION_FORMAT, SealedLock,
    SealedOpening, SealedStep, Store, UnsealError,
};
use proptest::prelude::*;
use sealed_toys::{Toy, ToySeals, hash, record, user_of};

const BEN: OpeningId = OpeningId::from_random(0xbe);
const CARLA: OpeningId = OpeningId::from_random(0xca);

/// What `opening` signs at `counter` after what has the hash `previous`: two dots for a step, one for a lock entry.
fn made(kind: u8, opening: OpeningId, counter: u64, previous: EntryHash, text: &str) -> (Dot, Vec<u8>, EntryHash) {
    let dots = if kind == 1 { 2 } else { 1 };
    let mut bytes = [&[dots], &previous[..], text.as_bytes()].concat();
    let signature = hash(&[&[kind], &opening.to_bytes(), &counter.to_be_bytes(), &bytes]);
    bytes.extend(signature);
    let hash = hash(&[&bytes]);
    (Dot { opening, counter }, bytes, hash)
}

fn first_hash(opening: OpeningId) -> EntryHash {
    hash(&[&opening.to_bytes()])
}

/// The steps of `opening` with `texts`, each after the one before.
fn steps(opening: OpeningId, texts: &[&str]) -> Vec<SealedStep> {
    let mut previous = first_hash(opening);
    let made = texts.iter().zip((1..).step_by(2)).map(|(text, counter)| {
        let (id, bytes, hash) = made(1, opening, counter, previous, text);
        previous = hash;
        SealedStep { id, bytes }
    });
    made.collect()
}

/// As [`steps`], lock entries.
fn locks(opening: OpeningId, texts: &[&str]) -> Vec<SealedLock> {
    let mut previous = first_hash(opening);
    let made = texts.iter().zip(1..).map(|(text, counter)| {
        let (id, bytes, hash) = made(2, opening, counter, previous, text);
        previous = hash;
        SealedLock { id, bytes }
    });
    made.collect()
}

fn keeper() -> Keeper<MemoryStore> {
    let (keeper, taken_back) = Keeper::open_checked(MemoryStore::default(), Arc::new(Toy)).unwrap();
    assert_eq!(taken_back, []);
    keeper
}

/// How many steps are kept once `sealed` came.
fn keep(keeper: &mut Keeper<MemoryStore>, sealed: &SealedStep) -> usize {
    let envelope = keeper.read_step(sealed).unwrap();
    keeper.keep_step(envelope, sealed.clone()).unwrap().len()
}

fn keep_lock(keeper: &mut Keeper<MemoryStore>, sealed: &SealedLock) -> usize {
    let envelope = keeper.read_lock(sealed).unwrap();
    keeper.keep_lock(envelope, sealed.clone()).unwrap().len()
}

#[test]
fn steps_and_lock_entries_are_kept_once_their_openings_record_is_here() {
    let mut keeper = keeper();
    let (steps, locks) = (steps(BEN, &["a", "b", "c"]), locks(BEN, &["claim", "release"]));
    assert_eq!(
        (keep(&mut keeper, &steps[0]), keep_lock(&mut keeper, &locks[0])),
        (0, 0)
    );
    assert_eq!(keeper.waiting() + keeper.locks_waiting(), 0, "passed over, not waiting");
    assert!(!keeper.knows_opening(BEN));
    assert!(keeper.keep_opening(record(BEN)).unwrap() && !keeper.keep_opening(record(BEN)).unwrap());
    assert!(keeper.knows_opening(BEN));
    // The second and third wait for the first.
    assert_eq!([2, 1, 0].map(|at| keep(&mut keeper, &steps[at])), [0, 0, 3]);
    assert_eq!([1, 0].map(|at| keep_lock(&mut keeper, &locks[at])), [0, 2]);
    assert_eq!((keeper.steps().last(BEN), keeper.locks().last(BEN)), (6, 2));
    assert_eq!(keep(&mut keeper, &steps[1]), 0, "here already");
    assert!(keeper.forked().is_empty());

    let (again, taken_back) = Keeper::open_checked(keeper.store().clone(), Arc::new(Toy)).unwrap();
    assert_eq!(taken_back, []);
    assert_eq!((again.steps(), again.locks()), (keeper.steps(), keeper.locks()));
    assert_eq!(again.last_step(), keeper.last_step());
}

#[test]
fn a_record_its_opening_did_not_sign_is_passed_over() {
    let mut keeper = keeper();
    let false_one = SealedOpening {
        id: BEN,
        bytes: record(CARLA).bytes,
    };
    assert!(!keeper.keep_opening(false_one).unwrap());
    assert_eq!(keeper.store().openings().unwrap(), []);
}

/// Must not break: E18.9. The key risk of a locked device: it keeps and passes on what its opening never made.
#[test]
fn must_not_break_what_the_opening_did_not_sign_is_passed_over_and_keeps_nothing_out() {
    let mut keeper = keeper();
    for opening in [BEN, CARLA] {
        keeper.keep_opening(record(opening)).unwrap();
    }
    let bens = steps(BEN, &["a", "b"]);
    let carlas = steps(CARLA, &["a", "b"]);
    let claim = &locks(BEN, &["claim"])[0];
    let mut changed = bens[0].clone();
    changed.bytes[40] ^= 1;
    let of = |bytes: &[u8]| SealedStep {
        id: bens[0].id,
        bytes: bytes.to_vec(),
    };
    for false_one in [changed, of(&carlas[0].bytes), of(&claim.bytes)] {
        assert_eq!(keep(&mut keeper, &false_one), 0);
        assert_eq!(keeper.waiting(), 0);
    }
    // Nor one that would wait: nobody fills the memory with it.
    let mut later = bens[1].clone();
    later.bytes[40] ^= 1;
    assert_eq!((keep(&mut keeper, &later), keeper.waiting()), (0, 0));
    assert_eq!((keep(&mut keeper, &bens[0]), keep(&mut keeper, &bens[1])), (1, 1));
}

/// An opening signed two different second steps. Each device keeps the one that came first, and goes on.
#[test]
fn of_two_steps_under_one_id_the_other_and_what_follows_it_are_passed_over() {
    let one = steps(BEN, &["a", "b", "c"]);
    let other = steps(BEN, &["a", "B", "C"]);
    let mut keeper = keeper();
    keeper.keep_opening(record(BEN)).unwrap();
    // The other third waits already, and must not keep the right one out.
    assert_eq!((keep(&mut keeper, &one[0]), keep(&mut keeper, &other[2])), (1, 0));
    assert_eq!((keep(&mut keeper, &one[2]), keeper.waiting()), (0, 2));
    assert!(keeper.is_waiting(one[2].id));
    assert_eq!(keep(&mut keeper, &one[1]), 2);
    assert!(keeper.kept_from(1).eq([one[1].id, one[2].id]));
    assert_eq!((keeper.waiting(), keeper.steps().last(BEN)), (0, 6));

    let mut keeper = self::keeper();
    keeper.keep_opening(record(BEN)).unwrap();
    assert_eq!((keep(&mut keeper, &one[0]), keep(&mut keeper, &one[1])), (1, 1));
    assert!(keeper.forked().is_empty());
    assert_eq!((keep(&mut keeper, &other[2]), keeper.waiting()), (0, 0));
    assert!(keeper.forked().contains(&BEN));
    assert_eq!(keep(&mut keeper, &one[2]), 1);
}

/// A store with what BEN and CARLA made, and `change` done to it.
fn store(change: impl Fn(&mut Vec<SealedStep>, &mut Vec<SealedLock>)) -> MemoryStore {
    let mut store = MemoryStore::default();
    for opening in [BEN, CARLA] {
        store.add_opening(record(opening)).unwrap();
        let mut steps = steps(opening, &["a", "b", "c"]);
        let mut locks = locks(opening, &["claim", "release"]);
        if opening == BEN {
            change(&mut steps, &mut locks);
        }
        for step in steps {
            store.append(step).unwrap();
        }
        for entry in locks {
            store.append_lock(entry).unwrap();
        }
    }
    store
}

/// Must not break: E18.9. The key risk of a changed file: it shows other words, or a device gets stuck with what no other takes.
#[test]
fn must_not_break_a_changed_step_and_all_after_it_are_taken_back_and_can_come_again() {
    let whole = steps(BEN, &["a", "b", "c"]);
    for (at, left) in [(0, 0), (1, 2), (2, 4)] {
        for byte in [0, 5, 33, 40] {
            let changed = store(|steps, _| {
                let place = byte % steps[at].bytes.len();
                steps[at].bytes[place] ^= 1;
            });
            let (mut keeper, taken_back) = Keeper::open_checked(changed, Arc::new(Toy)).unwrap();
            assert_eq!(keeper.steps().last(BEN), left, "step {at}, byte {byte}");
            assert_eq!((keeper.steps().last(CARLA), keeper.locks().last(BEN)), (6, 2));
            let [back] = &taken_back[..] else {
                panic!("one opening is taken back: {taken_back:?}");
            };
            assert_eq!(
                (back.what.opening, back.what.steps, back.what.locks),
                (BEN, Some(at), None)
            );
            keeper.take_back(&taken_back).unwrap();
            assert_eq!(
                whole[at..].iter().map(|step| keep(&mut keeper, step)).sum::<usize>(),
                3 - at
            );
            let (_, taken_back) = Keeper::open_checked(keeper.store().clone(), Arc::new(Toy)).unwrap();
            assert_eq!(taken_back, []);
        }
    }
}

/// Were only the last step's signature checked, a step before a gap that somebody changed would stay, and every other device refuse it.
#[test]
fn what_stands_before_a_gap_is_checked_by_its_signature_too() {
    let (keeper, taken_back) = Keeper::open_checked(
        store(|steps, _| {
            steps[1].bytes[40] ^= 1;
            steps.truncate(2);
        }),
        Arc::new(Toy),
    )
    .unwrap();
    assert_eq!((keeper.steps().last(BEN), taken_back[0].what.steps), (2, Some(1)));
}

#[test]
fn lock_entries_are_taken_back_by_themselves() {
    let (keeper, taken_back) = Keeper::open_checked(store(|_, locks| locks[1].bytes[40] ^= 1), Arc::new(Toy)).unwrap();
    assert_eq!((keeper.locks().last(BEN), keeper.steps().last(BEN)), (1, 6));
    assert_eq!((taken_back[0].what.steps, taken_back[0].what.locks), (None, Some(1)));
    let mut keeper = keeper;
    keeper.take_back(&taken_back).unwrap();
    assert_eq!(keeper.store().locks().unwrap().len(), 3);
    assert_eq!(keep_lock(&mut keeper, &locks(BEN, &["claim", "release"])[1]), 1);
}

#[test]
fn what_an_opening_without_a_record_made_is_taken_back() {
    let mut store = MemoryStore::default();
    for step in steps(BEN, &["a", "b"]) {
        store.append(step).unwrap();
    }
    let (keeper, taken_back) = Keeper::open_checked(store, Arc::new(Toy)).unwrap();
    assert_eq!((keeper.number_kept(), keeper.first_step()), (0, None));
    assert_eq!((taken_back[0].what.opening, taken_back[0].what.steps), (BEN, Some(0)));
}

/// An empty document, unlocked in `opening`, which knows who opened `known`.
fn unlocked(opening: OpeningId, known: &[OpeningId]) -> Replica {
    Replica::unlock_sealed(opening, keeper(), Some(ToySeals::new(opening, known)), &AllowAll).unwrap()
}

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: text.to_owned(),
    }])
}

/// What comes from another device.
#[derive(Debug, Clone)]
enum Came {
    Opening(SealedOpening),
    Step(SealedStep),
    Lock(SealedLock),
}

fn take_in(replica: &mut Replica, came: Came) {
    match came {
        Came::Opening(record) => drop(replica.keeper_mut().keep_opening(record).unwrap()),
        Came::Step(sealed) => drop(replica.receive_sealed(sealed, &AllowAll).unwrap()),
        Came::Lock(sealed) => drop(replica.receive_sealed_lock(sealed, &AllowAll).unwrap()),
    }
}

/// All that `store` has.
fn all_of(store: &MemoryStore) -> Vec<Came> {
    let openings = store.openings().unwrap().into_iter().map(Came::Opening);
    let steps = store
        .missing_from(&VersionVector::default())
        .unwrap()
        .into_iter()
        .map(Came::Step);
    let locks = store.locks().unwrap().into_iter().map(Came::Lock);
    openings.chain(steps).chain(locks).collect()
}

/// Ben and Carla type in turns, claim what they typed and let it go. Ben's document in the end.
fn bens_document(rounds: usize) -> Replica {
    let mut devices = [BEN, CARLA].map(|opening| unlocked(opening, &[BEN, CARLA]));
    devices[0].create(user_of(BEN), 0, typing("first"), &AllowAll).unwrap();
    for round in 0..rounds {
        let [ben, carla] = &mut devices;
        let (writer, other) = if round % 2 == 0 { (carla, ben) } else { (ben, carla) };
        for came in all_of(other.store()) {
            take_in(writer, came);
        }
        let user = user_of(writer.history().opening());
        let step = writer.make(user, 0, typing("ab"), &AllowAll).unwrap().id;
        let claim = writer
            .claim(user, 0, &Branch::Main, vec![DotRange::of(step)])
            .unwrap()
            .id;
        writer.release(user, 0, claim).unwrap();
    }
    let [mut ben, carla] = devices;
    for came in all_of(carla.store()) {
        take_in(&mut ben, came);
    }
    ben
}

#[test]
fn signing_in_to_read_leaves_nothing_and_the_record_goes_before_the_first_thing_made() {
    let mut ben = unlocked(BEN, &[BEN]);
    assert_eq!(ben.store().openings().unwrap(), []);
    ben.create(user_of(BEN), 0, typing("a"), &AllowAll).unwrap();
    assert_eq!(ben.store().openings().unwrap(), [record(BEN)]);
    let (keeper, taken_back) = Keeper::open_checked(ben.store().clone(), Arc::new(Toy)).unwrap();
    assert_eq!((keeper.number_kept(), taken_back), (1, vec![]));
}

/// Without the check of the user, Ben's changed claudia could say in a step that Ana wrote it.
#[test]
fn the_author_is_the_user_of_the_opening_whatever_the_step_says() {
    let mut ben = unlocked(BEN, &[BEN]);
    ben.create(AuthorId(0xa1), 0, typing("a"), &AllowAll).unwrap();
    let again = Replica::unlock_sealed(CARLA, ben.into_keeper(), Some(ToySeals::new(CARLA, &[BEN])), &AllowAll);
    assert_eq!(again.unwrap().history().steps()[0].author, user_of(BEN));
}

#[test]
fn what_cannot_be_sealed_is_not_made() {
    let failing = ToySeals {
        fails: true,
        ..Arc::into_inner(ToySeals::new(BEN, &[BEN])).unwrap()
    };
    let mut ben = Replica::unlock_sealed(BEN, keeper(), Some(Arc::new(failing)), &AllowAll).unwrap();
    let made = ben.create(user_of(BEN), 0, typing("a"), &AllowAll).map(|_| ());
    let error = made.unwrap_err();
    assert_eq!(error, MakeError::NotSealed(NotSealed));
    assert!(error.to_string().contains("it could not be sealed"));
    assert_eq!((ben.history().steps().len(), ben.keeper().number_kept()), (0, 0));
}

proptest! {
    /// Must not break: E18.9. The key risk of sealing: two devices with the same steps show other texts, as one got them, or the people
    /// records, in another order, or was locked meanwhile.
    #[test]
    fn must_not_break_a_document_reads_the_same_in_whatever_order_things_and_people_come(
        rounds in 0_usize..6,
        turned in any::<prop::sample::Index>(),
        order in prop::collection::vec(any::<prop::sample::Index>(), 40),
        learns_at in prop::collection::vec(0_usize..40, 2),
        locked_at in 0_usize..40,
    ) {
        let ben = bens_document(rounds);
        let mut coming = all_of(ben.store());
        let length = coming.len();
        coming.rotate_left(turned.index(length));
        // The records come first, as the protocol has it; the rest in any order.
        coming.sort_by_key(|came| !matches!(came, Came::Opening(_)));
        let records = if rounds == 0 { 1 } else { 2 };
        for (at, other) in order.iter().enumerate().take(length - records) {
            coming.swap(records + at, records + other.index(length - records));
        }
        let reader = OpeningId::from_random(0x9e);
        let seals = ToySeals::new(reader, &[]);
        let mut replica = Replica::unlock_sealed(reader, keeper(), Some(seals.clone()), &AllowAll).unwrap();
        let learns = |replica: &mut Replica, now: usize| {
            for (opening, &at) in [BEN, CARLA].into_iter().zip(&learns_at) {
                if at == now {
                    seals.users.lock().unwrap().insert(opening, user_of(opening));
                    replica.openings_judged(&[opening], &AllowAll).unwrap();
                }
            }
        };
        for (now, came) in coming.into_iter().enumerate() {
            take_in(&mut replica, came);
            learns(&mut replica, now);
            if now == locked_at {
                replica = Replica::unlock_sealed(reader, replica.into_keeper(), Some(seals.clone()), &AllowAll).unwrap();
            }
        }
        (length..40).for_each(|now| learns(&mut replica, now));
        prop_assert_eq!(replica.keeper().number_kept(), ben.keeper().number_kept());
        prop_assert_eq!(replica.content(), ben.content());
        prop_assert_eq!(replica.lock_entries(), ben.lock_entries());
        prop_assert_eq!(replica.history().buffered() + replica.locks_buffered(), 0);
        let again = Replica::unlock_sealed(reader, replica.into_keeper(), Some(ToySeals::new(reader, &[BEN, CARLA])), &AllowAll);
        let again = again.unwrap();
        prop_assert_eq!(again.content(), ben.content());
    }
}

/// The right record, from another device, takes its place, and what the opening made comes again.
#[test]
fn a_changed_record_is_taken_back_with_all_its_opening_made() {
    let mut changed = MemoryStore::default();
    changed
        .add_opening(SealedOpening {
            id: BEN,
            bytes: b"changed".to_vec(),
        })
        .unwrap();
    changed.add_opening(record(CARLA)).unwrap();
    let whole = steps(BEN, &["a"]);
    changed.append(whole[0].clone()).unwrap();
    let (mut keeper, taken_back) = Keeper::open_checked(changed, Arc::new(Toy)).unwrap();
    let [back] = &taken_back[..] else {
        panic!("one opening is taken back: {taken_back:?}");
    };
    assert_eq!(
        (back.what.opening, back.what.record, back.what.steps),
        (BEN, true, Some(0))
    );
    assert_eq!(keeper.openings().unwrap(), [record(CARLA)]);
    keeper.take_back(&taken_back).unwrap();
    assert!(keeper.keep_opening(record(BEN)).unwrap());
    assert_eq!(keep(&mut keeper, &whole[0]), 1);
    assert_eq!(keeper.openings().unwrap(), [record(CARLA), record(BEN)]);
    let store = keeper.store();
    assert_eq!(store.opening(BEN).unwrap(), Some(record(BEN)));
    assert_eq!(store.opening(OpeningId::from_random(1)).unwrap(), None);
}

/// Somebody who changes a file can change the numbers of its lines too, which no signature is needed for.
#[test]
fn must_not_break_a_changed_number_takes_back_by_place_and_all_comes_again() {
    let (whole, whole_locks) = (steps(BEN, &["a", "b", "c"]), locks(BEN, &["claim", "release"]));
    for number in [1, 3, 5, 7, 90] {
        for at in 0..3 {
            let changed = store(|steps, _| steps[at].id.counter = number);
            let (mut keeper, taken_back) = Keeper::open_checked(changed, Arc::new(Toy)).unwrap();
            if whole[at].id.counter == number {
                assert_eq!(taken_back, []);
                continue;
            }
            assert_eq!(
                (taken_back[0].what.steps, keeper.steps().last(BEN)),
                (Some(at), 2 * at as u64)
            );
            keeper.take_back(&taken_back).unwrap();
            assert_eq!(
                whole[at..].iter().map(|step| keep(&mut keeper, step)).sum::<usize>(),
                3 - at
            );
            let ids: Vec<Dot> = keeper
                .store()
                .missing_from(&VersionVector::default())
                .unwrap()
                .iter()
                .map(|step| step.id)
                .collect();
            assert_eq!(
                ids.iter().filter(|id| id.opening == BEN).count(),
                3,
                "{number} {at}: {ids:?}"
            );
            let (_, taken_back) = Keeper::open_checked(keeper.store().clone(), Arc::new(Toy)).unwrap();
            assert_eq!(taken_back, []);
        }
    }
    // The second lock entry says it is the first: the right first one stays.
    let changed = store(|_, locks| locks[1].id.counter = 1);
    let (mut keeper, taken_back) = Keeper::open_checked(changed, Arc::new(Toy)).unwrap();
    assert_eq!((taken_back[0].what.locks, keeper.locks().last(BEN)), (Some(1), 1));
    keeper.take_back(&taken_back).unwrap();
    assert_eq!(keep_lock(&mut keeper, &whole_locks[1]), 1);
    let bens = |entry: &&SealedLock| entry.id.opening == BEN;
    assert_eq!(keeper.store().locks().unwrap().iter().filter(bens).count(), 2);
}

/// What is read from a file that nothing was written to yet leaves out the same.
#[test]
fn what_is_read_as_not_here_is_not_read_before_the_file_says_so() {
    let ben = bens_document(3);
    let mut changed = MemoryStore::default();
    for record in ben.store().openings().unwrap() {
        changed.add_opening(record).unwrap();
    }
    let bens_steps = ben.store().missing_from(&VersionVector::default()).unwrap();
    let last = bens_steps.last().unwrap().clone();
    let twice = bens_steps.iter().cloned().chain([last]);
    for step in twice {
        changed.append(step).unwrap();
    }
    let (keeper, taken_back) = Keeper::open_checked(changed, Arc::new(Toy)).unwrap();
    assert_eq!(taken_back.len(), 1);
    let seals = ToySeals::new(OpeningId::from_random(0x9e), &[BEN, CARLA]);
    let read = Replica::to_read(&keeper, Some(&*seals), &AllowAll).unwrap();
    assert_eq!(read.content(), ben.content());
    assert_eq!(read.history().steps().len(), bens_steps.len());
}

/// Nor is it read once something else was dropped for good meanwhile.
#[test]
fn what_is_read_as_not_here_stays_so_when_another_opening_is_dropped() {
    let ben = bens_document(3);
    let whole = ben.store().missing_from(&VersionVector::default()).unwrap();
    let carlas: Vec<Dot> = whole
        .iter()
        .map(|step| step.id)
        .filter(|id| id.opening == CARLA)
        .collect();
    let mut lacks_her_first = MemoryStore::default();
    for record in ben.store().openings().unwrap() {
        lacks_her_first.add_opening(record).unwrap();
    }
    for step in whole.iter().filter(|step| step.id != carlas[0]) {
        lacks_her_first.append(step.clone()).unwrap();
    }
    let (mut keeper, _) = Keeper::open_checked(lacks_her_first, Arc::new(Toy)).unwrap();
    let nobodys = DroppedForGood::Opening(OpeningId::from_random(0xd0));
    keeper.drop_for_good(&[nobodys]).unwrap();
    let seals = ToySeals::new(OpeningId::from_random(0x9e), &[BEN, CARLA]);
    let read = Replica::to_read(&keeper, Some(&*seals), &AllowAll).unwrap();
    assert!(
        !read.history().is_undelivered(carlas[1]),
        "her second doesn't follow what is here"
    );
}

/// Each is up to 4 MiB: a device that sends many under one id must have each counted.
#[test]
fn each_of_several_steps_under_one_id_is_known_to_wait() {
    let one = &steps(BEN, &["a", "b"])[1];
    let other = &steps(BEN, &["A", "B"])[1];
    let mut keeper = keeper();
    keeper.keep_opening(record(BEN)).unwrap();
    let envelopes = [one, other].map(|step| keeper.read_step(step).unwrap());
    assert_eq!(keep(&mut keeper, one), 0);
    assert_eq!(envelopes.map(|envelope| keeper.waits(&envelope)), [true, false]);
    assert_eq!((keep(&mut keeper, other), keeper.waiting()), (0, 2));
    assert_eq!(envelopes.map(|envelope| keeper.waits(&envelope)), [true, true]);
    assert_eq!(
        (keeper.drop_waiting(&[(one.id, envelopes[0].hash)]), keeper.waiting()),
        (1, 1)
    );
}

#[test]
fn it_is_known_which_of_two_under_one_id_was_kept() {
    let one = &steps(BEN, &["a"])[0];
    let mut keeper = keeper();
    keeper.keep_opening(record(BEN)).unwrap();
    let other = &steps(BEN, &["A"])[0];
    let envelopes = [one, other].map(|step| keeper.read_step(step).unwrap());
    assert_eq!(keep(&mut keeper, one), 1);
    assert_eq!(envelopes.map(|envelope| keeper.just_kept(&envelope)), [true, false]);
    assert_eq!(keep(&mut keeper, other), 0);
    assert_eq!(envelopes.map(|envelope| keeper.just_kept(&envelope)), [false, false]);
}

#[test]
fn each_of_several_lock_entries_under_one_id_is_known_to_wait() {
    let one = &locks(BEN, &["claim", "release"])[1];
    let other = &locks(BEN, &["claim", "another"])[1];
    let mut keeper = keeper();
    keeper.keep_opening(record(BEN)).unwrap();
    let envelopes = [one, other].map(|entry| keeper.read_lock(entry).unwrap());
    assert_eq!(keep_lock(&mut keeper, one), 0);
    assert_eq!(envelopes.map(|envelope| keeper.lock_waits(&envelope)), [true, false]);
}

/// Were it still left out once it came again, Ana would not see it until she opens the document anew.
#[test]
fn what_came_again_after_it_was_taken_back_is_read_at_once() {
    let ben = bens_document(3);
    let whole = ben.store().missing_from(&VersionVector::default()).unwrap();
    let mut changed = MemoryStore::default();
    for record in ben.store().openings().unwrap() {
        changed.add_opening(record).unwrap();
    }
    for step in &whole[..whole.len() - 1] {
        changed.append(step.clone()).unwrap();
    }
    let mut last = whole.last().unwrap().clone();
    let right = last.clone();
    last.bytes[40] ^= 1;
    changed.append(last).unwrap();
    let (mut keeper, taken_back) = Keeper::open_checked(changed, Arc::new(Toy)).unwrap();
    keeper.take_back(&taken_back).unwrap();
    assert_eq!(keep(&mut keeper, &right), 1);
    let seals = ToySeals::new(OpeningId::from_random(0x9e), &[BEN, CARLA]);
    let read = Replica::to_read(&keeper, Some(&*seals), &AllowAll).unwrap();
    assert_eq!(read.content(), ben.content());
}

/// Other devices are asked for what is missing, and not for what no step can bring: who somebody is.
#[test]
fn only_what_lacks_a_step_or_lock_entry_is_worth_asking_for() {
    let mut ben = unlocked(BEN, &[BEN]);
    let creating = ben.create(user_of(BEN), 0, typing("a"), &AllowAll).unwrap().id;
    let mut carla = unlocked(CARLA, &[BEN, CARLA]);
    for came in all_of(ben.store()) {
        take_in(&mut carla, came);
    }
    let typed = carla.make(user_of(CARLA), 0, typing("b"), &AllowAll).unwrap().id;
    carla
        .claim(user_of(CARLA), 0, &Branch::Main, vec![DotRange::of(typed)])
        .unwrap();
    let creating = ben.store().step(creating).unwrap().unwrap();
    let typed = carla.store().step(typed).unwrap().unwrap();
    let claim = carla.store().locks().unwrap().remove(0);
    let coming = [
        Came::Opening(record(BEN)),
        Came::Opening(record(CARLA)),
        Came::Step(typed),
        Came::Lock(claim),
    ];

    let reader = OpeningId::from_random(0x9e);
    let mut knows_carla = unlocked(reader, &[BEN, CARLA]);
    let mut knows_only_ben = unlocked(reader, &[BEN]);
    for came in coming {
        take_in(&mut knows_carla, came.clone());
        take_in(&mut knows_only_ben, came);
    }
    assert_eq!((knows_carla.lacking(), knows_only_ben.lacking()), (2, 0));
    assert!(knows_carla.can_deliver_sealed(&creating));
    take_in(&mut knows_carla, Came::Step(creating));
    assert_eq!(knows_carla.lacking(), 0);
}

#[test]
fn whether_a_step_can_be_delivered_at_once_is_known_before_it_is_taken_in() {
    let ben = bens_document(1);
    let steps = ben.store().missing_from(&VersionVector::default()).unwrap();
    let mut reader = unlocked(OpeningId::from_random(0x9e), &[BEN, CARLA]);
    for record in ben.store().openings().unwrap() {
        take_in(&mut reader, Came::Opening(record));
    }
    let can = |reader: &Replica| [0, 1].map(|at| reader.can_deliver_sealed(&steps[at]));
    assert_eq!(can(&reader), [true, false]);
    take_in(&mut reader, Came::Step(steps[0].clone()));
    assert!(can(&reader)[1]);
}

/// Kept unread, it would take the id of the next step made here.
#[test]
fn a_step_of_this_opening_that_cannot_be_read_is_passed_over() {
    let ben = bens_document(0);
    let step = ben.store().missing_from(&VersionVector::default()).unwrap().remove(0);
    // As its own opening is not known to it, it can't read the step.
    let mut again = unlocked(BEN, &[]);
    take_in(&mut again, Came::Opening(record(BEN)));
    assert_eq!(
        again.receive_sealed(step.clone(), &AllowAll).unwrap(),
        Received::default()
    );
    assert_eq!(again.keeper().number_kept(), 0);
    let mut carla = unlocked(CARLA, &[]);
    take_in(&mut carla, Came::Opening(record(BEN)));
    assert_eq!(carla.receive_sealed(step.clone(), &AllowAll).unwrap().kept, [step.id]);
}

/// Whoever counts what waits has to know that it is gone.
#[test]
fn what_waited_and_does_not_follow_what_came_is_said_to_be_dropped() {
    let (one, other) = (steps(BEN, &["a", "b"]), steps(BEN, &["A", "B"]));
    let mut keeper = keeper();
    keeper.keep_opening(record(BEN)).unwrap();
    assert_eq!(keep(&mut keeper, &other[1]), 0);
    assert_eq!((keep(&mut keeper, &one[0]), keeper.waiting()), (1, 0));
    assert_eq!(keeper.just_dropped(), [other[1].id]);
    assert_eq!(keep(&mut keeper, &one[1]), 1);
    assert_eq!(keeper.just_dropped(), []);
}

/// Were it said to have ended, the claim would keep others out of the stretch, and nobody would let it go.
#[test]
fn a_session_whose_release_cannot_be_sealed_is_not_ended_and_recovering_says_so_too() {
    let seals = ToySeals::new(BEN, &[BEN]);
    let mut ben = Replica::unlock_sealed(BEN, keeper(), Some(seals.clone()), &AllowAll).unwrap();
    ben.create(user_of(BEN), 0, typing("hello"), &AllowAll).unwrap();
    let body = Key::of_document("body");
    let mut session = ben
        .begin_session(user_of(BEN), 0, &Branch::Main, body, 1..4, 3)
        .unwrap();
    session.type_text("!", 1);
    seals.fails_locks.store(true, Ordering::Relaxed);
    let ended = ben.end_session(&mut session, 2, &AllowAll);
    assert_eq!(ended, Err(EndError::NotSealed(NotSealed)));
    assert!(ben.store().session().unwrap().is_some(), "still saved");
    seals.fails_locks.store(false, Ordering::Relaxed);
    ben.end_session(&mut session, 2, &AllowAll).unwrap();
    assert_eq!(ben.unreleased_claims(), []);

    let step = ben.history().creating_step().unwrap();
    ben.claim(user_of(BEN), 0, &Branch::Main, vec![DotRange::of(step)])
        .unwrap();
    seals.fails_locks.store(true, Ordering::Relaxed);
    let recovered = ben.recover(&[BEN], 3, &AllowAll).map(|_| ());
    assert_eq!(recovered, Err(RecoverError::NotSealed(NotSealed)));
    seals.fails_locks.store(false, Ordering::Relaxed);
    ben.recover(&[BEN], 3, &AllowAll).unwrap();
    assert_eq!(ben.unreleased_claims(), []);
}

/// Must not break: E18.9. The key risk of a lost laptop: what somebody was typing as claudia was killed is on the disk, and whoever has the disk reads it.
#[test]
fn must_not_break_unfinished_typing_is_kept_sealed_for_its_user_alone() {
    let mut ana = Replica::unlock_sealed(BEN, keeper(), Some(ToySeals::new(BEN, &[BEN])), &AllowAll).unwrap();
    let body = Key::of_document("body");
    let text = Primitives(vec![Primitive::Insert {
        sequence: body.clone(),
        after: None,
        text: "\u{b6}marsh".to_owned(),
    }]);
    let user = user_of(BEN);
    ana.create(user, 0, text, &AllowAll).unwrap();
    let mut session = ana
        .begin_session(user, 0, &Branch::Main, body.clone(), 1..6, 5)
        .unwrap();
    session.type_text("land", 1);
    ana.save_session(&session).unwrap();
    let claim = session.claim();
    assert!(claim.is_some());
    assert_eq!(ana.claim_of_saved_session(), claim);
    let saved = ana.store().session().unwrap().unwrap();
    assert_eq!(saved[0], SEALED_SESSION_FORMAT);
    assert!(!saved.windows(4).any(|bytes| bytes == b"land"));

    // It opens for her in her next opening, and for nobody else.
    let open = |opening: OpeningId, known: OpeningId| {
        let store = ana.store().clone();
        let keeper = Keeper::open_checked(store, Arc::new(Toy)).unwrap().0;
        let seals = ToySeals::new(opening, &[BEN, known]);
        Replica::unlock_sealed(opening, keeper, Some(seals), &AllowAll).unwrap()
    };
    let mut other = open(CARLA, CARLA);
    assert_eq!(other.claim_of_saved_session(), None);
    assert_eq!(
        other.recover(&[], 2, &AllowAll),
        Err(RecoverError::Unseal(UnsealError::Malformed))
    );
    let again = OpeningId::from_random(0x1be);
    assert_eq!(user_of(again), user, "hers too");
    let mut again = open(again, again);
    assert!(again.recover(&[BEN], 2, &AllowAll).unwrap().step.is_some());
    assert_eq!(again.main().content().text(&body).unwrap().text(), "\u{b6}marshland");

    // One that an older claudia left in the clear is told apart.
    let mut ana = open(BEN, BEN);
    ana.recover(&[], 3, &AllowAll).unwrap();
    let mut store = ana.store().clone();
    store.use_session_of(user).unwrap();
    store.save_session(&[SESSION_FORMAT, 0]).unwrap();
    let keeper = Keeper::open_checked(store, Arc::new(Toy)).unwrap().0;
    let mut ana = Replica::unlock_sealed(BEN, keeper, Some(ToySeals::new(BEN, &[BEN])), &AllowAll).unwrap();
    assert_eq!(
        ana.recover(&[], 4, &AllowAll),
        Err(RecoverError::Unseal(UnsealError::OlderFormat { found: SESSION_FORMAT }))
    );
}

/// Without random numbers nothing is saved in the clear instead.
#[test]
fn a_session_that_cannot_be_sealed_is_not_saved() {
    let mut made = Replica::unlock_sealed(BEN, keeper(), Some(ToySeals::new(BEN, &[BEN])), &AllowAll).unwrap();
    let text = Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: "\u{b6}marsh".to_owned(),
    }]);
    made.create(user_of(BEN), 0, text, &AllowAll).unwrap();
    let session = made
        .begin_session(user_of(BEN), 0, &Branch::Main, Key::of_document("body"), 1..6, 5)
        .unwrap();
    let mut store = made.store().clone();
    store.clear_session().unwrap();
    let mut seals = Arc::into_inner(ToySeals::new(CARLA, &[BEN, CARLA])).unwrap();
    seals.fails = true;
    let keeper = Keeper::open_checked(store, Arc::new(Toy)).unwrap().0;
    let mut fails = Replica::unlock_sealed(CARLA, keeper, Some(Arc::new(seals)), &AllowAll).unwrap();
    assert_eq!(fails.save_session(&session), Err(SaveError::NotSealed(NotSealed)));
    assert_eq!(fails.store().session(), Ok(None));
}

/// Must not break: E18.9. The key risk of dropping for good: an opening that is nobody's comes back from the next device, or what others wrote goes with it.
#[test]
fn must_not_break_an_opening_dropped_for_good_is_gone_and_never_kept_again() {
    let mut keeper = keeper();
    let (bens, carlas) = (steps(BEN, &["a", "b"]), steps(CARLA, &["c", "d", "e"]));
    let claims = locks(CARLA, &["claim", "release", "again"]);
    for id in [BEN, CARLA] {
        assert!(keeper.keep_opening(record(id)).unwrap());
    }
    for step in [&carlas[0], &bens[0], &bens[1], &carlas[2]] {
        keep(&mut keeper, step);
    }
    keep_lock(&mut keeper, &claims[0]);
    keep_lock(&mut keeper, &claims[2]);
    let gone = keeper.drop_for_good(&[DroppedForGood::Opening(CARLA)]).unwrap();
    let expected = Gone {
        steps: vec![(0, carlas[0].id)],
        waiting: vec![carlas[2].id],
        waiting_locks: vec![claims[2].id],
    };
    assert_eq!(gone, expected);
    let check = |keeper: &mut Keeper<MemoryStore>| {
        assert!(keeper.is_dropped(CARLA) && !keeper.is_dropped(BEN));
        assert_eq!((keeper.number_kept(), keeper.first_step()), (2, Some(bens[0].id)));
        assert_eq!((keeper.steps().last(CARLA), keeper.locks().last(CARLA)), (0, 0));
        assert_eq!(keeper.steps().last(BEN), 4);
        assert_eq!((keeper.waiting(), keeper.locks_waiting()), (0, 0));
        assert!(!keeper.keep_opening(record(CARLA)).unwrap());
        assert_eq!((keep(keeper, &carlas[0]), keep_lock(keeper, &claims[0])), (0, 0));
        let records = keeper.openings().unwrap();
        assert_eq!(records, [record(BEN)]);
    };
    check(&mut keeper);
    let (mut again, taken_back) = Keeper::open_checked(keeper.store().clone(), Arc::new(Toy)).unwrap();
    assert_eq!(taken_back, []);
    check(&mut again);
}

/// Were it still counted, claudia would ask the others again and again for what nobody of the document can bring.
#[test]
fn of_an_opening_dropped_for_good_nothing_waits_any_more_and_what_others_made_still_does() {
    const DORA: OpeningId = OpeningId::from_random(0xd0);
    let mut ben = unlocked(BEN, &[BEN]);
    let creating = ben.create(user_of(BEN), 0, typing("a"), &AllowAll).unwrap().id;
    let creating = ben.store().step(creating).unwrap().unwrap();
    let mut reader = unlocked(OpeningId::from_random(0x9e), &[BEN, CARLA, DORA]);
    take_in(&mut reader, Came::Opening(record(BEN)));
    // Each follows Ben's first step, which is not here.
    let [carlas, doras] = [CARLA, DORA].map(|opening| {
        let mut writer = unlocked(opening, &[BEN, opening]);
        for came in all_of(ben.store()) {
            take_in(&mut writer, came);
        }
        let typed = writer.make(user_of(opening), 0, typing("b"), &AllowAll).unwrap().id;
        let holds = vec![DotRange::of(typed)];
        let claim = writer.claim(user_of(opening), 0, &Branch::Main, holds).unwrap().id;
        take_in(&mut reader, Came::Opening(record(opening)));
        take_in(&mut reader, Came::Step(writer.store().step(typed).unwrap().unwrap()));
        take_in(&mut reader, Came::Lock(writer.store().lock(claim).unwrap().unwrap()));
        (typed, claim)
    });
    assert_eq!(reader.lacking(), 4);

    let gone = reader.drop_for_good(&[DroppedForGood::Opening(CARLA)]).unwrap();
    assert_eq!(gone.steps, [(0, carlas.0)]);
    let undelivered = |reader: &Replica| {
        let steps = [carlas.0, doras.0].map(|step| reader.history().is_undelivered(step));
        (steps, reader.undelivered_locks().collect::<Vec<_>>(), reader.lacking())
    };
    assert_eq!(undelivered(&reader), ([false, true], vec![doras.1], 2));

    take_in(&mut reader, Came::Step(creating.clone()));
    assert_eq!(undelivered(&reader), ([false, false], vec![], 0));
    let delivered: Vec<Dot> = reader.history().steps().iter().map(|step| step.id).collect();
    assert_eq!(delivered, [creating.id, doras.0]);
}
