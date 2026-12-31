//! A document that is kept without being read (D3265): only its keeper is there. Unlocked, it is what it would be had it been
//! read all along; locked again, its keeper is as it was.
#![expect(
    clippy::unwrap_used,
    reason = "helpers of the tests, where a panic is the failure wanted"
)]

mod document;

use claudia_core::people::DocumentApp;
use claudia_core::replication::{
    AllowAll, AuthorId, Branch, Dot, DotRange, Key, LockEntry, LockKind, OpenError, OpeningId, Primitive, Primitives,
    Replica, Step,
};
use claudia_core::storage::{
    CoverLine, EpochKeysHash, Keeper, MemoryStore, PARENTS_LIMIT, SealedEpochKeys, SealedLock, SealedStep, Store,
    ToForget,
};
use proptest::prelude::*;

const READER: OpeningId = OpeningId::from_random(0x9ead);
const ANA: AuthorId = AuthorId(1);

fn opening(device: u64) -> OpeningId {
    OpeningId::from_random((0xd0 + device).into())
}

fn typing(text: &str) -> Primitives {
    Primitives(vec![Primitive::Insert {
        sequence: Key::of_document("body"),
        after: None,
        text: text.to_owned(),
    }])
}

/// What comes to the reader.
#[derive(Debug, Clone)]
enum Came {
    Step(Step<Primitives>),
    Lock(LockEntry),
}

/// What two devices made: each types, claims a character and lets it go, `rounds` times, and has the other's in between.
fn made(rounds: usize) -> Vec<Came> {
    let mut devices = [0, 1].map(|device| document::replica(opening(device)));
    let mut all = Vec::new();
    for round in 0..rounds {
        let (writer, other) = (round % 2, (round + 1) % 2);
        let author = AuthorId(writer as u64);
        let step = devices[writer]
            .make(author, 0, typing("ab"), &AllowAll)
            .unwrap()
            .clone();
        let holds = vec![DotRange::of(step.id)];
        let claim = devices[writer].claim(author, 0, &Branch::Main, holds).unwrap().clone();
        let release = devices[writer].release(author, 0, claim.id).unwrap().clone();
        devices[other].receive(step.clone(), &AllowAll).unwrap();
        devices[other].receive_lock(claim.clone(), &AllowAll).unwrap();
        devices[other].receive_lock(release.clone(), &AllowAll).unwrap();
        all.extend([Came::Step(step), Came::Lock(claim), Came::Lock(release)]);
    }
    all
}

fn keep_step(keeper: &mut Keeper<MemoryStore>, sealed: SealedStep) -> Vec<Dot> {
    keeper.keep_step(keeper.read_step(&sealed).unwrap(), sealed).unwrap()
}

fn keep_lock(keeper: &mut Keeper<MemoryStore>, sealed: SealedLock) -> Vec<Dot> {
    keeper.keep_lock(keeper.read_lock(&sealed).unwrap(), sealed).unwrap()
}

/// The reader's document: read, or only kept.
enum Document {
    Read(Box<Replica>),
    Kept(Box<Keeper<MemoryStore>>),
}

impl Document {
    fn locked(self, locked: bool) -> Self {
        match (self, locked) {
            (Self::Read(replica), true) => Self::Kept(Box::new(replica.into_keeper())),
            (Self::Kept(keeper), false) => Self::Read(Box::new(Replica::unlock(READER, *keeper, &AllowAll).unwrap())),
            (as_it_is, _) => as_it_is,
        }
    }

    /// Takes `came` in; the ids of what is kept now.
    fn take_in(&mut self, came: &Came) -> Vec<Dot> {
        match (self, came) {
            (Self::Read(replica), Came::Step(step)) => {
                let received = replica.receive_as_it_came(step.clone(), SealedStep::seal(step), &AllowAll);
                received.unwrap().kept
            }
            (Self::Read(replica), Came::Lock(entry)) => {
                let received = replica.receive_lock_as_it_came(entry.clone(), SealedLock::seal(entry), &AllowAll);
                received.unwrap().kept
            }
            (Self::Kept(keeper), Came::Step(step)) => {
                let sealed = SealedStep::seal(step);
                keep_step(keeper, sealed)
            }
            (Self::Kept(keeper), Came::Lock(entry)) => keep_lock(keeper, SealedLock::seal(entry)),
        }
    }

    fn keeper(&self) -> &Keeper<MemoryStore> {
        match self {
            Self::Read(replica) => replica.keeper(),
            Self::Kept(keeper) => keeper,
        }
    }
}

proptest! {
    #[test]
    fn a_document_locked_for_any_stretches_is_what_it_would_be_had_it_been_read_all_along(
        arrivals in (1_usize..8).prop_flat_map(|rounds| {
            let made = made(rounds);
            let length = made.len();
            (Just(made).prop_shuffle(), prop::collection::vec(any::<bool>(), length))
        })
    ) {
        let mut read = Document::Read(Box::new(document::replica(READER)));
        let mut at_times = Document::Read(Box::new(document::replica(READER)));
        let (arrivals, locked) = arrivals;
        for (came, locked) in arrivals.iter().zip(locked) {
            at_times = at_times.locked(locked);
            prop_assert_eq!(at_times.take_in(came), read.take_in(came));
            let (one, other) = (at_times.keeper(), read.keeper());
            prop_assert_eq!((one.steps(), one.locks()), (other.steps(), other.locks()));
            prop_assert_eq!((one.waiting(), one.locks_waiting()), (other.waiting(), other.locks_waiting()));
        }
        let to_read = Replica::to_read(at_times.keeper(), None, &AllowAll).unwrap();
        let (Document::Read(at_times), Document::Read(read)) = (at_times.locked(false), read) else {
            return Err(TestCaseError::fail("both are read"));
        };
        for replica in [&*at_times, &to_read] {
            prop_assert_eq!(replica.history().steps(), read.history().steps());
            prop_assert_eq!(replica.lock_entries(), read.lock_entries());
            prop_assert_eq!(replica.content(), read.content());
        }
        prop_assert_eq!(read.unreleased_claims(), []);
    }
}

#[test]
fn a_document_that_cannot_be_read_goes_on_being_kept_with_what_waited() {
    let mut keeper = document::replica(READER).into_keeper();
    let all = made(2);
    let [Came::Step(first), Came::Lock(claim), Came::Lock(release), ..] = &all[..] else {
        unreachable!("a step, its claim and the release");
    };
    keep_lock(&mut keeper, SealedLock::seal(release));
    let no_lock = SealedLock {
        id: Dot {
            opening: opening(5),
            counter: 1,
        },
        bytes: vec![0xff],
    };
    keep_lock(&mut keeper, no_lock.clone());
    let not_unlocked = Replica::unlock(READER, keeper, &AllowAll).unwrap_err();
    assert!(matches!(not_unlocked.error, OpenError::Unseal { step, .. } if step == no_lock.id));
    let mut keeper = not_unlocked.keeper;
    assert!(keeper.locks().contains(no_lock.id));
    assert_eq!(keep_lock(&mut keeper, SealedLock::seal(claim)), [claim.id, release.id]);
    let sealed = SealedStep::seal(first);
    assert_eq!(keep_step(&mut keeper, sealed), [first.id]);
}

/// Before a step is read, nobody can tell how many it follows (D3163): so nobody refuses it, and it is delivered nowhere.
#[test]
fn a_step_or_claim_after_more_than_the_limit_is_kept_and_never_delivered() {
    let mut reader = document::replica(READER);
    let creating = document::creating_step().id;
    let mut ana = document::replica(opening(0));
    let mut first = ana.make(ANA, 0, typing("a"), &AllowAll).unwrap().clone();
    let second = ana.make(ANA, 0, typing("b"), &AllowAll).unwrap().clone();
    let mut claim = LockEntry {
        id: Dot {
            opening: opening(1),
            counter: 1,
        },
        author: ANA,
        time: 0,
        parents: vec![creating; PARENTS_LIMIT + 1],
        lamport: 9,
        kind: LockKind::Claim {
            holds: vec![DotRange::of(creating)],
        },
    };
    first.parents = vec![creating; PARENTS_LIMIT + 1];
    for step in [&first, &second] {
        let received = reader.receive_as_it_came(step.clone(), SealedStep::seal(step), &AllowAll);
        let received = received.unwrap();
        assert_eq!((received.kept, received.delivered), (vec![step.id], vec![]));
    }
    assert_eq!(reader.receive_lock(claim.clone(), &AllowAll), Ok(vec![]));
    let mut again = Replica::open(READER, reader.store().clone(), &AllowAll).unwrap();
    for replica in [&mut reader, &mut again] {
        assert_eq!((replica.history().buffered(), replica.locks_buffered()), (2, 1));
        let mut ben = document::replica(opening(2));
        let his = ben.make(AuthorId(2), 0, typing("c"), &AllowAll).unwrap().clone();
        assert_eq!(
            replica.receive(his.clone(), &AllowAll),
            Ok(vec![his.id]),
            "others go on"
        );
        assert_eq!((replica.history().buffered(), replica.locks_buffered()), (2, 1));
    }
    claim.id.opening = opening(3);
    claim.parents.pop();
    assert_eq!(
        reader.receive_lock(claim.clone(), &AllowAll),
        Ok(vec![claim.id]),
        "as many as the limit"
    );
}

/// The keeper says so as it opens, before anybody can read the document.
#[test]
fn a_store_with_a_step_or_lock_entry_out_of_place_is_damaged_also_unread() {
    let all = made(4);
    let sealed = |came: &Came, store: &mut MemoryStore| {
        let Ok(()) = match came {
            Came::Step(step) => store.append(SealedStep::seal(step)),
            Came::Lock(entry) => store.append_lock(SealedLock::seal(entry)),
        };
    };
    let id = |came: &Came| match came {
        Came::Step(step) => step.id,
        Came::Lock(entry) => entry.id,
    };
    // Ana's first step, claim and release, and her second step.
    for (came, before) in [
        (&all[6], None),
        (&all[2], None),
        (&all[0], Some(&all[0])),
        (&all[1], Some(&all[1])),
    ] {
        let mut store = MemoryStore::default();
        for came in before.into_iter().chain([came]) {
            sealed(came, &mut store);
        }
        let opened = Keeper::open(store);
        assert!(
            matches!(opened, Err(OpenError::Replay(error)) if error.step == id(came)),
            "{came:?}"
        );
    }
}

/// A locked device passes on what gives others their keys, and says what the document is called, without reading either.
#[test]
fn keys_and_the_cover_are_kept_unread() {
    let mut keeper = Keeper::open(MemoryStore::default()).unwrap();
    let keys = SealedEpochKeys {
        hash: EpochKeysHash([1; 32]),
        bytes: vec![1],
    };
    assert!(keeper.add_epoch_keys(keys.clone()).unwrap());
    assert!(!keeper.add_epoch_keys(keys.clone()).unwrap());
    assert_eq!(keeper.store().people().unwrap().epoch_keys, std::slice::from_ref(&keys));
    let forgotten = ToForget {
        epoch_keys: vec![keys.hash],
        ..ToForget::default()
    };
    keeper.forget_people(&forgotten).unwrap();
    assert_eq!(keeper.store().people().unwrap().epoch_keys, []);
    assert!(ToForget::default().is_empty() && !forgotten.is_empty());

    let cover = CoverLine {
        title: "Thesis".to_owned(),
        description: "On wetlands".to_owned(),
        keywords: vec!["marsh".to_owned()],
        app: DocumentApp::Unknown(9),
        created: Some(17),
        changed: None,
    };
    keeper.set_cover(&cover).unwrap();
    assert_eq!(keeper.store().cover().unwrap(), Some(cover.clone()));
    let logged = format!("{cover:?}");
    assert!(logged.contains("Unknown(9)") && logged.contains("17"), "{logged}");
    for word in ["Thesis", "wetlands", "marsh"] {
        assert!(!logged.contains(word), "no words of a document in a log: {logged}");
    }
}
