//! A replica and its store (D3035, D3050): every step is stored before it is delivered, a store failure means the
//! step did not happen, and opening a replica from its store replays it to the identical state (also checked for
//! every replica of the convergence harness, `tests/convergence`).

mod document;
mod flaky;

use claudia_core::replication::{
    AllowAll, AuthorId, Branch, MakeError, OpenError, OpeningId, Primitives, ReceiveError, Received, Replica, Rights,
    Step, UndoError,
};
use claudia_core::storage::{BlobAddress, MemoryStore, SealedLock, SealedStep, Store, UnsealError};
use flaky::{Failed, Flaky, dot, flaky, typing, words};

const ANA: OpeningId = OpeningId::from_random(0xa11a);
const BEN: OpeningId = OpeningId::from_random(0xbe11);
/// Ana's replica opened again: a new opening, with an id of its own (D3074).
const SECOND: OpeningId = OpeningId::from_random(0xa12a);
const AUTHOR: AuthorId = AuthorId(7);

/// Three steps Ana made, typing "abc" a letter at a time, after the creating step.
#[expect(
    clippy::expect_used,
    reason = "a helper of the tests, where a held part is the failure wanted"
)]
fn abc() -> Vec<Step<Primitives>> {
    let mut ana = document::replica(ANA);
    let mut after = None;
    for letter in ["a", "b", "c"] {
        let step = ana
            .make(AUTHOR, 0, typing(after, letter), &AllowAll)
            .expect("nothing holds what it touches");
        after = Some(step.id);
    }
    ana.history().steps()[1..].to_vec()
}

#[test]
fn a_new_opening_counts_from_one_after_the_stored_steps() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    let mut opened = Replica::open(SECOND, ana.store().clone(), &AllowAll).unwrap();
    let next = opened
        .make(AUTHOR, 0, typing(Some(dot(ANA, 1)), "b"), &AllowAll)
        .unwrap()
        .id;
    assert_eq!(next, dot(SECOND, 1));
    assert_eq!(words(&opened), "ab");
    assert_eq!(
        opened.stacks(&Branch::Main, AUTHOR, SECOND).undo,
        [next],
        "undo reaches back to the start of the opening only"
    );
}

#[test]
fn a_replica_opened_from_its_store_is_the_one_that_was_stored() {
    let mut ben = Replica::open(BEN, MemoryStore::default(), &AllowAll).unwrap();
    document::receive_document(&mut ben, &AllowAll);
    for step in abc() {
        ben.receive(step, &AllowAll).unwrap();
    }
    ben.make(AUTHOR, 0, typing(Some(dot(ANA, 3)), "!"), &AllowAll).unwrap();
    let mut opened = Replica::open(BEN, ben.store().clone(), &AllowAll).unwrap();
    assert_eq!(words(&opened), "abc!");
    assert_eq!(opened.content(), ben.content());
    assert_eq!(opened.history().steps(), ben.history().steps());
    assert_eq!(opened.history().heads(), ben.history().heads());
    let next = opened.make(AUTHOR, 0, Primitives::default(), &AllowAll).unwrap();
    assert_eq!(
        next.id,
        dot(BEN, 2),
        "an id used before, which the host never opens with again (D3074), goes on after its stored steps"
    );
}

/// Refuses every step of Ben's.
struct RefuseBen;

impl Rights<Primitives> for RefuseBen {
    fn allows(&self, step: &Step<Primitives>) -> bool {
        step.id.opening != BEN
    }

    fn allows_lock(&self, _entry: &claudia_core::replication::LockEntry) -> bool {
        true
    }
}

#[test]
fn a_refused_step_is_stored_and_refused_again_when_opened() {
    let mut ben = document::replica(BEN);
    let refused = ben
        .make(AUTHOR, 0, typing(None, "no"), &RefuseBen)
        .expect("nothing holds what it touches");
    let refused = refused.id;
    let opened = Replica::open(BEN, ben.store().clone(), &RefuseBen).unwrap();
    assert!(opened.history().is_refused(refused));
    assert_eq!(words(&opened), "");
}

#[test]
fn a_step_whose_store_failed_did_not_happen() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "a"), &AllowAll).unwrap();
    ana.store().fail_after(0);
    assert_eq!(
        ana.make(AUTHOR, 0, typing(None, "b"), &AllowAll).unwrap_err(),
        MakeError::Store(Failed)
    );
    assert_eq!(words(&ana), "a");
    assert_eq!(ana.history().steps().len(), 2, "the creating step and \"a\"");
    assert!(!ana.history().version_vector().contains(dot(ANA, 2)));
    ana.store().work();
    let next = ana.make(AUTHOR, 0, typing(None, "c"), &AllowAll).unwrap();
    assert_eq!(next.id, dot(ANA, 2), "the counter of the failed step is taken again");
    let opened = Replica::open(ANA, ana.store().inner.clone(), &AllowAll).unwrap();
    assert_eq!(opened.content(), ana.content());
}

#[test]
fn a_received_step_whose_store_failed_waits_and_those_before_it_stay() {
    let [a, b, c] = <[Step<Primitives>; 3]>::try_from(abc()).unwrap();
    let mut ben = flaky(BEN);
    ben.receive(c, &AllowAll).unwrap();
    ben.receive(b.clone(), &AllowAll).unwrap();
    // Storing "a" works, storing "b" fails: "a" is delivered, "b" and "c" wait.
    ben.store().fail_after(1);
    let error = ben.receive(a, &AllowAll).unwrap_err();
    assert_eq!(
        error,
        ReceiveError {
            received: Received {
                kept: vec![dot(ANA, 1)],
                delivered: vec![dot(ANA, 1)],
                locks_delivered: Vec::new(),
            },
            error: Failed
        }
    );
    assert!(error.to_string().contains("the disk is full"));
    assert_eq!(words(&ben), "a");
    assert_eq!(ben.keeper().waiting(), 2);
    assert_eq!(ben.history().buffered(), 0, "neither is kept");
    // Once the store works again, the next step received, here "b" a second time, frees them.
    ben.store().work();
    assert_eq!(ben.receive(b, &AllowAll), Ok(vec![dot(ANA, 2), dot(ANA, 3)]));
    assert_eq!(words(&ben), "abc");
    let opened = Replica::open(BEN, ben.store().inner.clone(), &AllowAll).unwrap();
    assert_eq!(opened.content(), ben.content());
}

#[test]
fn opening_names_the_step_that_cannot_be_unsealed() {
    let mut store = MemoryStore::default();
    let mut sealed = SealedStep::seal(&abc()[0]);
    sealed.bytes[0] = 9;
    let Ok(()) = store.append(sealed);
    let error = Replica::open(ANA, store, &AllowAll).unwrap_err();
    assert_eq!(
        error,
        OpenError::Unseal {
            step: dot(ANA, 1),
            error: UnsealError::NewerFormat { found: 9 }
        }
    );
    assert!(error.to_string().contains("could not be unsealed"));
}

#[test]
fn opening_names_the_step_that_cannot_be_replayed() {
    let mut store = MemoryStore::default();
    let Ok(()) = store.append(SealedStep::seal(&document::creating_step()));
    for step in abc().iter().rev() {
        let Ok(()) = store.append(SealedStep::seal(step));
    }
    let error = Replica::open(ANA, store, &AllowAll).unwrap_err();
    assert_eq!(
        error,
        OpenError::Replay(claudia_core::replication::ReplayError { step: dot(ANA, 3) })
    );
    assert!(error.to_string().contains("could not be replayed"));
}

#[test]
fn opening_fails_when_the_store_does() {
    let store = Flaky::default();
    store.fail_after(0);
    let error = Replica::open(ANA, store, &AllowAll).unwrap_err();
    assert_eq!(error, OpenError::Store(Failed));
    assert!(error.to_string().contains("the disk is full"));
}

#[test]
fn a_replica_keeps_blobs_in_its_store() {
    let mut ana = document::replica(ANA);
    let address = BlobAddress([1; 32]);
    let Ok(()) = ana.put_blob(address, b"picture");
    assert_eq!(ana.store().blob(&address), Ok(Some(b"picture".to_vec())));
    assert_eq!(ana.store().step(dot(ANA, 1)), Ok(None));
}

#[test]
fn an_undo_whose_store_fails_did_not_happen() {
    let mut ana = flaky(ANA);
    let typed = ana.make(AUTHOR, 0, typing(None, "ab"), &AllowAll).unwrap().id;
    ana.store().fail_after(0);
    let failure = ana.undo(AUTHOR, 0, &Branch::Main, &AllowAll).unwrap_err();
    assert_eq!(failure, UndoError::Store(Failed));
    assert_eq!(failure.to_string(), "the store failed: the disk is full");
    assert_eq!(words(&ana), "ab");
    assert_eq!(ana.stacks(&Branch::Main, AUTHOR, ANA).undo, [typed]);
    ana.store().work();
    ana.undo(AUTHOR, 0, &Branch::Main, &AllowAll).unwrap();
    assert_eq!(words(&ana), "");
}

#[test]
fn a_lock_entry_stored_before_a_step_it_follows_waits_for_it_when_opened() {
    let mut ana = document::replica(ANA);
    let typed = ana.make(AUTHOR, 0, typing(None, "hi"), &AllowAll).unwrap().clone();
    let holds = vec![claudia_core::replication::DotRange::of(dot(ANA, 1))];
    let claim = ana.claim(AUTHOR, 0, &Branch::Main, holds).unwrap().clone();
    let mut store = MemoryStore::default();
    let Ok(()) = store.append(SealedStep::seal(&document::creating_step()));
    let Ok(()) = store.append_lock(SealedLock::seal(&claim));
    let mut opened = Replica::open(BEN, store, &AllowAll).unwrap();
    assert_eq!(opened.lock_entries().len(), 0);
    assert_eq!(opened.receive(typed.clone(), &AllowAll), Ok(vec![typed.id]));
    assert_eq!(opened.lock_entries(), [&claim]);
}

#[test]
fn opening_names_the_lock_entry_that_comes_before_the_one_before_it() {
    let mut ana = document::replica(ANA);
    ana.make(AUTHOR, 0, typing(None, "hi"), &AllowAll).unwrap();
    let holds = vec![claudia_core::replication::DotRange::of(dot(ANA, 1))];
    let claim = ana.claim(AUTHOR, 0, &Branch::Main, holds).unwrap().clone();
    let release = ana.release(AUTHOR, 0, claim.id).unwrap().clone();
    for (entries, wrong) in [([&release, &claim], release.id), ([&claim, &claim], claim.id)] {
        let mut store = MemoryStore::default();
        for step in ana.history().steps() {
            let Ok(()) = store.append(SealedStep::seal(step));
        }
        for entry in entries {
            let Ok(()) = store.append_lock(SealedLock::seal(entry));
        }
        let error = Replica::open(BEN, store, &AllowAll).unwrap_err();
        assert_eq!(
            error,
            OpenError::Replay(claudia_core::replication::ReplayError { step: wrong })
        );
    }
}

#[test]
fn a_claim_whose_store_failed_did_not_happen_and_never_comes_back() {
    let mut ana = flaky(ANA);
    ana.make(AUTHOR, 0, typing(None, "hello"), &AllowAll).unwrap();
    let first = vec![claudia_core::replication::DotRange::of(dot(ANA, 1))];
    let second = vec![claudia_core::replication::DotRange::of(dot(ANA, 5))];
    ana.store().fail_after(0);
    assert_eq!(
        ana.claim(AUTHOR, 0, &Branch::Main, first).map(|_| ()),
        Err(MakeError::Store(Failed))
    );
    ana.store().work();
    let made = ana.claim(AUTHOR, 0, &Branch::Main, second.clone()).unwrap().clone();
    assert_eq!(
        made.holds(),
        second.as_slice(),
        "the claim asked for, not the one that failed"
    );
    ana.receive(abc()[0].clone(), &AllowAll).unwrap();
    assert_eq!(ana.lock_entries(), [&made]);
    assert_eq!(ana.locks_buffered(), 0);
}

/// What Ana left unfinished on a device is there for her alone, also when Ben signs in on it after her (D3188).
#[test]
fn each_author_has_a_saved_session_of_their_own() {
    let mut store = MemoryStore::default();
    let Ok(()) = store.use_session_of(AuthorId(7));
    let Ok(()) = store.save_session(b"Ana's");
    let mut replica = Replica::open(OpeningId::from_random(1), store, &AllowAll).unwrap();
    let Ok(()) = replica.use_session_of(AuthorId(8));
    assert_eq!(replica.store().session(), Ok(None));
    let Ok(()) = replica.forget_saved_session();
    let Ok(()) = replica.use_session_of(AuthorId(7));
    assert_eq!(replica.store().session(), Ok(Some(b"Ana's".to_vec())));
}
