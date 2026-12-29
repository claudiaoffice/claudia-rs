//! What a keeper takes and what it passes over, with nothing read (D3196, D3274): a record of the opening, its signature, and that each
//! names the one before it. Hash and signature are toys here; the real ones are the program's.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use claudia_core::replication::{Dot, OpeningId};
use claudia_core::storage::{
    Checks, EntryHash, Envelope, Keeper, MemoryStore, OpeningMark, SealedLock, SealedOpening, SealedStep, Store,
    UnsealError,
};

fn hash(parts: &[&[u8]]) -> EntryHash {
    let mut hasher = DefaultHasher::new();
    parts.hash(&mut hasher);
    let mut hash = [0; 32];
    hash[..8].copy_from_slice(&hasher.finish().to_be_bytes());
    hash
}

/// A step or lock entry is its number of dots, the hash before it, its text and its signature. The key that signs is the opening's name.
#[derive(Debug)]
struct Toy;

fn parts(bytes: &[u8]) -> Option<(u8, EntryHash, &[u8], &[u8; 32])> {
    let (signed, signature) = bytes.split_last_chunk::<32>()?;
    let (&dots, rest) = signed.split_first()?;
    let (&previous, text) = rest.split_first_chunk::<32>()?;
    Some((dots, previous, text, signature))
}

fn envelope(id: Dot, bytes: &[u8]) -> Result<Envelope, UnsealError> {
    let (dots, previous, ..) = parts(bytes).ok_or(UnsealError::Malformed)?;
    let last = Dot {
        counter: id.counter + u64::from(dots) - 1,
        ..id
    };
    Ok(Envelope {
        id,
        last,
        previous,
        hash: hash(&[bytes]),
    })
}

fn is_signed(kind: u8, id: Dot, bytes: &[u8], key: &[u8]) -> bool {
    bytes
        .split_last_chunk::<32>()
        .is_some_and(|(signed, signature)| *signature == hash(&[&[kind], key, &id.counter.to_be_bytes(), signed]))
}

impl Checks for Toy {
    fn opening(&self, record: &SealedOpening) -> Option<OpeningMark> {
        (record.bytes == record.id.to_bytes()).then(|| OpeningMark {
            key: record.bytes.clone(),
            hash: hash(&[&record.bytes]),
        })
    }

    fn step(&self, sealed: &SealedStep) -> Result<Envelope, UnsealError> {
        envelope(sealed.id, &sealed.bytes)
    }

    fn lock(&self, sealed: &SealedLock) -> Result<Envelope, UnsealError> {
        envelope(sealed.id, &sealed.bytes)
    }

    fn is_step_signed(&self, sealed: &SealedStep, mark: &OpeningMark) -> bool {
        is_signed(1, sealed.id, &sealed.bytes, &mark.key)
    }

    fn is_lock_signed(&self, sealed: &SealedLock, mark: &OpeningMark) -> bool {
        is_signed(2, sealed.id, &sealed.bytes, &mark.key)
    }
}

const BEN: OpeningId = OpeningId::from_random(0xbe);
const CARLA: OpeningId = OpeningId::from_random(0xca);

fn record(id: OpeningId) -> SealedOpening {
    SealedOpening {
        id,
        bytes: id.to_bytes().to_vec(),
    }
}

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
            assert_eq!((back.opening, back.step, back.lock), (BEN, Some(left + 1), None));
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
    assert_eq!((keeper.steps().last(BEN), taken_back[0].step), (2, Some(3)));
}

#[test]
fn lock_entries_are_taken_back_by_themselves() {
    let (keeper, taken_back) = Keeper::open_checked(store(|_, locks| locks[1].bytes[40] ^= 1), Arc::new(Toy)).unwrap();
    assert_eq!((keeper.locks().last(BEN), keeper.steps().last(BEN)), (1, 6));
    assert_eq!((taken_back[0].step, taken_back[0].lock), (None, Some(2)));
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
    assert_eq!((taken_back[0].opening, taken_back[0].step), (BEN, Some(1)));
}
