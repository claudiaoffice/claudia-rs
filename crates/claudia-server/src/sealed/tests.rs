//! What is sealed opens for whom it is, as what it is and where it belongs, and for nothing else.

use std::collections::{BTreeMap, BTreeSet};

use claudia_core::replication::{AuthorId, DotRange, Key, LockEntry, LockKind, OpeningId, Primitive, Primitives, Step};
use claudia_core::storage::PeopleRecordId;
use claudia_encrypt::{DeviceId, EpochKeys, OpeningKey, SigningKeyPair, sha256};
use proptest::prelude::*;

use super::*;

mod document;
mod people;
mod seals;
mod vectors;

const EPOCH: PeopleRecordId = PeopleRecordId([7; 32]);
const BEN: AuthorId = AuthorId(0xbe);

fn thesis() -> DocumentBytes {
    DocumentBytes::of(Dot {
        opening: OpeningId::from_random(1),
        counter: 1,
    })
}

fn budget() -> DocumentBytes {
    DocumentBytes::of(Dot {
        opening: OpeningId::from_random(2),
        counter: 1,
    })
}

/// An opening of Ben's in "Thesis", and the keys of the epoch.
struct Bens {
    opening: OpeningKey,
    keys: EpochKeys,
}

impl Bens {
    fn new() -> Self {
        Self {
            opening: OpeningKey::draw().unwrap(),
            keys: EpochKeys::draw().unwrap(),
        }
    }

    fn place(&self) -> Place {
        Place {
            document: thesis(),
            opening: self.opening.id(),
        }
    }

    fn dot(&self, counter: u64) -> Dot {
        Dot {
            opening: OpeningId::from_bytes(self.opening.id()),
            counter,
        }
    }

    fn step(&self, counter: u64, text: &str) -> Step<Primitives> {
        let first = Dot {
            opening: OpeningId::from_random(1),
            counter: 1,
        };
        Step {
            id: self.dot(counter),
            author: BEN,
            time: 1000 + counter,
            parents: vec![first],
            branch: first,
            undoes: None,
            lamport: counter + 1,
            payload: Primitives(vec![Primitive::Insert {
                sequence: Key::of_document("body"),
                after: None,
                text: text.to_owned(),
            }]),
        }
    }

    fn sealed(&self, step: &Step<Primitives>, previous: [u8; 32]) -> Vec<u8> {
        let sealed = seal_step(step, None, &self.place(), (None, &self.keys), previous, &self.opening);
        sealed.unwrap().unwrap()
    }

    fn claim(&self) -> LockEntry {
        LockEntry {
            id: self.dot(1),
            author: BEN,
            time: 5,
            parents: vec![self.dot(1)],
            lamport: 9,
            kind: LockKind::Claim {
                holds: vec![DotRange::of(self.dot(1))],
            },
        }
    }

    fn sealed_claim(&self) -> Vec<u8> {
        let sealed = seal_lock(
            &self.claim(),
            None,
            &self.place(),
            (None, &self.keys),
            [0; 32],
            &self.opening,
        );
        sealed.unwrap().unwrap()
    }
}

fn hash_of_step(bytes: &[u8]) -> [u8; 32] {
    hash_of(Stream::Steps, bytes).unwrap()
}

/// Must not break: E18.9. The key risk of a signed step: words count as Ben's that he didn't write there.
#[test]
fn must_not_break_a_step_counts_only_as_its_opening_made_it_and_where_it_belongs() {
    let bens = Bens::new();
    let step = bens.step(4, "Hello Ana");
    let knew: BTreeSet<_> = [PeopleRecordId([3; 32])].into();
    let place = bens.place();
    let key = bens.opening.public();
    let sealed = seal_step(
        &step,
        Some(knew.clone()),
        &place,
        (Some(EPOCH), &bens.keys),
        [5; 32],
        &bens.opening,
    );
    let sealed = sealed.unwrap().unwrap();
    let entry = Entry {
        counter: 4,
        dots: 9,
        epoch: Some(EPOCH),
        previous: [5; 32],
    };
    assert_eq!(check_entry(Stream::Steps, &sealed, &place, &key), Some(entry));
    assert_eq!(read_entry(Stream::Steps, &sealed), Some(entry));
    let opened = open_step(&sealed, &place, &bens.keys, BEN).unwrap();
    assert_eq!(opened, OpenedStep { step, knew: Some(knew) });

    let elsewhere = Place {
        document: budget(),
        ..place
    };
    let another = Bens::new();
    for (place, key) in [
        (elsewhere, key),
        (another.place(), key),
        (place, another.opening.public()),
    ] {
        assert_eq!(check_entry(Stream::Steps, &sealed, &place, &key), None);
    }
    assert_eq!(open_step(&sealed, &elsewhere, &bens.keys, BEN), None);
    assert_eq!(open_step(&sealed, &another.place(), &bens.keys, BEN), None);
    assert_eq!(open_step(&sealed, &place, &another.keys, BEN), None);
    assert_eq!(open_step(&sealed, &place, &bens.keys.for_viewer(), BEN), None);
    assert_eq!(check_entry(Stream::Locks, &sealed, &place, &key), None);
}

#[test]
fn a_claim_and_its_release_open_as_they_were_made_and_never_as_a_step() {
    let bens = Bens::new();
    let (place, key) = (bens.place(), bens.opening.public());
    let release = LockEntry {
        id: bens.dot(2),
        kind: LockKind::Release { claim: bens.dot(1) },
        ..bens.claim()
    };
    let claim = bens.sealed_claim();
    let sealed = seal_lock(
        &release,
        None,
        &place,
        (Some(EPOCH), &bens.keys),
        hash_of(Stream::Locks, &claim).unwrap(),
        &bens.opening,
    );
    let sealed = sealed.unwrap().unwrap();
    let entry = check_entry(Stream::Locks, &sealed, &place, &key).unwrap();
    assert_eq!((entry.counter, entry.dots, entry.epoch), (2, 1, Some(EPOCH)));
    assert_eq!(Some(entry.previous), hash_of(Stream::Locks, &claim));
    let open = |bytes: &[u8]| open_lock(bytes, &place, &bens.keys, BEN).map(|opened| opened.entry);
    assert_eq!((open(&claim), open(&sealed)), (Some(bens.claim()), Some(release)));
    assert_eq!(check_entry(Stream::Steps, &sealed, &place, &key), None);
    assert_eq!(open_step(&sealed, &place, &bens.keys, BEN), None);
}

/// The hash of an entry is of its signature too: nobody can put another in its place, not even one that counts.
#[test]
fn the_next_entry_tells_every_change_in_the_one_before() {
    let bens = Bens::new();
    let step = bens.step(1, "a");
    let first = bens.sealed(&step, [0; 32]);
    let next = bens.sealed(&bens.step(2, "b"), hash_of_step(&first));
    let previous = read_entry(Stream::Steps, &next).unwrap().previous;
    assert_eq!(previous, hash_of_step(&first));
    for at in 0..first.len() {
        let mut changed = first.clone();
        changed[at] ^= 1;
        assert_ne!(Some(previous), hash_of(Stream::Steps, &changed), "changed at {at}");
    }
    assert_ne!(previous, hash_of_step(&bens.sealed(&step, [0; 32])), "sealed once more");
}

/// What its author's changed claudia says of it is not believed.
#[test]
fn a_step_that_takes_other_dots_than_it_says_is_none() {
    let bens = Bens::new();
    let mut entry = Entry {
        counter: 1,
        dots: 2,
        epoch: None,
        previous: [0; 32],
    };
    let step = bens.step(1, "ab");
    let honest = bens.sealed(&step, [0; 32]);
    assert_eq!(read_entry(Stream::Steps, &honest), Some(entry));
    let seal = |entry: &Entry| {
        let (past, command) = (vec![0; 40], vec![0; 40]);
        entry::tests::sealed(entry, &[past, command], &bens.place(), &bens.keys, &bens.opening)
    };
    let true_step = |dots| {
        let says = Entry { dots, ..entry };
        let (past, command) = entry::tests::contents(&step);
        let sealed = entry::tests::sealed(&says, &[past, command], &bens.place(), &bens.keys, &bens.opening);
        open_step(&sealed, &bens.place(), &bens.keys, BEN).is_some()
    };
    assert_eq!([1, 2, 3].map(true_step), [false, true, false]);
    assert!(
        open_step(&seal(&entry), &bens.place(), &bens.keys, BEN).is_none(),
        "zeros are no step"
    );
    for (counter, dots) in [(0, 1), (1, 0), (u64::MAX, 1)] {
        (entry.counter, entry.dots) = (counter, dots);
        assert_eq!(read_entry(Stream::Steps, &seal(&entry)), None, "{counter} {dots}");
    }
}

/// Must not break: E18.9. The key risk of an opening record: somebody opens a replica in Ben's name.
#[test]
fn must_not_break_an_opening_is_whose_it_says_only_with_their_signature() {
    let bens = Bens::new();
    let (ben, carla) = (SigningKeyPair::draw().unwrap(), SigningKeyPair::draw().unwrap());
    let record = OpeningRecord {
        user: BEN,
        signed_with: sha256(&ben.public().0),
        device: DeviceId([4; 32]),
        knew: [EPOCH, PeopleRecordId([8; 32])].into(),
    };
    let seal = |record: &OpeningRecord, user: &SigningKeyPair| {
        let sealed = seal_opening(thesis(), (EPOCH, &bens.keys), record, user, &bens.opening);
        sealed.unwrap().unwrap()
    };
    let bytes = seal(&record, &ben);
    let clear = check_opening(thesis(), &bytes).unwrap();
    assert_eq!(
        (clear.id, clear.epoch, clear.key),
        (bens.opening.id(), EPOCH, bens.opening.public())
    );
    assert_eq!(check_opening(budget(), &bytes), None);
    assert_eq!(check_opening_of_places(thesis(), &bytes), None);
    let of_places = seal_opening_of_places(thesis(), (EPOCH, &bens.keys), &record, &ben, &bens.opening);
    let of_places = of_places.unwrap().unwrap();
    assert_eq!(check_opening(thesis(), &of_places), None);
    assert_eq!(check_opening_of_places(thesis(), &of_places), Some(clear));
    let opened = open_opening(&bytes, &bens.keys).unwrap();
    assert_eq!(opened.record, record);
    assert!(opened.is_signed_by(&ben.public()) && !opened.is_signed_by(&carla.public()));
    assert_eq!(open_opening(&bytes, &EpochKeys::draw().unwrap()), None);
    assert_eq!(open_opening(&bytes, &bens.keys.for_viewer()), None);
    for at in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[at] ^= 1;
        assert_eq!(check_opening(thesis(), &changed), None, "changed at {at}");
    }

    // Carla has the keys and says that she is Ben.
    let pretended = open_opening(&seal(&record, &carla), &bens.keys).unwrap();
    assert!(!pretended.is_signed_by(&ben.public()) && !pretended.is_signed_by(&carla.public()));
    // Or she takes his signature into an opening of her own.
    let hers = OpeningKey::draw().unwrap();
    let hers = seal_opening(thesis(), (EPOCH, &bens.keys), &record, &carla, &hers);
    let mut stolen = open_opening(&hers.unwrap().unwrap(), &bens.keys).unwrap();
    stolen.signature = opened.signature;
    assert!(!stolen.is_signed_by(&ben.public()));
}

#[test]
fn presence_and_a_preview_count_only_for_what_they_were_made_for() {
    let bens = Bens::new();
    let (place, key) = (bens.place(), bens.opening.public());
    let presence = SharedPlace::Presence { number: 3 };
    let preview = SharedPlace::Preview { claim: 3, number: 3 };
    let others = [
        SharedPlace::Presence { number: 4 },
        SharedPlace::Preview { claim: 3, number: 4 },
        SharedPlace::Preview { claim: 4, number: 3 },
    ];
    for what in [presence, preview] {
        let sealed = seal_place(what, b"body", &place, (EPOCH, &bens.keys), &bens.opening);
        let sealed = sealed.unwrap().unwrap();
        let checked = check_place(what, &sealed, &place, &key).unwrap();
        assert_eq!(checked.epoch, EPOCH);
        assert_eq!(*open_place(what, &checked, &place, &bens.keys).unwrap(), b"body");
        assert_eq!(open_place(what, &checked, &place, &bens.keys.for_viewer()), None);
        for other in [presence, preview]
            .into_iter()
            .chain(others)
            .filter(|&other| other != what)
        {
            assert_eq!(check_place(other, &sealed, &place, &key), None, "{other:?}");
            assert_eq!(open_place(other, &checked, &place, &bens.keys), None, "{other:?}");
        }
        assert_eq!(check_place(what, &sealed, &Bens::new().place(), &key), None);
        assert_eq!(check_place(what, &sealed[..100], &place, &key), None);
    }
}

#[test]
fn who_may_only_look_seals_nothing_of_the_steps() {
    let bens = Bens::new();
    let viewers = bens.keys.for_viewer();
    let place = bens.place();
    let step = seal_step(
        &bens.step(1, "a"),
        None,
        &place,
        (None, &viewers),
        [0; 32],
        &bens.opening,
    );
    let lock = seal_lock(&bens.claim(), None, &place, (None, &viewers), [0; 32], &bens.opening);
    let presence = seal_place(
        SharedPlace::Presence { number: 1 },
        b"",
        &place,
        (EPOCH, &viewers),
        &bens.opening,
    );
    assert_eq!([step, lock, presence].map(Result::unwrap), [None, None, None]);
}

proptest! {
    #![proptest_config(ProptestConfig { cases: ProptestConfig::default().cases / 4, ..ProptestConfig::default() })]

    /// Must not break: E18.9. The key risk of tampering: a changed step still passes, or bytes from anywhere make claudia panic.
    #[test]
    fn must_not_break_no_changed_byte_passes(at in any::<prop::sample::Index>(), change in 1..=255_u8, cut in any::<bool>(), locks in any::<bool>()) {
        let bens = Bens::new();
        let (stream, mut bytes) = if locks {
            (Stream::Locks, bens.sealed_claim())
        } else {
            (Stream::Steps, bens.sealed(&bens.step(1, "Hello Ana"), [0; 32]))
        };
        let at = at.index(bytes.len());
        if cut {
            bytes.truncate(at);
        } else {
            bytes[at] ^= change;
        }
        prop_assert_eq!(check_entry(stream, &bytes, &bens.place(), &bens.opening.public()), None);
    }

    #[test]
    fn bytes_from_anywhere_are_read_without_a_panic(bytes in prop::collection::vec(any::<u8>(), 0..600), as_version_1 in any::<bool>()) {
        let mut bytes = bytes;
        if let (true, Some(first)) = (as_version_1, bytes.first_mut()) {
            *first = VERSION;
        }
        let bens = Bens::new();
        let place = bens.place();
        for stream in [Stream::Steps, Stream::Locks] {
            prop_assert_eq!(check_entry(stream, &bytes, &place, &bens.opening.public()), None);
        }
        prop_assert_eq!(open_step(&bytes, &place, &bens.keys, BEN), None);
        prop_assert_eq!(open_lock(&bytes, &place, &bens.keys, BEN), None);
        prop_assert_eq!(check_opening(thesis(), &bytes), None);
        prop_assert_eq!(open_opening(&bytes, &bens.keys), None);
        let opened = open_people_record(thesis(), &bytes, |_| Some(&bens.keys), [&bens.keys]);
        prop_assert!(!matches!(opened, OpenedRecord::Record(_)));
        if let Some(line) = EpochKeysLine::of_bytes(&bytes) {
            prop_assert_eq!(line.to_bytes(), bytes);
        }
    }
}
